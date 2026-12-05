//! Screening Room popovers and dialogs: speed picker, track picker, resume prompt, and shortcuts.
use std::time::Duration;

use player_model::{MediaTrackKind, MediaTrackSelection};
use player_render_wgpu::PLAYBACK_RATES;
use wgpui::{prelude::*, *};

use crate::{
    controls::Layout,
    desktop_symbols::DesktopSymbol as Symbol,
    desktop_ui::{ControlAction, format_duration},
    gpui_window::Player,
    theme,
};

pub(super) fn choice(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    cx: &mut Context<Player>,
    run: impl Fn(&mut Player, &mut Context<Player>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .rounded(px(8.))
        .px(px(10.))
        .py(px(6.))
        .cursor_pointer()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(theme::TEXT_PRIMARY))
        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
        .child(title.into())
        .on_click(cx.listener(move |p, _, _, cx| run(p, cx)))
}

fn popover_row(
    player: &Player,
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    selected: bool,
    cx: &mut Context<Player>,
    run: impl Fn(&mut Player, &mut Context<Player>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .px(px(10.))
        .rounded(px(7.))
        .cursor_pointer()
        .bg(if selected {
            rgb(theme::SURFACE_ACTIVE)
        } else {
            rgba(0x00000000)
        })
        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if selected {
            theme::AMBER
        } else {
            theme::TEXT_PRIMARY
        }))
        .on_click(cx.listener(move |p, _, _, cx| run(p, cx)))
        .child(div().flex_1().min_w_0().text_ellipsis().child(title.into()))
        .when(selected, |row| {
            row.child(player.icons.symbol(Symbol::Check, 13, theme::AMBER))
        })
}

pub(super) fn speed_menu(
    player: &Player,
    layout: &Layout,
    cx: &mut Context<Player>,
) -> Stateful<Div> {
    let snap = player.snapshot();
    let anchor = layout.speed_button_rect;
    let width = 128_u32;
    let right_offset = layout
        .width
        .saturating_sub(anchor.x.saturating_add(anchor.width))
        .max(12);
    let bottom_offset = layout.height.saturating_sub(anchor.y).saturating_add(10);

    let mut menu = div()
        .id("speed-popover")
        .absolute()
        .right(px(right_offset as f32))
        .bottom(px(bottom_offset as f32))
        .w(px(width as f32))
        .p(px(6.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgba(theme::BORDER_HUD))
        .bg(rgba(theme::SURFACE_POPOVER))
        .shadow(theme::popover_shadows())
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .on_mouse_down_out(cx.listener(|p, e: &MouseDownEvent, _, cx| {
            if e.button == MouseButton::Left {
                p.speed_menu = false;
                cx.notify();
            }
        }))
        .child(
            div()
                .px(px(10.))
                .py(px(4.))
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_MUTED))
                .child("PLAYBACK SPEED"),
        );

    for (index, &(rate, label_text)) in PLAYBACK_RATES.iter().enumerate() {
        let selected = (rate - snap.playback_rate).abs() < 0.05;
        menu = menu.child(
            popover_row(
                player,
                ("speed-opt", index),
                label_text.to_lowercase(),
                selected,
                cx,
                move |p, cx| {
                    p.speed_menu = false;
                    p.action(ControlAction::SetRate(rate), cx);
                },
            )
            .font_features(theme::TABULAR_DIGITS.clone()),
        );
    }
    menu
}

pub(super) fn audio_menu(
    player: &Player,
    layout: &Layout,
    cx: &mut Context<Player>,
) -> Stateful<Div> {
    let snap = player.snapshot();
    let anchor = layout.tracks_button_rect;
    let right_offset = layout
        .width
        .saturating_sub(anchor.x.saturating_add(anchor.width))
        .max(12);
    let bottom_offset = layout.height.saturating_sub(anchor.y).saturating_add(10);

    let mut menu = div()
        .id("audio-menu")
        .absolute()
        .right(px(right_offset as f32))
        .bottom(px(bottom_offset as f32))
        .w(px(276.))
        .max_h(px(layout.height.saturating_sub(150).max(160) as f32))
        .overflow_y_scroll()
        .rounded(px(12.))
        .p(px(8.))
        .border_1()
        .border_color(rgba(theme::BORDER_HUD))
        .bg(rgba(theme::SURFACE_POPOVER))
        .shadow(theme::popover_shadows())
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .on_mouse_down_out(cx.listener(|p, e: &MouseDownEvent, _, cx| {
            if e.button == MouseButton::Left {
                p.audio_menu = false;
                cx.notify();
            }
        }));

    let media = &snap.media_info;
    let generation = player.app.launch.generation();
    for (kind, heading_text, title, selection) in [
        (
            MediaTrackKind::Audio,
            "AUDIO TRACK",
            "Audio",
            &media.track_selection.audio,
        ),
        (
            MediaTrackKind::Subtitle,
            "SUBTITLES",
            "Subtitles",
            &media.track_selection.subtitle,
        ),
    ] {
        menu = menu.child(
            div()
                .px(px(10.))
                .pt(px(6.))
                .pb(px(3.))
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_MUTED))
                .child(heading_text),
        );
        let mut options = vec![(MediaTrackSelection::auto(), "Automatic".to_owned())];
        if kind == MediaTrackKind::Subtitle {
            options.push((MediaTrackSelection::disabled(), "Off".to_owned()));
        }
        for track in media.track_catalog.tracks.iter().filter(|t| t.kind == kind) {
            let name = match (&track.label, &track.language) {
                (Some(label), Some(lang)) if label != lang => format!("{label} · {lang}"),
                (Some(name), _) | (_, Some(name)) => name.clone(),
                _ => format!(
                    "{title} {}",
                    track.id.rsplit('/').next().unwrap_or(&track.id)
                ),
            };
            options.push((MediaTrackSelection::track(&track.id), name));
        }
        for (index, (option, name)) in options.into_iter().enumerate() {
            let selected = option == *selection;
            menu = menu.child(popover_row(
                player,
                (title, index),
                name,
                selected,
                cx,
                move |p, cx| {
                    if p.app.launch.generation() != generation {
                        return;
                    }
                    if let Some(runtime) = p.app.runtime.as_mut() {
                        let result = if kind == MediaTrackKind::Audio {
                            runtime.set_audio_track_selection(option.clone())
                        } else {
                            runtime.set_subtitle_track_selection(option.clone())
                        };
                        if let Err(error) = result {
                            p.app.host_message = Some(error.to_string());
                        }
                    }
                    p.audio_menu = false;
                    cx.notify();
                },
            ));
        }
    }
    menu
}

pub(super) fn resume_prompt(position: Duration, cx: &mut Context<Player>) -> Stateful<Div> {
    let time_text = format_duration(position);
    div()
        .id("resume-prompt")
        .absolute()
        .w(px(324.))
        .rounded(px(16.))
        .p(px(18.))
        .border_1()
        .border_color(rgba(theme::BORDER_HUD))
        .bg(rgba(theme::SURFACE_POPOVER))
        .shadow(theme::hud_shadows())
        .flex()
        .flex_col()
        .gap(px(12.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .child("Continue watching?"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_features(theme::TABULAR_DIGITS.clone())
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(format!("Saved position at {time_text}")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .id("resume")
                        .h(px(36.))
                        .rounded(px(9.))
                        .bg(rgb(theme::AMBER))
                        .hover(|s| s.bg(rgb(theme::AMBER_HOVER)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(theme::TABULAR_DIGITS.clone())
                        .text_color(rgb(theme::AMBER_INK))
                        .on_click(cx.listener(|p, _, _, cx| {
                            if let Err(error) = p.app.choose_resume(true) {
                                p.app.host_message = Some(error.to_string());
                            }
                            cx.notify();
                        }))
                        .child(format!("Continue from {time_text}")),
                )
                .child(
                    div()
                        .id("restart")
                        .h(px(34.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(rgba(theme::BORDER_HAIRLINE))
                        .bg(rgb(theme::SURFACE_SUBTLE))
                        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .on_click(cx.listener(|p, _, _, cx| {
                            if let Err(error) = p.app.choose_resume(false) {
                                p.app.host_message = Some(error.to_string());
                            }
                            cx.notify();
                        }))
                        .child("Start over"),
                ),
        )
}

pub(super) fn shortcuts_modal(player: &Player, cx: &mut Context<Player>) -> Stateful<Div> {
    let entries = [
        ("Space", "Play / Pause"),
        ("← / →", "Seek back / forward 5s"),
        ("↑ / ↓", "Volume up / down"),
        ("M", "Mute / Unmute"),
        ("[ / ]", "Step playback speed"),
        ("F", "Toggle fullscreen"),
        ("Q", "Toggle queue & downloads drawer"),
        ("O / ⌘O", "Open local file"),
        ("⌘V", "Open copied HTTP(S) URL"),
        ("Esc", "Close overlay or exit fullscreen"),
    ];

    let mut rows = div().flex().flex_col().gap(px(8.));
    for (keys, desc) in entries {
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(desc),
                )
                .child(theme::kbd_chip(keys)),
        );
    }

    div()
        .id("shortcuts-modal")
        .absolute()
        .w(px(380.))
        .rounded(px(16.))
        .p(px(18.))
        .border_1()
        .border_color(rgba(theme::BORDER_HUD))
        .bg(rgba(theme::SURFACE_POPOVER))
        .shadow(theme::hud_shadows())
        .flex()
        .flex_col()
        .gap(px(14.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .on_mouse_down_out(cx.listener(|p, e: &MouseDownEvent, _, cx| {
            if e.button == MouseButton::Left {
                p.shortcuts_open = false;
                cx.notify();
            }
        }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .child("Keyboard Shortcuts"),
                )
                .child(
                    div()
                        .id("close-shortcuts")
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|p, _, _, cx| {
                            p.shortcuts_open = false;
                            cx.notify();
                        }))
                        .child(
                            player
                                .icons
                                .symbol(Symbol::Close, 14, theme::TEXT_SECONDARY),
                        ),
                ),
        )
        .child(rows)
}
