//! A texture-backed desktop player. Blocking libmpv work is confined to the command
//! worker. The Flutter raster thread only takes the latest decoded frame.
use super::{DesktopFrame, DesktopSession, Wake, string};
use anyhow::{Result, anyhow, bail};
use player_host_desktop::MpvWindowVideo;
use player_render_wgpu::VideoFrameTexture;
use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
use std::time::Instant;

#[derive(Deserialize)]
struct Command {
    id: u64,
    epoch: u64,
    method: String,
    args: Value,
}

struct Job {
    command: Command,
    cancelled: Arc<AtomicBool>,
}

struct Picture {
    epoch: u64,
    start: Instant,
    video: Option<MpvWindowVideo>,
    dimensions: Option<(u32, u32)>,
    failed: bool,
}

struct Shared {
    picture: Mutex<Picture>,
    messages: Mutex<Vec<Value>>,
    wake: Wake,
}

pub struct TexturePlayer {
    jobs: Sender<Job>,
    cancel: Mutex<Arc<AtomicBool>>,
    shared: Arc<Shared>,
}

impl Shared {
    fn message(&self, value: Value) {
        self.messages.lock().unwrap().push(value);
    }

    fn open(self: &Arc<Self>, job: &Job) -> Result<DesktopSession> {
        let args = &job.command.args;
        let epoch = job.command.epoch;
        let uri = args["uri"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing source URI"))?;
        let shared = Arc::downgrade(self);
        let mut session = DesktopSession::open(
            uri,
            serde_json::from_value(args["options"].clone())?,
            job.cancelled.clone(),
            move || {
                if let Some(shared) = shared.upgrade() {
                    shared.wake.notify();
                }
            },
        )?;
        if args["muted"] == true {
            super::wire::apply_command(&mut session, "setMuted", json!({"muted": true}))?;
        }
        if args["volume"] != 1.0 {
            super::wire::apply_command(
                &mut session,
                "setVolume",
                json!({"volume": args["volume"]}),
            )?;
        }
        let mut picture = self.picture.lock().unwrap();
        if picture.epoch != epoch || job.cancelled.load(Ordering::Acquire) {
            bail!("Source changed");
        }
        picture.video = Some(session.video.clone());
        drop(picture);
        self.wake.notify();
        Ok(session)
    }
}

fn work(jobs: Receiver<Job>, shared: Arc<Shared>) {
    let mut session = None;
    for job in jobs {
        let cmd = &job.command;
        if job.cancelled.load(Ordering::Acquire) {
            continue;
        }
        let result = (|| -> Result<Option<Value>> {
            if cmd.method == "open" {
                drop(session.take());
                session = Some(shared.open(&job)?);
            }
            let player = session
                .as_mut()
                .ok_or_else(|| anyhow!("No media is open"))?;
            let method = if cmd.method == "open" {
                "refreshPlayer"
            } else {
                &cmd.method
            };
            player.request(method, &serde_json::to_vec(&cmd.args)?)
        })();
        if !job.cancelled.load(Ordering::Acquire) {
            let reply = match result {
                Ok(value) => json!({"value":value}),
                Err(error) => json!({"error":format!("{error:#}")}),
            };
            shared.message(json!({"id":cmd.id, "epoch":cmd.epoch, "reply":reply}));
        }
    }
}

/// # Safety
/// The host transfers a retained context supporting thread-safe ready/release callbacks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_texture_create(
    context: *mut c_void,
    ready: extern "C" fn(*mut c_void),
    release: extern "C" fn(*mut c_void),
) -> *mut TexturePlayer {
    let shared = Arc::new(Shared {
        picture: Mutex::new(Picture {
            epoch: 0,
            start: Instant::now(),
            video: None,
            dimensions: None,
            failed: false,
        }),
        messages: Mutex::new(Vec::new()),
        wake: Wake {
            context,
            ready,
            release,
        },
    });
    let (jobs, receiver) = mpsc::channel();
    let worker = shared.clone();
    if std::thread::Builder::new()
        .name("vesper-texture-player".into())
        .spawn(move || work(receiver, worker))
        .is_err()
    {
        return ptr::null_mut();
    }
    Box::into_raw(Box::new(TexturePlayer {
        jobs,
        cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        shared,
    }))
}

/// # Safety
/// Submit and destroy must be serialized on the platform thread. The UTF-8 JSON is borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_texture_submit(
    player: &TexturePlayer,
    wire: *const c_char,
) -> bool {
    // SAFETY: the caller supplies a live NUL-terminated string for this call.
    let Ok(command) = serde_json::from_slice::<Command>(unsafe { CStr::from_ptr(wire) }.to_bytes())
    else {
        return false;
    };
    let mut cancel = player.cancel.lock().unwrap();
    if command.method == "open" {
        cancel.store(true, Ordering::Release);
        *cancel = Arc::new(AtomicBool::new(false));
        *player.shared.picture.lock().unwrap() = Picture {
            epoch: command.epoch,
            start: Instant::now(),
            video: None,
            dimensions: None,
            failed: false,
        };
        player.shared.wake.notify();
    }
    player
        .jobs
        .send(Job {
            command,
            cancelled: cancel.clone(),
        })
        .is_ok()
}

/// # Safety
/// Supply the live handle. Free non-null results with vesper_desktop_free_string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_texture_drain(player: &TexturePlayer) -> *mut c_char {
    let mut messages = player.shared.messages.lock().unwrap();
    if messages.is_empty() {
        return ptr::null_mut();
    }
    string(serde_json::to_string(&std::mem::take(&mut *messages)).expect("JSON values serialize"))
}

/// # Safety
/// Called on the raster thread with a live handle. 1 returns owned RGBA pixels, 0
/// retains the prior frame, and -1 clears it. Return pixels with vesper_desktop_free_pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_texture_pixels(
    player: &TexturePlayer,
    out: &mut DesktopFrame,
) -> i32 {
    *out = DesktopFrame::default();
    let mut picture = player.shared.picture.lock().unwrap();
    let Some(video) = &picture.video else {
        return -1;
    };
    let frame = match video.take_frame() {
        Ok(Some(VideoFrameTexture::Rgba(frame))) => frame,
        Ok(None) => return if picture.dimensions.is_some() { 0 } else { -1 },
        result => {
            if !picture.failed {
                picture.failed = true;
                let error = match result {
                    Err(e) => e.to_string(),
                    _ => "HDR output requires an HDR-capable presenter".to_owned(),
                };
                player
                    .shared
                    .message(json!({"epoch":picture.epoch, "surfaceError":error}));
            }
            return -1;
        }
    };
    if picture.dimensions != Some((frame.width, frame.height)) {
        picture.dimensions = Some((frame.width, frame.height));
        player.shared.message(json!({"epoch":picture.epoch, "width":frame.width, "height":frame.height, "elapsedMs":picture.start.elapsed().as_millis() as u64}));
    }
    out.width = frame.width;
    out.height = frame.height;
    out.len = frame.bytes.len();
    out.bytes = Box::into_raw(frame.bytes.into_boxed_slice()).cast::<u8>();
    1
}

/// # Safety
/// Release exactly once after the last host access, including raster callbacks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_texture_destroy(player: *mut TexturePlayer) {
    if !player.is_null() {
        // SAFETY: the caller transfers the original allocation and excludes new calls.
        let player = unsafe { Box::from_raw(player) };
        player.cancel.lock().unwrap().store(true, Ordering::Release);
    }
}
