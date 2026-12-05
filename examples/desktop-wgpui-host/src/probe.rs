use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail, ensure};
use player_render_wgpu::{PlaybackUiAction, VideoFrameTexture};
use serde_json::{Value, json};
use wgpui::{prelude::*, *};

use crate::{Layout, Player};

type Outcome = Arc<Mutex<Option<Result<(), String>>>>;

#[derive(Default)]
pub struct Measurements {
    pub error: Option<String>,
    frames: u64,
    replaced: u64,
    input: String,
    phase: Option<Sample>,
}

struct Sample {
    previous: Option<Instant>,
    gaps: Vec<f64>,
    replaced_at_start: u64,
}

impl Measurements {
    pub fn consumed(&mut self, now: Instant, frame: &VideoFrameTexture, replaced: u64) {
        if self.frames == 0 {
            self.input = match frame {
                VideoFrameTexture::Rgba(_) => "RGB8".into(),
                VideoFrameTexture::Hdr(f) => format!("RGBA16 {:?} {:?}", f.transfer, f.primaries),
                VideoFrameTexture::Yuv420p(_) => "YUV420P".into(),
            };
        }
        self.frames += 1;
        self.replaced = replaced;
        if let Some(phase) = &mut self.phase
            && let Some(last) = phase.previous.replace(now)
        {
            phase.gaps.push((now - last).as_secs_f64() * 1000.);
        }
    }

    fn begin(&mut self) {
        self.phase = Some(Sample {
            previous: None,
            gaps: Vec::new(),
            replaced_at_start: self.replaced,
        });
    }

    fn finish(&mut self) -> Result<Value> {
        let mut sample = self.phase.take().context("no active measurement")?;
        ensure!(
            sample.gaps.len() >= 15,
            "too few video frame intervals: {}",
            sample.gaps.len()
        );
        sample.gaps.sort_unstable_by(f64::total_cmp);
        let q = |fraction: f64| {
            sample.gaps[((sample.gaps.len() - 1) as f64 * fraction).round() as usize]
        };
        Ok(
            json!({"intervals": sample.gaps.len(), "mean_ms": sample.gaps.iter().sum::<f64>() / sample.gaps.len() as f64, "median_ms": q(0.5), "p95_ms": q(0.95), "max_ms": q(1.),
            "libmpv_frames_replaced": self.replaced - sample.replaced_at_start }),
        )
    }
}

pub fn start(window: WindowHandle<Player>, dir: PathBuf, outcome: Outcome, cx: &mut App) {
    cx.spawn(async move |cx| {
        let result = exercise(window, &dir, cx).await;
        if let Err(e) = &result {
            eprintln!("playback probe: {e:#}");
        }
        *outcome.lock().unwrap() = Some(result.map_err(|e| format!("{e:#}")));
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}

async fn delay(cx: &AsyncApp, millis: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(millis))
        .await;
}

#[derive(Clone, Copy)]
enum Input {
    Move(bool),
    Down,
    ContextMenu,
    Up,
}

fn input(
    window: WindowHandle<Player>,
    cx: &mut AsyncApp,
    x: f32,
    y: f32,
    input: Input,
) -> Result<()> {
    let position = point(px(x), px(y));
    let button = MouseButton::Left;
    let event = match input {
        Input::Move(pressed) => PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: pressed.then_some(button),
            modifiers: Default::default(),
        }),
        Input::Down | Input::ContextMenu => PlatformInput::MouseDown(MouseDownEvent {
            button: if matches!(input, Input::ContextMenu) {
                MouseButton::Right
            } else {
                button
            },
            position,
            click_count: 1,
            ..Default::default()
        }),
        Input::Up => PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            click_count: 1,
            ..Default::default()
        }),
    };
    AnyWindowHandle::from(window).update(cx, |_, win, cx| {
        win.dispatch_event(event, cx);
    })
}

fn click(window: WindowHandle<Player>, cx: &mut AsyncApp, x: f32, y: f32) -> Result<()> {
    input(window, cx, x, y, Input::Move(false))?;
    input(window, cx, x, y, Input::Down)?;
    input(window, cx, x, y, Input::Up)
}

#[cfg(target_os = "macos")]
fn ns_view(window: &Window) -> Result<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window)?.as_raw() else {
        bail!("expected an AppKit window")
    };
    Ok(handle.ns_view.as_ptr())
}

#[cfg(target_os = "macos")]
pub fn place_window(window: &Window, index: usize) -> Result<()> {
    unsafe extern "C" {
        fn vesper_wgpui_place_window(view: *mut std::ffi::c_void, index: usize) -> bool;
    }
    // SAFETY: this is the live window's view on the AppKit main thread.
    ensure!(
        unsafe { vesper_wgpui_place_window(ns_view(window)?, index) },
        "could not place the window on NSScreen {index}"
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn place_window(_: &Window, _: usize) -> Result<()> {
    bail!("--display selects a macOS NSScreen")
}

#[cfg(target_os = "macos")]
fn native_display(window: &Window) -> Result<Value> {
    unsafe extern "C" {
        fn vesper_wgpui_display(
            view: *mut std::ffi::c_void,
            buffer: *mut u8,
            capacity: usize,
        ) -> usize;
    }
    let mut bytes = [0; 4096];
    // SAFETY: this is the live NSView on the UI thread, and the bridge copies at most capacity bytes.
    let count = unsafe { vesper_wgpui_display(ns_view(window)?, bytes.as_mut_ptr(), bytes.len()) };
    ensure!(count > 0, "no native display information");
    Ok(serde_json::from_slice(&bytes[..count])?)
}

#[cfg(not(target_os = "macos"))]
fn native_display(_: &Window) -> Result<Value> {
    Ok(Value::Null)
}

async fn capture(
    window: WindowHandle<Player>,
    dir: &Path,
    name: &str,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let (mut receiver, mut info) = window.update(cx, |_, win, _| -> Result<_> {
        Ok((
            win.request_frame_capture()
                .context("compositor capture unavailable")?,
            json!({"fullscreen": win.is_fullscreen(), "native": native_display(win)?}),
        ))
    })??;
    let deadline = Instant::now() + Duration::from_secs(7);
    let frame = loop {
        if let Some(result) = receiver.try_recv()? {
            break result?;
        }
        ensure!(Instant::now() < deadline, "compositor capture timed out");
        delay(cx, 15).await;
    };
    info["format"] = json!(format!("{:?}", frame.format));
    info["size"] = json!([frame.width, frame.height]);
    let path = dir.join(format!("{name}.png"));
    cx.background_spawn(async move {
        let mut bytes = frame.bytes;
        match frame.format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                for pixel in bytes.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
            }
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {}
            format => bail!("unhandled capture format {format:?}"),
        }
        image::save_buffer_with_format(
            path,
            &bytes,
            frame.width,
            frame.height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )?;
        Ok::<_, anyhow::Error>(())
    })
    .await?;
    Ok(info)
}

async fn exercise(window: WindowHandle<Player>, dir: &Path, cx: &mut AsyncApp) -> Result<()> {
    let (stats, media) = window.update(cx, |app, _, _| {
        (app.measurements.clone(), app.runtime.media_info().clone())
    })?;
    let deadline = Instant::now() + Duration::from_secs(12);
    while stats.lock().unwrap().frames < 4 {
        if let Some(error) = window.update(cx, |app, _, _| app.error.clone())? {
            bail!("{error}");
        }
        ensure!(
            Instant::now() < deadline,
            "waiting for actual video frames timed out"
        );
        delay(cx, 40).await;
    }
    delay(cx, 700).await;
    let layout = window.update(cx, |app, win, _| Layout::new(win, app.aspect))?;
    let start_moves = window.update(cx, |app, _, _| app.pointer_moves)?;
    stats.lock().unwrap().begin();
    delay(cx, 4200).await;
    let baseline = stats.lock().unwrap().finish()?;
    let mut phases = serde_json::Map::new();
    phases.insert("baseline".into(), baseline);
    for dragging in [false, true] {
        let name = if dragging { "drag" } else { "hover" };
        let track = layout.transport.progress_rect;
        let x = |ratio: f32| track.x as f32 + track.width as f32 * ratio;
        let y = (track.y + track.height / 2) as f32;
        if dragging {
            input(window, cx, x(0.2), y, Input::Move(false))?;
            input(window, cx, x(0.2), y, Input::Down)?;
        }
        stats.lock().unwrap().begin();
        let start = Instant::now();
        let mut sent = 0;
        while start.elapsed().as_secs_f32() < 4.2 {
            let t = start.elapsed().as_secs_f32() / 4.2;
            let ratio = if dragging {
                0.2 + 0.35 * t
            } else {
                0.5 + 0.46 * (t * 25.).sin()
            };
            input(window, cx, x(ratio), y, Input::Move(dragging))?;
            sent += 1;
            delay(cx, 8).await;
        }
        let mut metrics = stats.lock().unwrap().finish()?;
        metrics["input_moves_sent"] = json!(sent);
        if dragging {
            let preview = window.update(cx, |app, _, _| (app.drag, app.seek_commits))?;
            ensure!(
                preview.0.is_some_and(|r| (r - 0.55).abs() < 0.025) && preview.1 == 0,
                "drag did not preview through the timeline: {preview:?}"
            );
            input(window, cx, x(0.55), y, Input::Up)?;
            let target = media
                .duration
                .context("probe requires a seekable VOD")?
                .mul_f64(0.55);
            let until = Instant::now() + Duration::from_secs(3);
            loop {
                let (snapshot, count) =
                    window.update(cx, |app, _, _| (app.runtime.snapshot(), app.seek_commits))?;
                if count == 1
                    && snapshot.timeline.position.abs_diff(target) < Duration::from_secs(1)
                {
                    metrics["target_s"] = json!(target.as_secs_f64());
                    metrics["observed_s"] = json!(snapshot.timeline.position.as_secs_f64());
                    break;
                }
                ensure!(Instant::now() < until, "seek was not applied");
                delay(cx, 60).await;
            }
        }
        phases.insert(name.into(), metrics);
    }
    // Exercise the optional context menu away from the normal transport.
    let bar = layout.transport.bar_rect;
    let (x, y) = (bar.x as f32, bar.y.saturating_sub(96) as f32);
    input(window, cx, x, y, Input::ContextMenu)?;
    let anchor = window
        .update(cx, |app, _, _| app.menu)?
        .context("speed menu did not open")?;
    delay(cx, 100).await;
    let menu = capture(window, dir, "menu", cx).await?;
    let rate = 1.5;
    let rect = layout.rate_rect(rate, Some(anchor));
    click(
        window,
        cx,
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    )?;
    ensure!(
        window.update(cx, |app, _, _| app.menu.is_none()
            && app.runtime.snapshot().playback_rate == rate)?,
        "menu rate did not reach libmpv"
    );

    let play = layout.button(PlaybackUiAction::TogglePause);
    let (x, y) = (
        (play.x + play.width / 2) as f32,
        (play.y + play.height / 2) as f32,
    );
    click(window, cx, x, y)?;
    ensure!(
        window.update(cx, |app, _, _| app.runtime.snapshot().state
            == player_runtime::PresentationState::Paused)?,
        "pause did not reach libmpv"
    );
    click(window, cx, x, y)?;
    ensure!(
        window.update(cx, |app, _, _| app.runtime.snapshot().state
            == player_runtime::PresentationState::Playing)?,
        "resume did not reach libmpv"
    );
    // Move away from the icons so the ordinary view includes their resting appearance.
    input(window, cx, x, y - 52., Input::Move(false))?;
    delay(cx, 125).await;
    let controls = capture(window, dir, "controls", cx).await?;
    let (moves, commits, selected_rate, embedded_format) = window.update(cx, |app, _, _| {
        (
            app.pointer_moves - start_moves,
            app.seek_commits,
            app.runtime.snapshot().playback_rate,
            app.surface.as_ref().map(|s| format!("{:?}", s.format())),
        )
    })?;
    ensure!(moves > 40, "player did not receive the pointer events");
    ensure!(
        commits == 1 && selected_rate == rate,
        "unexpected final transport state"
    );
    let state = stats.lock().unwrap();
    ensure!(
        state.error.is_none(),
        "video worker failed: {:?}",
        state.error
    );
    let stream = media.best_video.as_ref().map(|v| {
        json!({
            "codec": v.codec, "width": v.width, "height": v.height, "fps": v.frame_rate
        })
    });
    let report = json!({"source": media.source_uri, "input": state.input, "frames": state.frames, "pointer_moves_received": moves,
        "stream": stream, "embedded_format": embedded_format, "debug_assertions": cfg!(debug_assertions),
        "interval_definition": "interval between worker observations of WGPUI consuming successive video surfaces; panel scanout is not measured",
        "phases": phases, "captures": {"menu": menu, "controls": controls}, "selected_rate": selected_rate, "seek_commits": commits, "pause_resume": true});
    std::fs::write(dir.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}
