mod controls;
#[path = "../../basic-player/src/desktop_symbols.rs"]
#[allow(dead_code)]
mod desktop_symbols;
#[path = "../../basic-player/src/desktop_transport.rs"]
mod desktop_transport;
mod probe;
mod video;

use anyhow::{Context as _, Result, bail};
use controls::Layout;
use player_host_desktop::{normalize_desktop_host_source_uri, open_mpv_window_runtime};
use player_render_wgpu::PlaybackUiAction;
use player_runtime::{PlayerRuntime, PlayerRuntimeCommand};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::AtomicBool, mpsc};
use std::time::Duration;
use wgpui::{prelude::*, *};

struct Player {
    runtime: PlayerRuntime,
    surface: Option<WgpuSurfaceHandle>,
    aspect: f32,
    menu: Option<Point<Pixels>>,
    visibility: controls::Visibility,
    icons: controls::Icons,
    drag: Option<f64>,
    seek_commits: usize,
    pointer_moves: usize,
    focus: FocusHandle,
    error: Option<String>,
    measurements: Arc<Mutex<probe::Measurements>>,
}

impl Player {
    fn command(&mut self, command: PlayerRuntimeCommand, cx: &mut Context<Self>) -> bool {
        let result = self.runtime.dispatch(command);
        let ok = result.is_ok();
        if let Err(error) = result {
            self.error = Some(error.to_string());
        }
        cx.notify();
        ok
    }

    fn act(&mut self, action: PlaybackUiAction, cx: &mut Context<Self>) {
        use PlaybackUiAction::*;
        let time = self.runtime.snapshot().timeline;
        let step = Duration::from_secs(5);
        let command = match action {
            TogglePause => PlayerRuntimeCommand::TogglePause,
            Stop => PlayerRuntimeCommand::Stop,
            SetRate(rate) => PlayerRuntimeCommand::SetPlaybackRate { rate },
            action => {
                let Some(range) = time.seekable_range.filter(|_| time.is_seekable) else {
                    return;
                };
                let position = match action {
                    SeekStart => range.start,
                    SeekEnd => range.end,
                    SeekBack => time.position.saturating_sub(step).max(range.start),
                    SeekForward => time.position.saturating_add(step).min(range.end),
                    SeekToRatio(r) => {
                        let Some(position) = time.position_for_ratio(f64::from(r)) else {
                            return;
                        };
                        position
                    }
                    _ => unreachable!(),
                };
                PlayerRuntimeCommand::SeekTo { position }
            }
        };
        self.menu = None;
        self.interact(cx);
        self.command(command, cx);
    }

    fn interact(&mut self, cx: &mut Context<Self>) {
        if self.visibility.show() {
            cx.notify();
        }
    }

    fn begin_seek(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let timeline = self.runtime.snapshot().timeline;
        if timeline.is_seekable && timeline.seekable_range.is_some() {
            self.drag = Some(Layout::new(window, self.aspect).seek_ratio(event.position.x));
            cx.notify();
        }
    }

    fn pointer(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pointer_moves += 1;
        self.interact(cx);
        if self.drag.is_some() && event.dragging() {
            self.drag = Some(Layout::new(window, self.aspect).seek_ratio(event.position.x));
            cx.notify();
        }
    }

    fn finish_seek(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            let ratio = Layout::new(window, self.aspect).seek_ratio(event.position.x);
            if let Some(position) = self.runtime.snapshot().timeline.position_for_ratio(ratio)
                && self.command(PlayerRuntimeCommand::SeekTo { position }, cx)
            {
                self.seek_commits += 1;
            }
            cx.notify();
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.error.is_some() {
            return;
        }
        let before = self.runtime.snapshot();
        if let Err(error) = self.runtime.advance() {
            self.error = Some(error.to_string());
        }
        self.runtime.drain_events();
        if let Some(error) = &self.measurements.lock().unwrap().error {
            self.error = Some(error.clone());
        }
        let snapshot = self.runtime.snapshot();
        if before.timeline.position != snapshot.timeline.position
            || before.state != snapshot.state
            || self.error.is_some()
            || self.visibility.hide_due()
        {
            cx.notify();
        }
    }
}

impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = Layout::new(window, self.aspect);
        let mut root = div()
            .id("player")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x000000))
            .on_mouse_move(cx.listener(Self::pointer))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_seek))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_seek))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.menu = Some(e.position);
                    this.interact(cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                match e.keystroke.key.as_str() {
                    "space" | " " => this.act(PlaybackUiAction::TogglePause, cx),
                    "f" => window.toggle_fullscreen(),
                    "escape" if this.menu.take().is_some() => cx.notify(),
                    "escape" if window.is_fullscreen() => window.toggle_fullscreen(),
                    _ => {}
                }
            }));
        if let Some(surface) = &self.surface {
            root = root.child(
                wgpu_surface(surface.clone())
                    .hold_size(true)
                    .w(px(layout.video_width))
                    .h(px(layout.video_height)),
            );
        }
        root = root.child(controls::transport(self, &layout, window, cx));
        if let Some(error) = &self.error {
            root = root.child(
                div()
                    .absolute()
                    .top(px(12.))
                    .p(px(12.))
                    .bg(rgb(0x3b2429))
                    .text_color(rgb(0xffffff))
                    .child(error.clone()),
            );
        }
        root
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let source = args
        .next()
        .context("usage: vesper-wgpui-host MEDIA [--probe DIRECTORY] [--display INDEX]")?;
    let mut probe_dir: Option<PathBuf> = None;
    let mut display_index: Option<usize> = None;
    while let Some(key) = args.next() {
        match key.as_str() {
            "--probe" => probe_dir = Some(args.next().context("missing probe directory")?.into()),
            "--display" => {
                display_index = Some(args.next().context("missing display index")?.parse()?)
            }
            _ => bail!("unknown option {key}"),
        }
    }
    if let Some(dir) = &probe_dir {
        std::fs::create_dir_all(dir)?;
    }
    let source = normalize_desktop_host_source_uri(source)?;
    let label = Path::new(&source)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Video")
        .to_owned();
    let (tx, rx) = mpsc::sync_channel(1);
    let (mut bootstrap, output) =
        open_mpv_window_runtime(&source, &AtomicBool::new(false), move || {
            let _ = tx.try_send(());
        })?;
    let first = output
        .take_frame()?
        .context("missing initial libmpv frame")?;
    let (width, height) = video::dimensions(&first);
    let surface_format = match &first {
        player_render_wgpu::VideoFrameTexture::Hdr(_) => wgpu::TextureFormat::Rgba16Float,
        _ => wgpu::TextureFormat::Rgba8Unorm,
    };
    let measurement = Arc::new(Mutex::new(probe::Measurements::default()));
    let outcome = Arc::new(Mutex::new(None));
    let completed = outcome.clone();
    let testing = probe_dir.is_some();
    Application::new().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.), px(540.)), cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let handle = cx.open_window(
            WindowOptions {
                focus: !testing,
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(440.), px(320.))),
                ..Default::default()
            },
            |window, cx| {
                if !testing {
                    cx.activate(false);
                }
                window.set_window_title(&format!("Vesper · {label}"));
                let surface = window.create_wgpu_surface(width, height, surface_format);
                let mut error = display_index.and_then(|index| {
                    probe::place_window(window, index)
                        .err()
                        .map(|e| e.to_string())
                });
                if let Some(handle) = surface.clone() {
                    let m = measurement.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = video::run(handle, output, first, rx, m.clone()) {
                            m.lock().unwrap().error = Some(format!("{e:#}"));
                        }
                    });
                    if let Err(e) = bootstrap.runtime.dispatch(PlayerRuntimeCommand::Play) {
                        error = Some(e.to_string());
                    }
                } else {
                    error = Some("This window could not create an embedded WGPU surface.".into());
                }
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(window, cx);
                    cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(125))
                                .await;
                            if this
                                .update(cx, |this: &mut Player, cx| this.tick(cx))
                                .is_err()
                            {
                                break;
                            }
                        }
                    })
                    .detach();
                    Player {
                        runtime: bootstrap.runtime,
                        surface,
                        aspect: width as f32 / height as f32,
                        menu: None,
                        visibility: controls::Visibility::new(),
                        icons: controls::Icons::new(),
                        drag: None,
                        seek_commits: 0,
                        pointer_moves: 0,
                        focus,
                        error,
                        measurements: measurement,
                    }
                })
            },
        );
        match handle {
            Ok(handle) => {
                if let Some(dir) = probe_dir {
                    probe::start(handle, dir, completed, cx);
                }
            }
            Err(error) => {
                *completed.lock().unwrap() = Some(Err(error.to_string()));
                cx.quit();
            }
        }
    });
    match outcome.lock().unwrap().take() {
        Some(Err(error)) => bail!("{error}"),
        None if testing => bail!("probe closed before completion"),
        _ => Ok(()),
    }
}
