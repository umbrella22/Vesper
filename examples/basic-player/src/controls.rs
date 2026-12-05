//! WGPUI elements for the Vesper Screening Room floating cinema HUD.
use std::time::{Duration, Instant};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

use player_render_wgpu::{
    PLAYBACK_RATES, PlaybackControl, PlaybackLayoutMetrics, PlaybackRect, PlaybackUiAction,
    PlaybackUiLayout,
};
use player_runtime::PresentationState;
use wgpui::{prelude::*, *};

use crate::{
    desktop_symbols::{self, DesktopSymbol},
    desktop_ui::{ControlAction, format_duration, is_scrubbable_timeline},
    gpui_window::Player,
    theme,
};

const HIDE_DELAY: Duration = Duration::from_secs(3);
const FADE: Duration = Duration::from_millis(200);

pub struct Visibility {
    input: Instant,
    start: Instant,
    from: f32,
    target: f32,
}

impl Visibility {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            input: now,
            start: now,
            from: 1.,
            target: 1.,
        }
    }

    fn value(&self, now: Instant) -> f32 {
        let step = now.saturating_duration_since(self.start).as_secs_f32() / FADE.as_secs_f32();
        self.from + (self.target - self.from).clamp(-step, step)
    }

    pub fn show(&mut self) -> bool {
        self.input = Instant::now();
        if self.target == 1. {
            return false;
        }
        self.from = self.value(self.input);
        self.start = self.input;
        self.target = 1.;
        true
    }

    pub fn leave(&mut self) {
        self.input = Instant::now() - HIDE_DELAY;
    }

    pub fn hide_due(&self) -> bool {
        self.target == 1. && self.input.elapsed() >= HIDE_DELAY
    }

    fn opacity(&mut self, pinned: bool, window: &mut Window) -> f32 {
        if pinned {
            self.show();
        } else if self.hide_due() {
            self.start = self.input + HIDE_DELAY;
            self.from = 1.;
            self.target = 0.;
        }
        let value = self.value(Instant::now());
        if value != self.target {
            window.request_animation_frame();
        }
        value
    }
}

pub struct Layout {
    pub transport: PlaybackUiLayout,
    pub video_width: f32,
    pub video_height: f32,
    pub width: u32,
    pub height: u32,
    pub mute_button_rect: PlaybackRect,
    pub volume_track_rect: PlaybackRect,
    pub speed_button_rect: PlaybackRect,
    pub tracks_button_rect: PlaybackRect,
    pub fullscreen_button_rect: PlaybackRect,
    pub show_volume: bool,
    pub show_extra_transport: bool,
}

impl Layout {
    pub fn new(window: &Window, aspect: f32, _sidebar_open: bool) -> Self {
        let view = window.viewport_size();
        let (w, h) = (f32::from(view.width), f32::from(view.height));
        let width = (w.round() as u32).max(1);
        let height = (h.round() as u32).max(1);
        let safe_aspect = if aspect.is_finite() && aspect > 0.01 {
            aspect
        } else {
            16. / 9.
        };
        let video_width = (width as f32).min(h * safe_aspect);
        Self::from_dimensions(width, height, video_width, video_width / safe_aspect)
    }

    pub fn from_dimensions(width: u32, height: u32, video_width: f32, video_height: f32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let metrics =
            PlaybackLayoutMetrics::for_surface(width, height).unwrap_or(PlaybackLayoutMetrics {
                bar_height: 86,
                padding: 16,
                gap: 8,
                icon_size: 42,
                rate_width: 48,
                progress_height: 4,
                progress_hit_slop_top: 10,
                progress_hit_slop_bottom: 10,
                time_label_height: 14,
            });
        let bar_width = width
            .saturating_sub(48)
            .clamp(340, 820)
            .min(width.saturating_sub(24).max(1));
        let bar_height = 86;
        let bar_rect = PlaybackRect {
            x: width.saturating_sub(bar_width) / 2,
            y: height.saturating_sub(bar_height).saturating_sub(20),
            width: bar_width,
            height: bar_height,
        };
        let progress_rect = PlaybackRect {
            x: bar_rect.x.saturating_add(18),
            y: bar_rect.y.saturating_add(15),
            width: bar_rect.width.saturating_sub(36).max(1),
            height: 4,
        };
        let progress_hit_rect = PlaybackRect {
            x: progress_rect.x,
            y: progress_rect.y.saturating_sub(10),
            width: progress_rect.width,
            height: 24,
        };

        let row_center_y = bar_rect.y.saturating_add(55);
        let center_x = bar_rect.x.saturating_add(bar_rect.width / 2);
        let primary_size = 42;
        let secondary_size = 34;
        let utility_size = 30;
        let show_extra_transport = bar_width >= 600;
        let show_volume = bar_width >= 520;

        let play_rect = PlaybackRect {
            x: center_x.saturating_sub(primary_size / 2),
            y: row_center_y.saturating_sub(primary_size / 2),
            width: primary_size,
            height: primary_size,
        };
        let back_rect = PlaybackRect {
            x: play_rect.x.saturating_sub(10 + secondary_size),
            y: row_center_y.saturating_sub(secondary_size / 2),
            width: secondary_size,
            height: secondary_size,
        };
        let forward_rect = PlaybackRect {
            x: play_rect.x.saturating_add(primary_size + 10),
            y: row_center_y.saturating_sub(secondary_size / 2),
            width: secondary_size,
            height: secondary_size,
        };
        let start_rect = PlaybackRect {
            x: back_rect.x.saturating_sub(6 + utility_size),
            y: row_center_y.saturating_sub(utility_size / 2),
            width: utility_size,
            height: utility_size,
        };
        let end_rect = PlaybackRect {
            x: forward_rect.x.saturating_add(secondary_size + 6),
            y: row_center_y.saturating_sub(utility_size / 2),
            width: utility_size,
            height: utility_size,
        };
        let stop_rect = PlaybackRect {
            x: end_rect.x.saturating_add(utility_size + 4),
            y: row_center_y.saturating_sub(utility_size / 2),
            width: utility_size,
            height: utility_size,
        };

        let mut controls = vec![
            PlaybackControl {
                rect: start_rect,
                action: PlaybackUiAction::SeekStart,
            },
            PlaybackControl {
                rect: back_rect,
                action: PlaybackUiAction::SeekBack,
            },
            PlaybackControl {
                rect: play_rect,
                action: PlaybackUiAction::TogglePause,
            },
            PlaybackControl {
                rect: forward_rect,
                action: PlaybackUiAction::SeekForward,
            },
            PlaybackControl {
                rect: end_rect,
                action: PlaybackUiAction::SeekEnd,
            },
            PlaybackControl {
                rect: stop_rect,
                action: PlaybackUiAction::Stop,
            },
        ];

        // Keep rate button entries aligned in the layout so context menus and
        // pointer hit helpers continue resolving each playback rate cleanly.
        let right_edge = bar_rect.x.saturating_add(bar_rect.width).saturating_sub(14);
        let fullscreen_button_rect = PlaybackRect {
            x: right_edge.saturating_sub(34),
            y: row_center_y.saturating_sub(17),
            width: 34,
            height: 34,
        };
        let tracks_button_rect = PlaybackRect {
            x: fullscreen_button_rect.x.saturating_sub(4 + 34),
            y: row_center_y.saturating_sub(17),
            width: 34,
            height: 34,
        };
        let speed_button_rect = PlaybackRect {
            x: tracks_button_rect.x.saturating_sub(6 + 46),
            y: row_center_y.saturating_sub(15),
            width: 46,
            height: 30,
        };
        let volume_track_rect = PlaybackRect {
            x: speed_button_rect.x.saturating_sub(10 + 58),
            y: row_center_y.saturating_sub(12),
            width: 58,
            height: 24,
        };
        let mute_button_rect = PlaybackRect {
            x: volume_track_rect.x.saturating_sub(4 + 30),
            y: row_center_y.saturating_sub(15),
            width: 30,
            height: 30,
        };

        let rate_item_w = 46_u32;
        let rate_gap = 4_u32;
        let total_rates_w = PLAYBACK_RATES.len() as u32 * rate_item_w
            + (PLAYBACK_RATES.len().saturating_sub(1) as u32) * rate_gap;
        let mut rate_x = speed_button_rect
            .x
            .saturating_add(speed_button_rect.width)
            .saturating_sub(total_rates_w);
        for &(rate, _) in PLAYBACK_RATES {
            controls.push(PlaybackControl {
                rect: PlaybackRect {
                    x: rate_x,
                    y: speed_button_rect.y.saturating_sub(42),
                    width: rate_item_w,
                    height: 28,
                },
                action: PlaybackUiAction::SetRate(rate),
            });
            rate_x = rate_x.saturating_add(rate_item_w + rate_gap);
        }

        Self {
            transport: PlaybackUiLayout::from_parts(
                metrics,
                bar_rect,
                progress_rect,
                progress_hit_rect,
                controls,
            ),
            video_width,
            video_height,
            width,
            height,
            mute_button_rect,
            volume_track_rect,
            speed_button_rect,
            tracks_button_rect,
            fullscreen_button_rect,
            show_volume,
            show_extra_transport,
        }
    }

    pub fn seek_ratio(&self, x: Pixels) -> f64 {
        let track = self.transport.progress_rect;
        ((f64::from(f32::from(x)) - f64::from(track.x)) / f64::from(track.width.max(1)))
            .clamp(0., 1.)
    }

    pub fn volume_percent(&self, x: Pixels) -> u8 {
        let track = self.volume_track_rect;
        let ratio = ((f64::from(f32::from(x)) - f64::from(track.x))
            / f64::from(track.width.max(1)))
        .clamp(0., 1.);
        (ratio * 100.0).round() as u8
    }

    pub fn button(&self, action: PlaybackUiAction) -> PlaybackRect {
        self.transport
            .controls
            .iter()
            .find(|c| c.action == action)
            .map(|c| c.rect)
            .unwrap_or(PlaybackRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            })
    }

    // The context menu reuses the horizontal speed strip, translated to the pointer.
    fn menu_bounds(&self, anchor: Point<Pixels>) -> PlaybackRect {
        let first = self.button(PlaybackUiAction::SetRate(PLAYBACK_RATES[0].0));
        let last = self.button(PlaybackUiAction::SetRate(
            PLAYBACK_RATES.last().map(|r| r.0).unwrap_or(3.0),
        ));
        let width = last.x.saturating_add(last.width).saturating_sub(first.x) + 12;
        let height = first.height + 12;
        PlaybackRect {
            x: (f32::from(anchor.x).max(0.) as u32).min(self.width.saturating_sub(width)),
            y: (f32::from(anchor.y).max(0.) as u32).min(self.height.saturating_sub(height)),
            width,
            height,
        }
    }

    pub fn rate_rect(&self, rate: f32, menu: Option<Point<Pixels>>) -> PlaybackRect {
        let mut rect = self.button(PlaybackUiAction::SetRate(rate));
        if let Some(anchor) = menu {
            let menu = self.menu_bounds(anchor);
            let first = self.button(PlaybackUiAction::SetRate(PLAYBACK_RATES[0].0));
            rect.x = menu.x + 6 + rect.x.saturating_sub(first.x);
            rect.y = menu.y + 6;
        }
        rect
    }
}

/// Cache the original tinted masks at the window's raster density.
#[derive(Default)]
pub struct Icons {
    density: u32,
    variants: RefCell<HashMap<(DesktopSymbol, u32, u32), Arc<RenderImage>>>,
}

impl Icons {
    pub fn set_scale(&mut self, scale: f32) {
        self.density = scale.ceil().clamp(1., 2.) as u32;
    }

    pub(super) fn symbol(
        &self,
        symbol: DesktopSymbol,
        extent: u32,
        color: u32,
    ) -> impl IntoElement {
        let side = extent * self.density.max(1);
        let image = self
            .variants
            .borrow_mut()
            .entry((symbol, side, color))
            .or_insert_with(|| {
                let pixels = rasterize_icon(symbol, side, color);
                Arc::new(RenderImage::new([image::Frame::new(pixels)]))
            })
            .clone();
        img(image)
            .w(px(extent as f32))
            .h(px(extent as f32))
            .flex_none()
    }

    fn transport(
        &self,
        action: PlaybackUiAction,
        playing: bool,
        hovered: bool,
    ) -> impl IntoElement {
        let (symbol, extent, color) = match action {
            PlaybackUiAction::TogglePause if playing => {
                (DesktopSymbol::Pause, 20, theme::AMBER_INK)
            }
            PlaybackUiAction::TogglePause => (DesktopSymbol::Play, 20, theme::AMBER_INK),
            PlaybackUiAction::SeekStart => (
                DesktopSymbol::SeekStart,
                16,
                if hovered {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                },
            ),
            PlaybackUiAction::SeekBack => (
                DesktopSymbol::SeekBack,
                18,
                if hovered {
                    theme::TEXT_PRIMARY
                } else {
                    0xd4d2c9
                },
            ),
            PlaybackUiAction::SeekForward => (
                DesktopSymbol::SeekForward,
                18,
                if hovered {
                    theme::TEXT_PRIMARY
                } else {
                    0xd4d2c9
                },
            ),
            PlaybackUiAction::SeekEnd => (
                DesktopSymbol::SeekEnd,
                16,
                if hovered {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                },
            ),
            PlaybackUiAction::Stop => (
                DesktopSymbol::Stop,
                14,
                if hovered {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                },
            ),
            _ => (DesktopSymbol::Play, 18, theme::TEXT_PRIMARY),
        };
        self.symbol(symbol, extent, color)
    }
}

fn rasterize_icon(symbol: DesktopSymbol, side: u32, color: u32) -> image::RgbaImage {
    let mut pixels = image::RgbaImage::new(side, side);
    desktop_symbols::draw_symbol(
        pixels.as_mut(),
        side,
        side,
        PlaybackRect {
            x: 0,
            y: 0,
            width: side,
            height: side,
        },
        symbol,
        [255; 4],
    );
    let [_, red, green, blue] = color.to_be_bytes();
    for pixel in pixels.pixels_mut() {
        // The original painter blends white into black RGB and sets touched pixels opaque.
        // Its red channel therefore contains the antialiased coverage.
        *pixel = image::Rgba([red, green, blue, pixel[0]]);
    }
    pixels
}

fn at(rect: PlaybackRect) -> Div {
    div()
        .absolute()
        .left(px(rect.x as f32))
        .top(px(rect.y as f32))
        .w(px(rect.width as f32))
        .h(px(rect.height as f32))
}

fn format_rate(rate: f32) -> String {
    if (rate - rate.round()).abs() < 0.01 {
        format!("{:.0}×", rate.round())
    } else {
        format!("{rate:.1}×")
    }
}

pub fn transport(
    player: &mut Player,
    layout: &Layout,
    window: &mut Window,
    cx: &mut Context<Player>,
) -> Div {
    if player.app.video.is_none()
        && player.app.runtime.is_none()
        && player.app.launch_status.is_none()
    {
        return div();
    }

    let snap = player.snapshot();
    let time = &snap.timeline;
    let scrubbable = player.app.runtime.is_some() && is_scrubbable_timeline(&snap);
    let pinned = player.menu.is_some()
        || player.speed_menu
        || player.audio_menu
        || player.shortcuts_open
        || player.sidebar_open
        || player.app.resume_from.is_some()
        || player.drag.is_some()
        || player.volume_drag
        || player.app.host_message.is_some()
        || snap.state != PresentationState::Playing;
    let opacity = player.visibility.opacity(pinned, window);
    let layer = div().absolute().inset_0();
    if opacity <= 0. {
        return layer;
    }

    let bar = layout.transport.bar_rect;
    let track = layout.transport.progress_rect;
    let pointer = window.mouse_position();
    let pointer_x = f32::from(pointer.x).max(0.) as u32;
    let pointer_y = f32::from(pointer.y).max(0.) as u32;
    let track_hovered = scrubbable
        && layout
            .transport
            .progress_hit_rect
            .contains(pointer_x, pointer_y);
    let active_scrub = player.drag.is_some() || track_hovered;

    let mut layer = layer
        .opacity(opacity)
        // Top and bottom cinema gradient scrims so floating controls stay legible on bright scenes.
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(92.))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0x090a09cc), 0.),
                    linear_color_stop(rgba(0x090a0900), 1.),
                )),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(164.))
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(rgba(0x090a09dc), 0.),
                    linear_color_stop(rgba(0x090a0900), 1.),
                )),
        )
        .child(crate::sidebar::stage_toolbar(player, layout, &snap, cx))
        // Floating transport capsule
        .child(
            at(bar)
                .id("transport-capsule")
                .rounded(px(16.))
                .border_1()
                .border_color(rgba(theme::BORDER_HUD))
                .bg(rgba(theme::SURFACE_HUD))
                .shadow(theme::hud_shadows())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                ),
        );

    // Scrubber track
    let visual_track_h = if active_scrub { 5 } else { 3 };
    let visual_track_y = track.y + (track.height.saturating_sub(visual_track_h)) / 2;
    let visual_track = PlaybackRect {
        y: visual_track_y,
        height: visual_track_h,
        ..track
    };
    layer = layer.child(
        at(visual_track)
            .rounded(px(visual_track_h as f32 / 2.))
            .bg(rgba(0xf2eee624)),
    );

    if let Some(ratio) = player.drag.or_else(|| time.displayed_ratio()) {
        let clamped = ratio.clamp(0., 1.);
        let played = (f64::from(track.width) * clamped).round() as u32;
        let knob_size = if active_scrub { 12 } else { 9 };
        let knob_half = knob_size / 2;
        let center_x = track.x.saturating_add(
            played
                .max(knob_half)
                .min(track.width.saturating_sub(knob_half)),
        );
        let center_y = track.y + track.height / 2;
        layer = layer
            .child(
                at(PlaybackRect {
                    width: played,
                    ..visual_track
                })
                .rounded(px(visual_track_h as f32 / 2.))
                .bg(rgb(theme::AMBER)),
            )
            .child(
                at(PlaybackRect {
                    x: center_x.saturating_sub(knob_half),
                    y: center_y.saturating_sub(knob_half),
                    width: knob_size,
                    height: knob_size,
                })
                .rounded_full()
                .border_2()
                .border_color(rgb(0x181917))
                .bg(rgb(theme::AMBER_KNOB)),
            );
    }

    // Hover / drag timecode preview tooltip above scrubber
    if let Some(preview_ratio) = player.drag.or(player.hover_ratio)
        && scrubbable
        && let Some(preview_pos) = time.position_for_ratio(preview_ratio)
    {
        let label_text = format_duration(preview_pos);
        let tip_w = 52_u32;
        let tip_h = 22_u32;
        let raw_x = track.x as f64 + preview_ratio.clamp(0., 1.) * f64::from(track.width);
        let tip_x = (raw_x.round() as u32).saturating_sub(tip_w / 2).clamp(
            track.x,
            track.x.saturating_add(track.width).saturating_sub(tip_w),
        );
        let tip_y = bar.y.saturating_sub(tip_h + 6);
        layer = layer.child(
            at(PlaybackRect {
                x: tip_x,
                y: tip_y,
                width: tip_w,
                height: tip_h,
            })
            .rounded(px(6.))
            .border_1()
            .border_color(rgba(theme::BORDER_STRONG))
            .bg(rgb(theme::SURFACE_TOOLTIP))
            .shadow(theme::popover_shadows())
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .font_features(theme::TABULAR_DIGITS.clone())
            .text_color(rgb(theme::TEXT_PRIMARY))
            .child(label_text),
        );
    }

    // Scrubber hit area
    layer = layer.child(
        at(layout.transport.progress_hit_rect)
            .id("timeline")
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e, window, cx| {
                    this.begin_seek(e, window, cx);
                    cx.stop_propagation();
                }),
            ),
    );

    // Left zone: Tabular timecodes
    let position = player
        .drag
        .and_then(|r| time.position_for_ratio(r))
        .unwrap_or(time.position);
    let end = time
        .duration
        .map(format_duration)
        .unwrap_or_else(|| "--:--".into());
    let time_box = PlaybackRect {
        x: bar.x.saturating_add(16),
        y: bar.y.saturating_add(44),
        width: 140,
        height: 22,
    };
    layer = layer.child(
        at(time_box)
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.))
            .line_height(px(16.))
            .font_features(theme::TABULAR_DIGITS.clone())
            .whitespace_nowrap()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .child(format_duration(position)),
            )
            .child(div().text_color(rgb(theme::TEXT_MUTED)).child("/"))
            .child(div().text_color(rgb(theme::TEXT_SECONDARY)).child(end)),
    );

    // Center zone: Transport controls
    let playing = snap.state == PresentationState::Playing;
    for (i, control) in layout.transport.controls.iter().enumerate() {
        let action = control.action;
        if matches!(action, PlaybackUiAction::SetRate(_)) {
            continue;
        }
        if !layout.show_extra_transport
            && matches!(
                action,
                PlaybackUiAction::SeekStart | PlaybackUiAction::SeekEnd | PlaybackUiAction::Stop
            )
        {
            continue;
        }
        let rect = control.rect;
        let hovered = rect.contains(pointer_x, pointer_y);
        let is_primary = action == PlaybackUiAction::TogglePause;
        let mut button = at(rect)
            .id(("transport-button", i))
            .flex()
            .justify_center()
            .items_center()
            .rounded_full()
            .cursor_pointer()
            .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.action(ControlAction::from_playback_action(action), cx)
            }));
        if is_primary {
            button = button
                .bg(rgb(if hovered {
                    theme::AMBER_HOVER
                } else {
                    theme::AMBER
                }))
                .shadow(theme::popover_shadows());
        } else if hovered {
            button = button.bg(rgb(theme::SURFACE_HOVER));
        }
        button = button.child(player.icons.transport(action, playing, hovered));
        layer = layer.child(button);
    }

    // Right zone: Volume + Speed Pill + Tracks + Fullscreen
    if layout.show_volume {
        let mute_hovered = layout.mute_button_rect.contains(pointer_x, pointer_y);
        let vol_symbol = if player.app.muted || player.app.volume == 0 {
            DesktopSymbol::VolumeMuted
        } else if player.app.volume < 50 {
            DesktopSymbol::VolumeLow
        } else {
            DesktopSymbol::VolumeHigh
        };
        layer = layer.child(
            at(layout.mute_button_rect)
                .id("mute-button")
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(mute_hovered, |b| b.bg(rgb(theme::SURFACE_HOVER)))
                .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx)))
                .child(player.icons.symbol(
                    vol_symbol,
                    16,
                    if player.app.muted {
                        theme::AMBER
                    } else if mute_hovered {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    },
                )),
        );

        let vol_rect = layout.volume_track_rect;
        let vol_hovered = vol_rect.contains(pointer_x, pointer_y) || player.volume_drag;
        let vol_ratio = if player.app.muted {
            0.0
        } else {
            f32::from(player.app.volume.min(100)) / 100.0
        };
        let fill_w = (vol_rect.width as f32 * vol_ratio).round();
        let thumb_size = if vol_hovered { 10. } else { 8. };
        let thumb_x = (fill_w - thumb_size / 2.).clamp(0., vol_rect.width as f32 - thumb_size);
        layer = layer.child(
            at(vol_rect)
                .id("volume-slider")
                .cursor_pointer()
                .flex()
                .items_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseDownEvent, window, cx| {
                        this.volume_drag = true;
                        let pct = this.layout(window).volume_percent(e.position.x);
                        this.set_volume_exact(pct, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(3.))
                        .rounded_full()
                        .bg(rgba(0xf2eee624))
                        .child(div().h_full().w(px(fill_w)).rounded_full().bg(rgb(
                            if player.app.muted {
                                theme::TEXT_MUTED
                            } else {
                                theme::TEXT_PRIMARY
                            },
                        )))
                        .child(
                            div()
                                .absolute()
                                .left(px(thumb_x))
                                .top(px((3. - thumb_size) / 2.))
                                .w(px(thumb_size))
                                .h(px(thumb_size))
                                .rounded_full()
                                .bg(rgb(theme::TEXT_PRIMARY)),
                        ),
                ),
        );
    }

    // Speed pill button (opens speed popover)
    let speed_rect = layout.speed_button_rect;
    let speed_hovered = speed_rect.contains(pointer_x, pointer_y);
    let custom_rate = (snap.playback_rate - 1.0).abs() >= 0.05;
    layer = layer.child(
        at(speed_rect)
            .id("speed-pill")
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .border_1()
            .border_color(if player.speed_menu || custom_rate {
                theme::tint(theme::AMBER, 90)
            } else if speed_hovered {
                rgba(theme::BORDER_HUD)
            } else {
                rgba(0x00000000)
            })
            .bg(if player.speed_menu || custom_rate {
                theme::tint(theme::AMBER, 28)
            } else if speed_hovered {
                rgb(theme::SURFACE_HOVER)
            } else {
                rgba(0xf2eee60a)
            })
            .text_size(px(12.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .font_features(theme::TABULAR_DIGITS.clone())
            .text_color(rgb(if player.speed_menu || custom_rate {
                theme::AMBER
            } else {
                theme::TEXT_PRIMARY
            }))
            .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = None;
                this.audio_menu = false;
                this.shortcuts_open = false;
                this.speed_menu = !this.speed_menu;
                this.visibility.show();
                cx.notify();
            }))
            .child(format_rate(snap.playback_rate)),
    );

    // Tracks (Audio & Subtitles) button
    let tracks_rect = layout.tracks_button_rect;
    let tracks_hovered = tracks_rect.contains(pointer_x, pointer_y);
    layer = layer.child(
        at(tracks_rect)
            .id("audio-options")
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(player.audio_menu, |b| {
                b.bg(theme::tint(theme::AMBER, 28))
                    .border_1()
                    .border_color(theme::tint(theme::AMBER, 90))
            })
            .when(!player.audio_menu && tracks_hovered, |b| {
                b.bg(rgb(theme::SURFACE_HOVER))
            })
            .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = None;
                this.speed_menu = false;
                this.shortcuts_open = false;
                this.audio_menu = !this.audio_menu;
                this.visibility.show();
                cx.notify();
            }))
            .child(player.icons.symbol(
                DesktopSymbol::Subtitles,
                17,
                if player.audio_menu {
                    theme::AMBER
                } else if tracks_hovered {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                },
            )),
    );

    // Fullscreen button
    let fs_rect = layout.fullscreen_button_rect;
    let fs_hovered = fs_rect.contains(pointer_x, pointer_y);
    let is_fs = window.is_fullscreen();
    layer = layer.child(
        at(fs_rect)
            .id("fullscreen-toggle")
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(fs_hovered, |b| b.bg(rgb(theme::SURFACE_HOVER)))
            .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(|_, _, window, _| window.toggle_fullscreen()))
            .child(player.icons.symbol(
                if is_fs {
                    DesktopSymbol::ExitFullscreen
                } else {
                    DesktopSymbol::Fullscreen
                },
                16,
                if fs_hovered {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                },
            )),
    );

    // Right-click context speed menu
    if let Some(anchor) = player.menu {
        let menu_box = layout.menu_bounds(anchor);
        layer = layer.child(
            at(menu_box)
                .id("speed-menu")
                .rounded(px(10.))
                .border_1()
                .border_color(rgba(theme::BORDER_HUD))
                .bg(rgba(theme::SURFACE_POPOVER))
                .shadow(theme::popover_shadows())
                .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if e.button == MouseButton::Left {
                        this.menu = None;
                        cx.notify();
                    }
                })),
        );
        for (i, &(rate, _)) in PLAYBACK_RATES.iter().enumerate() {
            let rect = layout.rate_rect(rate, Some(anchor));
            let hovered = rect.contains(pointer_x, pointer_y);
            let active = (rate - snap.playback_rate).abs() < 0.05;
            layer = layer.child(
                at(rect)
                    .id(("context-rate", i))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if active {
                        rgb(theme::AMBER)
                    } else if hovered {
                        rgb(theme::SURFACE_HOVER)
                    } else {
                        rgba(0xf2eee60a)
                    })
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_features(theme::TABULAR_DIGITS.clone())
                    .text_color(rgb(if active {
                        theme::AMBER_INK
                    } else {
                        theme::TEXT_PRIMARY
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.action(ControlAction::SetRate(rate), cx);
                    }))
                    .child(format_rate(rate)),
            );
        }
    }

    layer
}

#[cfg(test)]
mod tests {
    use super::{
        DesktopSymbol, Layout, PlaybackRect, PlaybackUiAction, desktop_symbols, rasterize_icon,
    };

    #[test]
    fn gpui_icons_preserve_the_original_antialiased_edges() {
        let icon = rasterize_icon(DesktopSymbol::Play, 28, 0xf4f6f8);
        let mut reference = image::RgbaImage::new(28, 28);
        desktop_symbols::draw_symbol(
            reference.as_mut(),
            28,
            28,
            PlaybackRect {
                x: 0,
                y: 0,
                width: 28,
                height: 28,
            },
            DesktopSymbol::Play,
            [244, 246, 248, 255],
        );
        assert!(icon.pixels().any(|p| p[3] > 0 && p[3] < 255));
        for (actual, expected) in icon.pixels().zip(reference.pixels()) {
            for channel in 0..3 {
                let over_black =
                    (f32::from(actual[channel]) * f32::from(actual[3]) / 255.0).round() as u8;
                assert!(over_black.abs_diff(expected[channel]) <= 1);
            }
        }
    }

    #[test]
    fn new_screening_room_symbols_rasterize_smoothly() {
        for symbol in [
            DesktopSymbol::VesperMark,
            DesktopSymbol::VolumeHigh,
            DesktopSymbol::VolumeMuted,
            DesktopSymbol::Subtitles,
            DesktopSymbol::Fullscreen,
            DesktopSymbol::Check,
        ] {
            let icon = rasterize_icon(symbol, 24, 0xedb374);
            assert!(
                icon.pixels().any(|p| p[3] > 0),
                "{symbol:?} produced empty pixels"
            );
        }
    }

    #[test]
    fn cinema_layout_keeps_controls_balanced_across_sizes() {
        for (w, h) in [(1280_u32, 720_u32), (760, 420)] {
            let layout = Layout::from_dimensions(w, h, w as f32, h as f32);
            let bar = layout.transport.bar_rect;
            let track = layout.transport.progress_rect;
            let play = layout.button(PlaybackUiAction::TogglePause);
            assert!(bar.x > 0 && bar.x + bar.width < w);
            assert!(bar.y + bar.height < h);
            assert!(track.x > bar.x && track.x + track.width < bar.x + bar.width);
            assert!(layout.transport.progress_hit_rect.height >= 24);
            assert!(play.y > track.y + track.height);
            let bar_center = bar.x + bar.width / 2;
            let play_center = play.x + play.width / 2;
            assert!(bar_center.abs_diff(play_center) <= 2);
            assert!(
                layout.fullscreen_button_rect.x + layout.fullscreen_button_rect.width
                    <= bar.x + bar.width
            );
            if layout.show_volume {
                assert!(
                    layout.volume_track_rect.x + layout.volume_track_rect.width
                        <= layout.speed_button_rect.x
                );
            }
        }
    }
}
