//! Opt-in ordinary-window regression for the production GPUI host.
use super::*;
use anyhow::{bail, ensure};
use player_render_wgpu::{PlaybackRect, PlaybackUiAction};
use player_runtime::{DownloadTaskStatus, PresentationState};
use std::path::{Path, PathBuf};

async fn delay(cx: &AsyncApp, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}

async fn until(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    what: &str,
    ready: impl Fn(&Player) -> bool,
) -> Result<()> {
    let start = Instant::now();
    loop {
        if handle.update(cx, |p, w, _| {
            ensure!(!w.is_fullscreen(), "expected an ordinary window");
            ensure!(
                p.app.launch_status != Some(crate::SourceLaunchStatus::Failed),
                "{:?}",
                p.app.host_message
            );
            Ok::<_, anyhow::Error>(ready(p))
        })?? {
            return Ok(());
        }
        ensure!(
            start.elapsed() < Duration::from_secs(15),
            "timed out waiting for {what}"
        );
        delay(cx, 30).await;
    }
}

fn input(window: WindowHandle<Player>, cx: &mut AsyncApp, input: impl InputEvent) -> Result<()> {
    AnyWindowHandle::from(window).update(cx, |_, window, cx| {
        window.dispatch_event(input.to_platform_input(), cx);
    })
}

fn move_to(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    pos: Point<Pixels>,
    dragging: bool,
) -> Result<()> {
    input(
        handle,
        cx,
        MouseMoveEvent {
            position: pos,
            pressed_button: dragging.then_some(MouseButton::Left),
            modifiers: Default::default(),
        },
    )
}
fn down(handle: WindowHandle<Player>, cx: &mut AsyncApp, position: Point<Pixels>) -> Result<()> {
    input(
        handle,
        cx,
        MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        },
    )
}
fn up(handle: WindowHandle<Player>, cx: &mut AsyncApp, position: Point<Pixels>) -> Result<()> {
    input(
        handle,
        cx,
        MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        },
    )
}
fn click(handle: WindowHandle<Player>, cx: &mut AsyncApp, pos: Point<Pixels>) -> Result<()> {
    move_to(handle, cx, pos, false)?;
    down(handle, cx, pos)?;
    up(handle, cx, pos)
}
fn center(rect: PlaybackRect) -> Point<Pixels> {
    point(
        px((rect.x + rect.width / 2) as f32),
        px((rect.y + rect.height / 2) as f32),
    )
}

async fn click_sidebar(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    action: ControlAction,
) -> Result<()> {
    let (send, ready) = flume::bounded(1);
    let target = handle.update(cx, |p, w, _| {
        let size = w.viewport_size();
        let target = crate::desktop_overlay_ui::reference_button(
            f32::from(size.width) as u32,
            f32::from(size.height) as u32,
            &p.app.overlay_view_model(&p.snapshot()),
            action,
        );
        w.on_next_frame(move |_, _| {
            let _ = send.try_send(());
        });
        w.refresh();
        target
            .map(center)
            .with_context(|| format!("missing reference button for {action:?}"))
    })??;
    futures_lite::future::race(async { Ok(ready.recv_async().await?) }, async {
        delay(cx, 8000).await;
        bail!("sidebar frame timed out")
    })
    .await?;
    click(handle, cx, target)
}
async fn drop_media(handle: WindowHandle<Player>, cx: &mut AsyncApp, path: &Path) -> Result<()> {
    drop_paths(handle, cx, &[path.to_owned()], point(px(120.), px(120.))).await
}

async fn drop_paths(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    paths: &[PathBuf],
    position: Point<Pixels>,
) -> Result<()> {
    input(
        handle,
        cx,
        FileDropEvent::Entered {
            position,
            paths: ExternalPaths::new(paths.iter().take(1).cloned()),
        },
    )?;
    input(handle, cx, FileDropEvent::Pending { position })?;
    delay(cx, 50).await;
    input(
        handle,
        cx,
        FileDropEvent::Entered {
            position,
            paths: ExternalPaths::new(paths.iter().cloned()),
        },
    )?;
    input(handle, cx, FileDropEvent::Submit { position })
}

fn press(handle: WindowHandle<Player>, cx: &mut AsyncApp, key: &str) -> Result<()> {
    input(
        handle,
        cx,
        KeyDownEvent {
            keystroke: Keystroke::parse(key)?,
            is_held: false,
            prefer_character_input: false,
        },
    )
}
async fn playing(handle: WindowHandle<Player>, cx: &mut AsyncApp) -> Result<()> {
    until(handle, cx, "playing video", |p| {
        p.last_consumed > 1 && p.snapshot().state == PresentationState::Playing
    })
    .await
}
async fn capture(handle: WindowHandle<Player>, cx: &mut AsyncApp) -> Result<FrameCapture> {
    let receiver = handle.update(cx, |_, w, _| {
        w.request_frame_capture()
            .context("window capture unavailable")
    })??;
    futures_lite::future::race(async { Ok(receiver.await??) }, async {
        delay(cx, 8000).await;
        bail!("capture timed out")
    })
    .await
}

fn check_rate_text(frame: &FrameCapture, button: PlaybackRect, scale: f32) -> Result<()> {
    let physical = |logical: u32| (logical as f32 * scale).round() as u32;
    let left = physical(button.x + 5);
    let right = physical(button.x + button.width - 5);
    let top = physical(button.y + 4);
    let bottom = physical(button.y + button.height - 4);
    ensure!(
        right <= frame.width && bottom <= frame.height,
        "speed button outside the capture"
    );

    // The selected button has dark text on a bright fill. Sample inside the rounded
    // border so that only the glyph edges can contribute intermediate shades.
    let mut midtones = std::collections::HashSet::new();
    for y in top..bottom {
        for x in left..right {
            let green = frame.bytes[(y as usize * frame.width as usize + x as usize) * 4 + 1];
            if (64..=160).contains(&green) {
                midtones.insert(green);
            }
        }
    }
    ensure!(
        midtones.len() >= 3,
        "speed label has no smooth glyph edges ({midtones:?})"
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn choose_screen(window: &Window) -> Result<()> {
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSScreen, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Some(index) = std::env::var_os("VESPER_WINDOW_TEST_DISPLAY") else {
        return Ok(());
    };
    let index = index.to_string_lossy().parse::<usize>()?;
    let RawWindowHandle::AppKit(h) = HasWindowHandle::window_handle(window)?.as_raw() else {
        bail!("expected an AppKit view")
    };
    // SAFETY: the real GPUI window owns this view throughout the main-thread callback.
    let view = unsafe { Retained::retain(h.ns_view.as_ptr().cast::<NSView>()) }
        .context("missing NSView")?;
    let native = view.window().context("missing NSWindow")?;
    let screens =
        NSScreen::screens(MainThreadMarker::new().context("expected AppKit main thread")?);
    ensure!(index < screens.len(), "unknown display {index}");
    let screen = screens.objectAtIndex(index);
    let bounds = screen.visibleFrame();
    let mut origin = bounds.origin;
    let frame = native.frame();
    origin.x += (bounds.size.width - frame.size.width) / 2.;
    origin.y += (bounds.size.height - frame.size.height) / 2.;
    native.setFrameOrigin(origin);
    tracing::info!(screen = %screen.localizedName(), current_headroom = screen.maximumExtendedDynamicRangeColorComponentValue(), potential_headroom = screen.maximumPotentialExtendedDynamicRangeColorComponentValue(), "windowed test display");
    Ok(())
}

async fn exercise(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    media: PathBuf,
    hls: PathBuf,
    hdr: Option<PathBuf>,
) -> Result<()> {
    delay(cx, 250).await;
    #[cfg(target_os = "macos")]
    handle.update(cx, |_, w, _| choose_screen(w))??;
    until(handle, cx, "empty stage", |p| {
        p.app.video.is_none() && p.app.playlist_entries.is_empty()
    })
    .await?;
    drop_media(handle, cx, &media).await?;
    playing(handle, cx).await?;
    let (pause, track, rate) = handle.update(cx, |p, w, _| {
        let layout = p.layout(w);
        (
            center(layout.button(PlaybackUiAction::TogglePause)),
            layout.transport.progress_rect,
            center(layout.button(PlaybackUiAction::SetRate(1.5))),
        )
    })?;
    move_to(handle, cx, pause, false)?;
    delay(cx, 250).await;
    click(handle, cx, pause)?;
    until(handle, cx, "pause button", |p| {
        p.snapshot().state == PresentationState::Paused
    })
    .await?;
    let before = handle.update(cx, |p, _, _| p.snapshot().timeline.position)?;
    let point_at = |ratio: f32| {
        point(
            px(track.x as f32 + track.width as f32 * ratio),
            px(track.y as f32 + 1.),
        )
    };
    down(handle, cx, point_at(0.2))?;
    for i in 1..=20 {
        move_to(handle, cx, point_at(0.2 + 0.02 * i as f32), true)?;
        delay(cx, 10).await;
    }
    handle.update(cx, |p, _, _| {
        ensure!(
            p.drag.is_some_and(|r| (r - 0.6).abs() < 0.02),
            "missing drag preview"
        );
        ensure!(
            before.abs_diff(p.snapshot().timeline.position) < Duration::from_millis(150),
            "preview moved the paused media clock"
        );
        Ok::<_, anyhow::Error>(())
    })??;
    up(handle, cx, point_at(0.6))?;
    until(handle, cx, "committed seek", |p| {
        p.drag.is_none()
            && p.snapshot()
                .timeline
                .displayed_ratio()
                .is_some_and(|r| (r - 0.6).abs() < 0.02)
    })
    .await?;
    click(handle, cx, rate)?;
    until(handle, cx, "speed button", |p| {
        (p.snapshot().playback_rate - 1.5).abs() < 0.01
    })
    .await?;
    move_to(handle, cx, point(px(5.), px(100.)), false)?;
    delay(cx, 140).await;
    let first = capture(handle, cx).await?;
    if matches!(
        first.format,
        wgpu::TextureFormat::Bgra8Unorm
            | wgpu::TextureFormat::Bgra8UnormSrgb
            | wgpu::TextureFormat::Rgba8Unorm
            | wgpu::TextureFormat::Rgba8UnormSrgb
    ) {
        let (button, scale) = handle.update(cx, |p, w, _| {
            (p.layout(w).rate_rect(1.5, None), w.scale_factor())
        })?;
        check_rate_text(&first, button, scale)?;
    }
    if let Some(dir) = std::env::var_os("VESPER_WINDOW_TEST_CAPTURE_DIR").map(PathBuf::from) {
        std::fs::create_dir_all(&dir)?;
        let mut bytes = first.bytes;
        match first.format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                for p in bytes.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
            }
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {}
            f => bail!("unexpected SDR format: {f:?}"),
        }
        image::save_buffer(
            dir.join("controls.png"),
            &bytes,
            first.width,
            first.height,
            image::ColorType::Rgba8,
        )?;
        let reference = handle
            .update(cx, |p, w, _| {
                let snapshot = p.snapshot();
                crate::desktop_overlay_ui::render_desktop_overlay(
                    first.width,
                    first.height,
                    w.scale_factor().into(),
                    &snapshot,
                    None,
                    &p.app.overlay_view_model(&snapshot),
                )
            })?
            .context("missing reference controls")?;
        image::save_buffer(
            dir.join("reference.png"),
            &reference.bytes,
            reference.width,
            reference.height,
            image::ColorType::Rgba8,
        )?;
    }
    let anchor = point(px(120.), px(160.));
    move_to(handle, cx, anchor, false)?;
    input(
        handle,
        cx,
        MouseDownEvent {
            button: MouseButton::Right,
            position: anchor,
            click_count: 1,
            ..Default::default()
        },
    )?;
    input(
        handle,
        cx,
        MouseUpEvent {
            button: MouseButton::Right,
            position: anchor,
            click_count: 1,
            ..Default::default()
        },
    )?;
    until(handle, cx, "context speed menu", |p| p.menu.is_some()).await?;
    let double = handle.update(cx, |p, w, _| center(p.layout(w).rate_rect(2., p.menu)))?;
    delay(cx, 80).await;
    click(handle, cx, double)?;
    until(handle, cx, "context speed selection", |p| {
        p.menu.is_none() && (p.snapshot().playback_rate - 2.).abs() < 0.01
    })
    .await?;
    if let Some(path) = hdr {
        drop_media(handle, cx, &path).await?;
        playing(handle, cx).await?;
        delay(cx, 1800).await;
        let (extended, headroom) = handle.update(cx, |p, w, _| {
            let (_, display) = w.wgpu_output_info().expect("native window surface");
            (p.window_hdr, display.tone_map_headroom().unwrap_or(1.))
        })?;
        let frame = capture(handle, cx).await?;
        // Sample the middle scanline of the video, clear of the toolbar and transport.
        let stage_width = handle.update(cx, |p, w, _| {
            ((p.layout(w).width as f32 / f32::from(w.viewport_size().width)) * frame.width as f32)
                as usize
        })?;
        let first_pixel = (frame.height / 2 * frame.width) as usize;
        let peak = match frame.format {
            wgpu::TextureFormat::Rgba16Float => frame
                .bytes
                .as_chunks::<8>()
                .0
                .iter()
                .skip(first_pixel)
                .take(stage_width)
                .flat_map(|p| {
                    [0, 2, 4].map(|i| half::f16::from_le_bytes([p[i], p[i + 1]]).to_f32())
                })
                .fold(0., f32::max),
            wgpu::TextureFormat::Bgra8Unorm
            | wgpu::TextureFormat::Rgba8Unorm
            | wgpu::TextureFormat::Bgra8UnormSrgb
            | wgpu::TextureFormat::Rgba8UnormSrgb => {
                f32::from(
                    frame
                        .bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .skip(first_pixel)
                        .take(stage_width)
                        .flat_map(|p| p[..3].iter().copied())
                        .max()
                        .unwrap_or_default(),
                ) / 255.
            }
            wgpu::TextureFormat::Rgb10a2Unorm => {
                frame
                    .bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .skip(first_pixel)
                    .take(stage_width)
                    .map(|p| u32::from_le_bytes(*p))
                    .flat_map(|v| [v & 1023, (v >> 10) & 1023, (v >> 20) & 1023])
                    .max()
                    .unwrap_or_default() as f32
                    / 1023.
            }
            fmt => bail!("unexpected drawable format {fmt:?}"),
        };
        tracing::info!(extended, ?frame.format, headroom, peak, "captured native drawable for HDR source");
        if std::env::var_os("VESPER_WINDOW_TEST_REQUIRE_EDR").is_some() {
            ensure!(
                extended && frame.format == wgpu::TextureFormat::Rgba16Float && peak > 1.01,
                "expected visible extended-range samples"
            );
        }
        if std::env::var_os("VESPER_WINDOW_TEST_REQUIRE_SDR").is_some() {
            ensure!(
                !extended
                    && matches!(
                        frame.format,
                        wgpu::TextureFormat::Bgra8Unorm
                            | wgpu::TextureFormat::Rgba8Unorm
                            | wgpu::TextureFormat::Bgra8UnormSrgb
                            | wgpu::TextureFormat::Rgba8UnormSrgb
                    )
                    && peak > 0.0,
                "expected tone-mapped SDR video in the native drawable"
            );
        }
    }
    if let Some(path) = std::env::var_os("VESPER_WINDOW_TEST_ADAPTIVE") {
        drop_media(handle, cx, &PathBuf::from(path).canonicalize()?).await?;
        playing(handle, cx).await?;
        let initial = handle.update(cx, |p, _, _| p.app.video.as_ref().unwrap().surface.size())?;
        until(handle, cx, "changed video dimensions", |p| {
            p.app.video.as_ref().is_some_and(|video| {
                let size = video.status().info.size;
                size != initial && video.surface.size() == size
            })
        })
        .await?;
        let resized = handle.update(cx, |p, _, _| p.app.video.as_ref().unwrap().surface.size())?;
        tracing::info!(
            ?initial,
            ?resized,
            "embedded surface followed the adaptive stream"
        );
    }
    let old = handle.update(cx, |p, _, _| p.app.video.as_ref().unwrap().surface.clone())?;
    drop_media(handle, cx, &hls).await?;
    playing(handle, cx).await?;
    ensure!(old.is_closed(), "replaced video surface stayed alive");
    ensure!(
        !handle.update(cx, |p, _, _| p.window_hdr)?,
        "SDR source retained HDR output"
    );
    press(handle, cx, "q")?;
    until(handle, cx, "drawer opened", |p| p.sidebar_open).await?;
    click_sidebar(
        handle,
        cx,
        ControlAction::SelectSidebarTab(crate::DesktopSidebarTab::Downloads),
    )
    .await?;
    until(handle, cx, "downloads tab", |p| {
        p.app.sidebar_tab == crate::DesktopSidebarTab::Downloads
    })
    .await?;
    click_sidebar(handle, cx, ControlAction::CreateDownloadCurrentSource).await?;
    until(handle, cx, "HLS download", |p| {
        p.app
            .download_controller
            .tasks()
            .iter()
            .any(|t| t.status == DownloadTaskStatus::Completed)
    })
    .await?;
    let id = handle.update(cx, |p, _, _| p.app.download_controller.tasks()[0].task_id)?;
    click_sidebar(handle, cx, ControlAction::DownloadExport(id.get())).await?;
    until(handle, cx, "MP4 export", |p| {
        p.app
            .download_controller
            .exported_path(id)
            .is_some_and(|p| p.is_file())
    })
    .await?;
    let file = handle.update(cx, |p, _, _| {
        p.app
            .download_controller
            .exported_path(id)
            .unwrap()
            .to_owned()
    })?;
    let probe = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=format_name",
            "-of",
            "csv=p=0",
        ])
        .arg(&file)
        .output()?;
    ensure!(
        probe.status.success() && String::from_utf8_lossy(&probe.stdout).contains("mp4"),
        "invalid export"
    );
    click_sidebar(handle, cx, ControlAction::DownloadRemove(id.get())).await?;
    until(handle, cx, "removed download", |p| {
        p.app
            .download_controller
            .tasks()
            .iter()
            .all(|t| t.status == DownloadTaskStatus::Removed)
    })
    .await?;
    click_sidebar(
        handle,
        cx,
        ControlAction::SelectSidebarTab(crate::DesktopSidebarTab::Playlist),
    )
    .await?;
    until(handle, cx, "playlist tab", |p| {
        p.app.sidebar_tab == crate::DesktopSidebarTab::Playlist
    })
    .await?;
    click_sidebar(handle, cx, ControlAction::FocusPlaylistItem(0)).await?;
    until(
        handle,
        cx,
        "saved position offered on return to the queue item",
        |p| p.app.resume_from.is_some(),
    )
    .await?;
    let restart = handle.update(cx, |p, w, _| {
        let layout = p.layout(w);
        point(
            px(layout.width as f32 / 2.),
            px(layout.height as f32 / 2. + 32.),
        )
    })?;
    delay(cx, 100).await;
    click(handle, cx, restart)?;
    playing(handle, cx).await?;
    ensure!(
        handle.update(cx, |p, _, _| p.app.resume_from.is_none()
            && p.snapshot().timeline.position < Duration::from_secs(2))?,
        "start over did not restart the file"
    );
    handle.update(cx, |p, _, _| p.app.seek_to(Duration::from_secs(5)))??;
    until(handle, cx, "position before closing", |p| {
        p.snapshot().timeline.position >= Duration::from_secs(5)
    })
    .await?;
    ensure!(
        handle.update(cx, |p, _, _| p.app.active_playlist_index == 0
            && p.app.playlist_entries.len() >= 2)?,
        "playlist lost its sources"
    );
    let surface = handle.update(cx, |p, _, _| p.app.video.as_ref().unwrap().surface.clone())?;
    let history = handle.update(cx, |p, _, _| p.app.resume_store.0.clone())?;
    let second = cx.update(|cx| open(None, crate::resume::ResumeStore(history), cx))??;
    handle.update(cx, |_, w, _| w.remove_window())?;
    until(second, cx, "closed first window", |_| surface.is_closed()).await?;
    drop_media(second, cx, &media).await?;
    until(second, cx, "resume after closing window", |p| {
        p.app.resume_from.is_some()
    })
    .await?;
    let expected = second.update(cx, |p, _, _| p.app.resume_from.unwrap())?;
    press(second, cx, "space")?;
    playing(second, cx).await?;
    until(second, cx, "restored media clock", |p| {
        p.snapshot().timeline.position.abs_diff(expected) < Duration::from_secs(1)
    })
    .await?;
    if let Ok(url) = std::env::var("VESPER_WINDOW_TEST_URL") {
        second.update(cx, |p, _, cx| {
            p.paste_url(Some(ClipboardItem::new_string(url.clone())), cx)
        })?;
        ensure!(
            second.update(cx, |p, _, _| p.app.source.as_deref() == Some(&url))?,
            "pasted URL missing from queue"
        );
        playing(second, cx).await?;
    }
    exercise_queue(second, cx, &media, hls.parent().context("test directory")?).await?;
    second.update(cx, |p, _, _| p.app.seek_to(Duration::from_secs(3)))??;
    until(second, cx, "position for Continue watching", |p| {
        p.snapshot().timeline.position >= Duration::from_secs(3)
    })
    .await?;
    press(second, cx, "s")?;
    let history = second.update(cx, |p, _, _| p.app.resume_store.0.clone())?;
    let third = cx.update(|cx| open(None, crate::resume::ResumeStore(history), cx))??;
    second.update(cx, |_, w, _| w.remove_window())?;
    let continue_button = third.update(cx, |p, w, _| {
        ensure!(
            p.app
                .latest_bookmark
                .as_ref()
                .and_then(|f| f.file_name())
                .is_some_and(|n| n == "02.mp4"),
            "wrong Continue watching item"
        );
        let size = w.viewport_size();
        Ok::<_, anyhow::Error>(point(
            px(f32::from(size.width) / 2.),
            px(f32::from(size.height) / 2. + 170.),
        ))
    })??;
    delay(cx, 150).await;
    click(third, cx, continue_button)?;
    until(third, cx, "one-click Continue watching", |p| {
        p.app.current_source_label() == "02.mp4"
            && p.snapshot().state == PresentationState::Playing
            && p.snapshot().timeline.position >= Duration::from_secs(3)
    })
    .await?;
    press(third, cx, "escape")?;
    ensure!(
        cx.update(|app| app.windows().is_empty())?,
        "Escape did not close the last window"
    );
    tracing::info!("windowed playback, source replacement, download, export and reopen passed");
    Ok(())
}

async fn exercise_queue(
    handle: WindowHandle<Player>,
    cx: &mut AsyncApp,
    media: &Path,
    dir: &Path,
) -> Result<()> {
    let first = dir.join("01.mp4");
    let second = dir.join("02.mp4");
    let third = dir.join("03.mp4");
    let fourth = dir.join("04.mp4");
    std::fs::copy(media, &first)?;
    std::fs::copy(media, &second)?;
    std::fs::copy(media, &third)?;
    std::fs::copy(media, &fourth)?;
    drop_paths(
        handle,
        cx,
        &[first.clone(), second.clone(), third.clone()],
        point(px(120.), px(120.)),
    )
    .await?;
    until(handle, cx, "first dropped episode playing", |p| {
        p.app.current_source_label() == "01.mp4" && p.snapshot().state == PresentationState::Playing
    })
    .await?;
    press(handle, cx, "q")?;
    let (generation, queue_x) = handle.update(cx, |p, w, _| {
        let files = &p.app.playlist_entries[p.app.active_playlist_index..];
        ensure!(
            files
                .iter()
                .map(|e| e.label.as_str())
                .eq(["01.mp4", "02.mp4", "03.mp4"]),
            "unexpected multi-file drop order: {files:?}"
        );
        Ok::<_, anyhow::Error>((p.app.launch.generation(), p.layout(w).width as f32 - 120.))
    })??;
    drop_paths(handle, cx, &[fourth], point(px(queue_x), px(280.))).await?;
    handle.update(cx, |p, _, _| {
        ensure!(
            p.app.launch.generation() == generation
                && p.app.playlist_entries.last().unwrap().label == "04.mp4",
            "append interrupted playback"
        );
        Ok::<_, anyhow::Error>(())
    })??;
    press(handle, cx, "q")?;
    ensure!(
        handle.update(cx, |p, w, _| !p.sidebar_open
            && p.layout(w).width
                == f32::from(w.viewport_size().width).round() as u32)?,
        "collapsed queue did not return its width"
    );
    press(handle, cx, "down")?;
    press(handle, cx, "m")?;
    ensure!(
        handle.update(cx, |p, _, _| p.app.volume == 95 && p.app.muted)?,
        "volume or mute shortcut"
    );
    let audio_button = handle.update(cx, |p, w, _| center(p.layout(w).tracks_button_rect))?;
    move_to(handle, cx, audio_button, false)?;
    delay(cx, 80).await;
    click(handle, cx, audio_button)?;
    until(handle, cx, "audio and subtitle menu", |p| p.audio_menu).await?;
    press(handle, cx, "escape")?;
    press(handle, cx, "s")?;
    delay(cx, 300).await;
    ensure!(
        handle.update(cx, |p, _, _| p.app.launch.generation() == generation
            && p.snapshot().state == PresentationState::Ready)?,
        "stop advanced the queue"
    );
    press(handle, cx, "space")?;
    playing(handle, cx).await?;
    press(handle, cx, "end")?;
    until(
        handle,
        cx,
        "seeking to the end stays on the current episode",
        |p| {
            p.app.launch.generation() == generation
                && p.snapshot().state == PresentationState::Finished
        },
    )
    .await?;
    press(handle, cx, "space")?;
    playing(handle, cx).await?;
    handle.update(cx, |p, _, _| {
        let duration = p.snapshot().timeline.duration.context("missing duration")?;
        p.app
            .seek_to(duration.saturating_sub(Duration::from_millis(750)))
    })??;
    until(handle, cx, "natural end advances once", |p| {
        p.app.current_source_label() == "02.mp4" && p.snapshot().state == PresentationState::Playing
    })
    .await?;
    let finished_file = first.canonicalize()?;
    ensure!(
        handle.update(cx, |p, _, _| p.app.launch.generation() == generation + 1
            && p.app.resume_store.position(&finished_file).is_none()
            && p.app.muted)?,
        "completed item or session audio settings"
    );
    tracing::info!("batch open, append, sidebar, volume, stop and natural queue advance passed");
    Ok(())
}

pub(crate) fn run() -> Result<()> {
    let source = PathBuf::from(
        std::env::var("VESPER_WINDOW_TEST_MEDIA")
            .context("set VESPER_WINDOW_TEST_MEDIA to a seekable video")?,
    )
    .canonicalize()?;
    let dir = tempfile::tempdir()?;
    let hls = dir.path().join("test.m3u8");
    let history = crate::resume::ResumeStore(Some(dir.path().join("history")));
    ensure!(
        std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&source)
            .args([
                "-t",
                "6",
                "-map",
                "0:v:0",
                "-map",
                "0:a?",
                "-c",
                "copy",
                "-f",
                "hls",
                "-hls_list_size",
                "0"
            ])
            .arg(&hls)
            .status()?
            .success(),
        "generate HLS test fixture"
    );
    let hdr = std::env::var_os("VESPER_WINDOW_TEST_HDR")
        .map(PathBuf::from)
        .map(|p| p.canonicalize())
        .transpose()?;
    let result = Rc::new(RefCell::new(None));
    let slot = result.clone();
    Application::new()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| match open(None, history, cx) {
            Ok(handle) => cx
                .spawn(async move |cx| {
                    let finished = exercise(handle, cx, source, hls, hdr).await;
                    if finished.is_err() {
                        let _ = cx.update(|cx| cx.quit());
                    }
                    *slot.borrow_mut() = Some(finished);
                })
                .detach(),
            Err(e) => {
                *slot.borrow_mut() = Some(Err(e));
                cx.quit();
            }
        });
    result.take().context("windowed check exited early")?
}
