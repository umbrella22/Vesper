//! Shared geometry and system-font labels for the desktop player's floating transport.

use std::sync::{Arc, LazyLock};

use player_render_wgpu::{
    PLAYBACK_RATES as CONTROL_RATES, PlaybackControl,
    PlaybackLayoutMetrics as DesktopUiLayoutMetrics, PlaybackRect as DesktopUiRect,
    PlaybackUiAction, PlaybackUiLayout,
};
use wgpui::{prelude::*, *};

const TEXT_SIZE: f32 = 11.;
const LINE_HEIGHT: f32 = 14.;
const HORIZONTAL_INSET: u32 = 16;
static TABULAR_DIGITS: LazyLock<FontFeatures> =
    LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

pub fn window_layout(window: &Window, width: u32, height: u32) -> Option<PlaybackUiLayout> {
    let style = TextStyle {
        font_features: TABULAR_DIGITS.clone(),
        ..window.text_style()
    };
    layout(width, height, |text| {
        let line = window.text_system().layout_line(
            text,
            px(TEXT_SIZE),
            &[style.to_run(text.len())],
            None,
        );
        f32::from(line.width).ceil() as u32
    })
}

pub fn layout(
    stage_width: u32,
    frame_height: u32,
    text_width: impl Fn(&str) -> u32,
) -> Option<PlaybackUiLayout> {
    let metrics = DesktopUiLayoutMetrics::for_surface(stage_width, frame_height)?;
    let control_bar_width = stage_width
        .saturating_mul(34)
        .saturating_div(100)
        .clamp(300, 420)
        .min(stage_width.saturating_sub(48));
    let control_bar_height = 84;
    let control_bar_rect = DesktopUiRect {
        x: stage_width
            .saturating_div(2)
            .saturating_sub(control_bar_width.saturating_div(2)),
        y: frame_height
            .saturating_sub(control_bar_height)
            .saturating_sub(28),
        width: control_bar_width,
        height: control_bar_height,
    };
    let mut playback_controls = Vec::new();
    let control_content_rect = DesktopUiRect {
        x: control_bar_rect.x.saturating_add(HORIZONTAL_INSET),
        y: control_bar_rect.y.saturating_add(14),
        width: control_bar_rect.width.saturating_sub(2 * HORIZONTAL_INSET),
        height: control_bar_rect.height.saturating_sub(28),
    };

    let rate_gap = (metrics.gap / 2).max(6);
    let rate_height = 20;
    let top_row_y = control_bar_rect
        .y
        .saturating_sub(rate_height)
        .saturating_sub(10);
    let rate_widths = CONTROL_RATES
        .iter()
        .map(|(_, label)| text_width(label).saturating_add(14).max(32))
        .collect::<Vec<_>>();
    let total_rate_width = rate_widths.iter().sum::<u32>()
        + rate_gap.saturating_mul(rate_widths.len().saturating_sub(1) as u32);
    let mut rate_x = control_bar_rect
        .x
        .saturating_add(control_bar_rect.width.saturating_sub(total_rate_width) / 2);
    for ((&(rate, _), width), index) in CONTROL_RATES
        .iter()
        .zip(rate_widths.iter().copied())
        .zip(0..CONTROL_RATES.len())
    {
        playback_controls.push(PlaybackControl {
            rect: DesktopUiRect {
                x: rate_x,
                y: top_row_y,
                width,
                height: rate_height,
            },
            action: PlaybackUiAction::SetRate(rate),
        });
        if index + 1 < CONTROL_RATES.len() {
            rate_x = rate_x.saturating_add(width + rate_gap);
        }
    }

    let progress_label_width = text_width("00:00").saturating_add(10);
    let progress_rect = DesktopUiRect {
        x: control_content_rect
            .x
            .saturating_add(progress_label_width)
            .saturating_add(10),
        y: control_bar_rect
            .y
            .saturating_add(control_bar_rect.height)
            .saturating_sub(24),
        width: control_content_rect
            .width
            .saturating_sub(progress_label_width.saturating_mul(2))
            .saturating_sub(20),
        height: metrics.progress_height.max(4),
    };
    let progress_hit_top = metrics.progress_hit_slop_top.saturating_add(4);
    let progress_hit_bottom = metrics.progress_hit_slop_bottom.saturating_add(8);
    let progress_hit_y = progress_rect.y.saturating_sub(progress_hit_top);
    let progress_hit_bottom_y = progress_rect
        .y
        .saturating_add(progress_rect.height)
        .saturating_add(progress_hit_bottom)
        .min(frame_height);
    let progress_hit_rect = DesktopUiRect {
        x: progress_rect.x,
        y: progress_hit_y,
        width: progress_rect.width,
        height: progress_hit_bottom_y.saturating_sub(progress_hit_y),
    };

    let primary_size = 28;
    let secondary_size = 22;
    let utility_size = 18;
    let transport_top_y = control_bar_rect.y.saturating_add(16);
    let buttons = [
        (PlaybackUiAction::SeekStart, 0, utility_size),
        (PlaybackUiAction::SeekBack, 10, secondary_size),
        (PlaybackUiAction::TogglePause, 10, primary_size),
        (PlaybackUiAction::SeekForward, 10, secondary_size),
        (PlaybackUiAction::SeekEnd, 8, utility_size),
        (PlaybackUiAction::Stop, 8, utility_size),
    ];
    let transport_width = buttons.iter().map(|(_, gap, size)| gap + size).sum();
    let mut current_x = control_bar_rect
        .x
        .saturating_add(control_bar_rect.width.saturating_sub(transport_width) / 2);
    for (action, gap, size) in buttons {
        current_x += gap;
        let y = transport_top_y.saturating_add(primary_size.saturating_sub(size) / 2);
        playback_controls.push(PlaybackControl {
            rect: DesktopUiRect {
                x: current_x,
                y,
                width: size,
                height: size,
            },
            action,
        });
        current_x = current_x.saturating_add(size);
    }

    Some(PlaybackUiLayout::from_parts(
        metrics,
        control_bar_rect,
        progress_rect,
        progress_hit_rect,
        playback_controls,
    ))
}

pub fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_size(px(TEXT_SIZE))
        .line_height(px(LINE_HEIGHT))
        .font_features(TABULAR_DIGITS.clone())
        .whitespace_nowrap()
        .text_color(rgb(color))
        .child(text.into())
}

pub fn timestamps(layout: &PlaybackUiLayout, elapsed: String, duration: String) -> Div {
    let bar = layout.bar_rect;
    let track = layout.progress_rect;
    let left = bar.x + HORIZONTAL_INSET;
    let available = track.x.saturating_sub(left + 4);
    let timestamp = |text| label(text, 0xb4b4b8).max_w(px(available as f32)).truncate();
    div()
        .absolute()
        .left(px(left as f32))
        .w(px(bar.width.saturating_sub(2 * HORIZONTAL_INSET) as f32))
        .top(px(track.y as f32 + (track.height as f32 - LINE_HEIGHT) / 2.))
        .h(px(LINE_HEIGHT))
        .flex()
        .items_center()
        .justify_between()
        .child(timestamp(elapsed))
        .child(timestamp(duration))
}
