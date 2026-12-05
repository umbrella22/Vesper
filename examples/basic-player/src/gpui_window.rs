//! The desktop window owns GPUI input and layout. libmpv owns the media clock.
use crate::{
    DesktopPlayerApp,
    controls::{self, Icons, Layout, Visibility},
    desktop_symbols::DesktopSymbol,
    desktop_ui::{ControlAction, DesktopSidebarTab, is_scrubbable_timeline},
    gpui_video::FrameInfo,
    sidebar, theme,
};
use anyhow::{Context as _, Result};
use player_runtime::{PlayerRuntime, PlayerRuntimeCommand, PlayerSnapshot};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use wgpui::{prelude::*, *};

pub(super) struct Player {
    pub app: DesktopPlayerApp,
    pub icons: Icons,
    pub visibility: Visibility,
    pub menu: Option<Point<Pixels>>,
    pub speed_menu: bool,
    pub shortcuts_open: bool,
    pub drag: Option<f64>,
    pub hover_ratio: Option<f64>,
    pub volume_drag: bool,
    pub sidebar_open: bool,
    pub audio_menu: bool,
    pub examples_menu: bool,
    focus: FocusHandle,
    dialog_pending: bool,
    title: String,
    display_check: Option<(Instant, FrameInfo)>,
    refresh: Option<u32>,
    last_consumed: u64,
    window_hdr: bool,
}

#[cfg(all(test, feature = "window-tests"))]
pub(super) mod window_tests;

#[cfg(not(all(test, feature = "window-tests")))]
pub fn run(source: Option<String>) -> Result<()> {
    let error = Rc::new(RefCell::new(None));
    let failed = error.clone();
    Application::new()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            if let Err(e) = open(source, crate::resume::ResumeStore::default(), cx) {
                *failed.borrow_mut() = Some(e);
                cx.quit();
            }
        });
    error.take().map_or(Ok(()), Err)
}

fn clipboard_media_url(text: &str) -> Option<&str> {
    let text = text.trim();
    if text.chars().any(char::is_whitespace) {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && text.get(url.scheme().len()..)?.starts_with("://")
        && url.has_host())
    .then_some(text)
}

fn open(
    source: Option<String>,
    history: crate::resume::ResumeStore,
    cx: &mut App,
) -> Result<WindowHandle<Player>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(size(px(1280.), px(720.)), cx)),
        window_min_size: Some(size(px(760.), px(420.))),
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        cx.new(|cx| Player::new(source, history, window, cx))
    })
}

impl Player {
    fn new(
        source: Option<String>,
        history: crate::resume::ResumeStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (wake, receiver) = flume::bounded(1);
        let sidebar_open = false;
        let mut app = DesktopPlayerApp::new(source.clone(), wake, history);
        if let Some(source) = source
            && let Err(error) = app.request_source_launch(source, None)
        {
            app.fail_launch(error);
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.observe_window_bounds(window, |this, _, cx| {
            this.display_check = None;
            let _ = this.app.wake.try_send(());
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.drag = None;
                this.volume_drag = false;
                this.hover_ratio = None;
                this.close_popovers();
                cx.notify();
            }
        })
        .detach();
        // Media frames go straight from the upload worker to the compositor.
        // Only lifecycle changes wake the UI between its progress updates.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(delay) = this.update_in(cx, |this, window, cx| this.update(window, cx))
                else {
                    break;
                };
                let wake = receiver.recv_async();
                let timer = cx.background_executor().timer(delay);
                if !futures_lite::future::race(async { wake.await.is_ok() }, async {
                    timer.await;
                    true
                })
                .await
                {
                    break;
                }
            }
        })
        .detach();
        let title = app.window_title();
        window.set_window_title(&title);
        Self {
            app,
            icons: Icons::default(),
            visibility: Visibility::new(),
            focus,
            menu: None,
            speed_menu: false,
            shortcuts_open: false,
            drag: None,
            hover_ratio: None,
            volume_drag: false,
            sidebar_open,
            audio_menu: false,
            examples_menu: false,
            dialog_pending: false,
            title,
            display_check: None,
            refresh: None,
            last_consumed: 0,
            window_hdr: false,
        }
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.app
            .runtime
            .as_ref()
            .map(PlayerRuntime::snapshot)
            .unwrap_or_else(|| self.app.host_snapshot())
    }

    fn update(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Duration {
        let gen_before = self.app.launch.generation();
        let now = Instant::now();
        let before = self
            .app
            .runtime
            .as_ref()
            .map(|r| (r.presentation_state(), r.progress().position()));
        let mut changed = false;
        if self.app.video.is_none() && self.window_hdr {
            window.set_wgpu_output(None);
            self.window_hdr = false;
        }
        if let Some(prepared) = self.app.launch.take_result() {
            if let Err(e) = prepared.and_then(|p| self.app.activate(p, window)) {
                self.app.fail_launch(e);
            }
            changed = true;
        }
        if let Err(error) = self.advance(window, cx) {
            self.app.fail_launch(error);
            changed = true;
        }
        let result = self
            .app
            .drain_planner_events()
            .and_then(|planned| Ok(self.app.drain_download_updates()? || planned));
        match result {
            Ok(updated) => changed |= updated,
            Err(e) => {
                tracing::warn!(%e, "desktop download update failed");
                self.app.download_message = Some(e.to_string());
                changed = true;
            }
        }
        if self.app.video.is_none() && self.window_hdr {
            window.set_wgpu_output(None);
            self.window_hdr = false;
        }
        if self.app.smoke_script.enabled {
            if self.app.smoke_script.step == crate::BasicPlayerSmokeScriptStep::ShowOverlay {
                self.visibility.show();
            }
            match self.app.run_smoke_script_if_due() {
                Ok(updated) => changed |= updated,
                Err(e) => {
                    self.app.fail_launch(e);
                    changed = true;
                }
            }
            if self.app.smoke_script.exit_due(now) {
                tracing::info!("basic-player smoke script completed");
                window.remove_window();
            }
        }
        let after = self
            .app
            .runtime
            .as_ref()
            .map(|r| (r.presentation_state(), r.progress().position()));
        let title = self.app.window_title();
        if self.title != title {
            window.set_window_title(&title);
            self.title = title;
        }
        let pinned = self.app.host_message.is_some()
            || self.menu.is_some()
            || self.speed_menu
            || self.shortcuts_open
            || self.drag.is_some()
            || self.volume_drag
            || self.audio_menu
            || self.sidebar_open
            || self.app.resume_from.is_some()
            || self.app.runtime.as_ref().is_some_and(|r| {
                r.presentation_state() != player_runtime::PresentationState::Playing
            });
        if changed
            || before != after
            || (!pinned && self.visibility.hide_due())
            || gen_before != self.app.launch.generation()
        {
            cx.notify();
        }
        let delay = if self.app.runtime.is_some()
            || !self.app.pending_downloads.is_empty()
            || self.app.sidebar_tab == crate::DesktopSidebarTab::Downloads
        {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(1)
        };
        [
            self.app.play_after_paint,
            self.app.smoke_script.next_deadline(),
        ]
        .into_iter()
        .flatten()
        .map(|t| t.saturating_duration_since(Instant::now()))
        .fold(delay, Duration::min)
    }

    fn advance(&mut self, window: &Window, cx: &mut Context<Self>) -> Result<()> {
        let Some(video) = &mut self.app.video else {
            return Ok(());
        };
        let status = video.status();
        if let Some(error) = status.error {
            anyhow::bail!("{error}");
        }
        let now = Instant::now();
        let runtime = self.app.runtime.as_mut().context("missing video runtime")?;
        if self.display_check.is_none_or(|(last, info)| {
            info != status.info || now.duration_since(last) >= Duration::from_secs(1)
        }) {
            let refresh = window
                .display(cx)
                .and_then(|d| d.refresh_interval())
                .filter(|d| !d.is_zero())
                .map(|d| (1000. / d.as_secs_f64()).round() as u32);
            let fps = runtime
                .media_info()
                .best_video
                .as_ref()
                .and_then(|v| v.frame_rate)
                .map(|f| f * f64::from(runtime.playback_rate()));
            if self.display_check.is_none() || self.refresh != refresh {
                tracing::info!(
                    refresh_millihertz = refresh,
                    source_fps = fps,
                    "desktop display cadence"
                );
            }
            let resized = self
                .display_check
                .is_none_or(|(_, info)| info.size != status.info.size);
            self.display_check = Some((now, status.info));
            self.refresh = refresh;
            video.configure(window, status.info, refresh, fps)?;
            self.window_hdr = video.extended_output();
            if resized {
                cx.notify();
            }
        }
        if self
            .app
            .play_after_paint
            .is_some_and(|deadline| status.consumed > 0 || now >= deadline)
        {
            tracing::info!(
                source_generation = self.app.launch.generation(),
                first_frame_consumed = status.consumed > 0,
                "desktop deferred play"
            );
            self.app.play_after_paint = None;
            runtime.dispatch(PlayerRuntimeCommand::Play)?;
        }
        let was_playing =
            runtime.presentation_state() == player_runtime::PresentationState::Playing;
        runtime.advance()?;
        let deadline = runtime.next_deadline();
        if self.last_consumed == 0 && status.consumed > 0 {
            tracing::info!(
                source_generation = self.app.launch.generation(),
                "desktop renderer presented first playback frame"
            );
        }
        let advanced = status.consumed != self.last_consumed;
        if self.app.playback_debug.enabled {
            self.app.playback_debug.observe_video_present(
                status.consumed,
                status.replaced,
                self.refresh,
            );
        }
        self.last_consumed = status.consumed;
        self.app
            .observe_playback_debug_tick(advanced, now.elapsed().as_millis(), deadline);
        let generation = self.app.launch.generation();
        if self.app.handle_runtime_events(was_playing)? {
            cx.notify();
        }
        if generation != self.app.launch.generation() {
            self.source_changed();
        }
        Ok(())
    }

    pub fn close_popovers(&mut self) {
        self.menu = None;
        self.speed_menu = false;
        self.audio_menu = false;
        self.examples_menu = false;
        self.shortcuts_open = false;
    }

    pub fn action(&mut self, action: ControlAction, cx: &mut Context<Self>) {
        if !self.app.is_control_action_available(action) {
            return;
        }
        self.close_popovers();
        self.visibility.show();
        if action == ControlAction::OpenLocalFile {
            self.pick_file(cx);
        } else {
            let generation = self.app.launch.generation();
            if let Err(e) = self.app.perform_control_action_logged("gpui", action) {
                tracing::warn!(%e, ?action, "desktop action failed");
                if matches!(
                    action,
                    ControlAction::DownloadPrimaryAction(_)
                        | ControlAction::DownloadExport(_)
                        | ControlAction::DownloadRemove(_)
                ) {
                    self.app.download_message = Some(e.to_string());
                } else {
                    self.app.host_message = Some(e.to_string());
                }
            }
            if self.app.launch.generation() != generation {
                self.source_changed();
            }
            if matches!(action, ControlAction::SetRate(_)) {
                self.display_check = None;
            }
        }
        let _ = self.app.wake.try_send(());
        cx.notify();
    }

    fn source_changed(&mut self) {
        self.close_popovers();
        self.drag = None;
        self.volume_drag = false;
        self.hover_ratio = None;
        self.display_check = None;
        self.last_consumed = 0;
        self.visibility.show();
    }

    pub fn open_paths(
        &mut self,
        paths: &[std::path::PathBuf],
        append: bool,
        cx: &mut Context<Self>,
    ) {
        let generation = self.app.launch.generation();
        if let Err(error) = self.app.open_files(paths, append) {
            self.app.host_message = Some(error.to_string());
        }
        if self.app.launch.generation() != generation {
            self.source_changed();
        }
        let _ = self.app.wake.try_send(());
        cx.notify();
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        if self.dialog_pending {
            return;
        }
        self.dialog_pending = true;
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open media".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = pick.await;
            let _ = this.update(cx, |this, cx| {
                this.dialog_pending = false;
                match result {
                    Ok(Ok(Some(paths))) => {
                        this.open_paths(&paths, false, cx);
                    }
                    Ok(Err(e)) => this.app.host_message = Some(e.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn paste_url(&mut self, item: Option<ClipboardItem>, cx: &mut Context<Self>) {
        let Some(text) = item.and_then(|item| item.text()) else {
            return;
        };
        if let Some(url) = clipboard_media_url(&text) {
            match self.app.request_source_launch(url.to_owned(), None) {
                Ok(()) => self.source_changed(),
                Err(error) => self.app.fail_launch(error),
            }
            let _ = self.app.wake.try_send(());
            cx.notify();
        }
    }

    pub fn open_copied_link(&mut self, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard();
        if item
            .as_ref()
            .and_then(|c| c.text())
            .as_deref()
            .and_then(clipboard_media_url)
            .is_none()
        {
            self.app.host_message =
                Some("Copy an HTTP or HTTPS media link, then choose Open copied link.".into());
            cx.notify();
            return;
        }
        self.paste_url(item, cx);
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.examples_menu = false;
        self.visibility.show();
        cx.notify();
    }

    pub fn open_playlist_drawer(&mut self, cx: &mut Context<Self>) {
        if self.sidebar_open && self.app.sidebar_tab == DesktopSidebarTab::Playlist {
            self.sidebar_open = false;
        } else {
            self.app.sidebar_tab = DesktopSidebarTab::Playlist;
            self.sidebar_open = true;
        }
        self.close_popovers();
        self.visibility.show();
        cx.notify();
    }

    pub fn open_downloads_drawer(&mut self, cx: &mut Context<Self>) {
        if self.sidebar_open && self.app.sidebar_tab == DesktopSidebarTab::Downloads {
            self.sidebar_open = false;
        } else {
            self.app.sidebar_tab = DesktopSidebarTab::Downloads;
            self.sidebar_open = true;
        }
        self.close_popovers();
        self.visibility.show();
        cx.notify();
    }

    pub fn set_volume_exact(&mut self, percent: u8, cx: &mut Context<Self>) {
        let percent = percent.min(100);
        if let Some(runtime) = self.app.runtime.as_mut() {
            match runtime.set_volume(percent) {
                Ok(()) => {
                    self.app.volume = percent;
                    if percent > 0 && self.app.muted && runtime.set_muted(false).is_ok() {
                        self.app.muted = false;
                    }
                }
                Err(e) => self.app.host_message = Some(e.to_string()),
            }
        }
        self.visibility.show();
        cx.notify();
    }

    pub fn set_volume(&mut self, delta: i16, cx: &mut Context<Self>) {
        let percent = (i16::from(self.app.volume) + delta).clamp(0, 100) as u8;
        if let Some(runtime) = self.app.runtime.as_mut() {
            match runtime.set_volume(percent) {
                Ok(()) => self.app.volume = percent,
                Err(e) => self.app.host_message = Some(e.to_string()),
            }
        }
        self.visibility.show();
        cx.notify();
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let muted = !self.app.muted;
        if let Some(runtime) = self.app.runtime.as_mut() {
            match runtime.set_muted(muted) {
                Ok(()) => self.app.muted = muted,
                Err(e) => self.app.host_message = Some(e.to_string()),
            }
        }
        self.visibility.show();
        cx.notify();
    }

    pub fn layout(&self, window: &Window) -> Layout {
        let aspect = self
            .app
            .video
            .as_ref()
            .map(|v| v.status().info.size)
            .map_or(16. / 9., |(w, h)| w as f32 / h.max(1) as f32);
        Layout::new(window, aspect, self.sidebar_open)
    }

    pub fn begin_seek(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.app.runtime.is_some() && is_scrubbable_timeline(&self.snapshot()) {
            self.drag = Some(self.layout(window).seek_ratio(event.position.x));
            self.visibility.show();
            cx.notify();
        }
    }

    fn pointer(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut needs_notify = self.visibility.show();
        let layout = self.layout(window);
        if self.drag.is_some() && e.dragging() {
            self.drag = Some(layout.seek_ratio(e.position.x));
            needs_notify = true;
        } else if self.volume_drag && e.dragging() {
            let pct = layout.volume_percent(e.position.x);
            self.set_volume_exact(pct, cx);
            return;
        }
        let next_hover = if self.app.runtime.is_some()
            && is_scrubbable_timeline(&self.snapshot())
            && layout.transport.progress_hit_rect.contains(
                f32::from(e.position.x).max(0.) as u32,
                f32::from(e.position.y).max(0.) as u32,
            ) {
            Some(layout.seek_ratio(e.position.x))
        } else {
            None
        };
        if self.hover_ratio != next_hover {
            self.hover_ratio = next_hover;
            needs_notify = true;
        }
        if needs_notify {
            cx.notify();
        }
    }

    fn finish_seek(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.volume_drag {
            self.volume_drag = false;
            cx.notify();
        }
        if self.drag.take().is_some() {
            let ratio = self.layout(window).seek_ratio(e.position.x);
            tracing::info!(ratio, "desktop UI seek committed");
            self.action(ControlAction::SeekToRatio(ratio as f32), cx);
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.to_ascii_lowercase();
        let plain = event.keystroke.modifiers == Modifiers::default();
        if event.is_held && !(plain && matches!(key.as_str(), "up" | "down")) {
            return;
        }
        if key == "v" && event.keystroke.modifiers == Modifiers::secondary_key(cx) {
            self.paste_url(cx.read_from_clipboard(), cx);
            cx.stop_propagation();
            return;
        }
        if key == "o" && event.keystroke.modifiers == Modifiers::secondary_key(cx) {
            self.action(ControlAction::OpenLocalFile, cx);
            cx.stop_propagation();
            return;
        }
        if (key == "?" || (key == "/" && event.keystroke.modifiers.shift))
            && !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
        {
            self.close_popovers();
            self.shortcuts_open = !self.shortcuts_open;
            cx.notify();
            return;
        }
        let action = match key.as_str() {
            "escape" => {
                if self.audio_menu
                    || self.speed_menu
                    || self.examples_menu
                    || self.shortcuts_open
                    || self.menu.is_some()
                {
                    self.close_popovers();
                    cx.notify();
                } else if self.sidebar_open && self.app.video.is_some() {
                    self.sidebar_open = false;
                    cx.notify();
                } else if window.is_fullscreen() {
                    window.toggle_fullscreen();
                } else {
                    window.remove_window();
                }
                return;
            }
            "f" => {
                window.toggle_fullscreen();
                return;
            }
            "space" | " " => ControlAction::TogglePause,
            "m" if plain => return self.toggle_mute(cx),
            "up" if plain => return self.set_volume(5, cx),
            "down" if plain => return self.set_volume(-5, cx),
            "q" if plain => return self.toggle_sidebar(cx),
            "left" => ControlAction::SeekBack,
            "right" => ControlAction::SeekForward,
            "home" => ControlAction::SeekStart,
            "end" => ControlAction::SeekEnd,
            "s" => ControlAction::Stop,
            "0" => ControlAction::SetRate(0.5),
            "1" => ControlAction::SetRate(1.),
            "2" => ControlAction::SetRate(2.),
            "3" => ControlAction::SetRate(3.),
            "h" => ControlAction::OpenHlsDemo,
            "d" => ControlAction::OpenDashDemo,
            "o" => ControlAction::OpenLocalFile,
            "[" | "]" if self.app.runtime.is_some() => {
                if let Err(e) = self.app.step_playback_rate(if key == "[" { -1 } else { 1 }) {
                    self.app.host_message = Some(e.to_string());
                }
                self.display_check = None;
                self.visibility.show();
                cx.notify();
                return;
            }
            _ => return,
        };
        self.action(action, cx);
    }
}

impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.icons.set_scale(window.scale_factor());
        let layout = self.layout(window);
        let snap = self.snapshot();
        let has_video = self.app.video.is_some();
        let is_loading =
            !has_video && self.app.launch_status == Some(crate::SourceLaunchStatus::Loading);

        let mut stage = div()
            .relative()
            .overflow_hidden()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(if has_video {
                theme::STAGE_VOID
            } else {
                theme::CANVAS_BG
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.close_popovers();
                    this.visibility.show();
                    if this.app.video.is_some() && e.click_count == 2 {
                        window.toggle_fullscreen();
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.close_popovers();
                    this.menu = Some(e.position);
                    this.visibility.show();
                    cx.notify();
                }),
            );

        if let Some(video) = &self.app.video {
            stage = stage.child(
                wgpu_surface(video.surface.clone())
                    .hold_size(true)
                    .w(px(layout.video_width))
                    .h(px(layout.video_height)),
            );
        } else if is_loading {
            stage = stage.child(
                div()
                    .px(px(18.))
                    .py(px(12.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgba(theme::BORDER_HUD))
                    .bg(rgb(theme::SURFACE_ELEVATED))
                    .shadow(theme::hud_shadows())
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(theme::status_dot(theme::AMBER))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(format!("Opening {}…", self.app.current_source_label())),
                    ),
            );
        } else {
            stage = stage.child(sidebar::empty_stage(self, cx));
        }

        stage = stage.child(controls::transport(self, &layout, window, cx));

        if let Some(message) = &self.app.host_message {
            let is_error = self.app.launch_status == Some(crate::SourceLaunchStatus::Failed);
            stage = stage.child(
                div()
                    .id("host-toast")
                    .absolute()
                    .top(px(68.))
                    .max_w(px(520.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(if is_error {
                        theme::tint(theme::DANGER, 96)
                    } else {
                        rgba(theme::BORDER_HUD)
                    })
                    .bg(rgba(theme::SURFACE_POPOVER))
                    .shadow(theme::popover_shadows())
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(theme::status_dot(if is_error {
                        theme::DANGER
                    } else {
                        theme::AMBER
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(rgb(theme::TEXT_PRIMARY))
                            .child(message.clone()),
                    )
                    .child(
                        div()
                            .id("dismiss-host-toast")
                            .w(px(22.))
                            .h(px(22.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.host_message = None;
                                cx.notify();
                            }))
                            .child(self.icons.symbol(
                                DesktopSymbol::Close,
                                12,
                                theme::TEXT_SECONDARY,
                            )),
                    ),
            );
        }

        if self.speed_menu {
            stage = stage.child(crate::media_menu::speed_menu(self, &layout, cx));
        }
        if self.audio_menu {
            stage = stage.child(crate::media_menu::audio_menu(self, &layout, cx));
        }
        if let Some(position) = self.app.resume_from {
            stage = stage.child(crate::media_menu::resume_prompt(position, cx));
        }
        if self.shortcuts_open {
            stage = stage.child(crate::media_menu::shortcuts_modal(self, cx));
        }

        let mut root = div()
            .id("desktop-player")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(rgb(theme::CANVAS_BG))
            .on_mouse_move(cx.listener(Self::pointer))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_seek))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_seek))
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !inside && this.drag.is_none() && !this.volume_drag {
                    this.hover_ratio = None;
                    this.visibility.leave();
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, files: &ExternalPaths, window, cx| {
                let over_sidebar = this.sidebar_open
                    && f32::from(window.mouse_position().x)
                        >= (this.layout(window).width as f32 - 352.0);
                tracing::debug!(
                    count = files.paths().len(),
                    over_sidebar,
                    "desktop file drop"
                );
                this.open_paths(files.paths(), over_sidebar, cx);
            }))
            .on_key_down(cx.listener(Self::key))
            .child(stage);

        if self.sidebar_open {
            root = root.child(sidebar::panel(
                self,
                &self.app.overlay_view_model(&snap),
                cx,
            ));
        }
        root
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::clipboard_media_url;

    #[test]
    fn queue_paste_preserves_the_media_url_and_ignores_unrelated_text() {
        let signed = "HTTPS://example.org/a%20b.m3u8?sig=A%2fb+9";
        assert_eq!(clipboard_media_url(&format!(" {signed}\n")), Some(signed));
        for text in [
            "",
            "copied title",
            "/a/local/file",
            "file:///tmp/test.mp4",
            "http:missing-slashes",
            "https://",
        ] {
            assert_eq!(clipboard_media_url(text), None);
        }
    }
}
