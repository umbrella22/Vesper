//! Screening Room stage header, welcome dropzone, and floating slide-over drawer.
use player_runtime::{PlayerSnapshot, PresentationState};
use wgpui::{prelude::*, *};

use crate::{
    controls::Layout,
    desktop_symbols::DesktopSymbol as Symbol,
    desktop_ui::{
        ControlAction as Action, DesktopDownloadTaskViewData, DesktopOverlayViewModel,
        DesktopSidebarTab as Tab,
    },
    gpui_window::Player,
    theme,
};

fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .min_w_0()
        .text_ellipsis()
        .text_color(rgb(color))
        .child(text.into())
}

fn header_pill(
    id: impl Into<ElementId>,
    active: bool,
    cx: &mut Context<Player>,
    on_click: impl Fn(&mut Player, &mut Context<Player>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .border_1()
        .border_color(if active {
            theme::tint(theme::AMBER, 96)
        } else {
            rgba(theme::BORDER_HAIRLINE)
        })
        .bg(if active {
            theme::tint(theme::AMBER, 32)
        } else {
            rgba(0xf2eee60e)
        })
        .hover(move |s| {
            s.bg(if active {
                theme::tint(theme::AMBER, 44)
            } else {
                rgb(theme::SURFACE_HOVER)
            })
            .border_color(if active {
                theme::tint(theme::AMBER, 128)
            } else {
                rgba(theme::BORDER_HUD)
            })
        })
        .text_size(px(12.))
        .line_height(px(15.))
        .font_weight(FontWeight::MEDIUM)
        .on_click(cx.listener(move |p, _, _, cx| on_click(p, cx)))
}

fn protocol_meta(subtitle: &str) -> String {
    let mut parts = subtitle.split_whitespace();
    let proto = parts.next().unwrap_or("MEDIA");
    match parts.next() {
        Some(res) if res != "UNKNOWN" => format!("{proto} · {res}"),
        _ => proto.to_owned(),
    }
}

/// Airy borderless top stage header embedded in the top cinema scrim.
pub fn stage_toolbar(
    player: &Player,
    _layout: &Layout,
    snapshot: &PlayerSnapshot,
    cx: &mut Context<Player>,
) -> Div {
    let subtitle = crate::active_source_subtitle(snapshot);
    let meta = protocol_meta(&subtitle);
    let count = player.app.playlist_entries.len();
    let queue_active = player.sidebar_open && player.app.sidebar_tab == Tab::Playlist;
    let dl_active = player.sidebar_open && player.app.sidebar_tab == Tab::Downloads;
    let is_paused = snapshot.state == PresentationState::Paused && player.app.runtime.is_some();
    let is_loading = player.app.launch_status == Some(crate::SourceLaunchStatus::Loading);

    div()
        .absolute()
        .left(px(22.))
        .right(px(22.))
        .top(px(16.))
        .h(px(40.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(player.icons.symbol(Symbol::VesperMark, 18, theme::AMBER))
                .child(
                    label(player.app.current_source_label(), theme::TEXT_PRIMARY)
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgba(theme::BORDER_HAIRLINE))
                        .bg(rgba(0xf2eee60a))
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .font_features(theme::TABULAR_DIGITS.clone())
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(meta),
                )
                .when(is_paused || is_loading, |row| {
                    let text = if is_loading { "LOADING" } else { "PAUSED" };
                    row.child(
                        div()
                            .flex_none()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(theme::tint(theme::AMBER, 85))
                            .bg(theme::tint(theme::AMBER, 24))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(10.))
                            .line_height(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::AMBER))
                            .child(theme::status_dot(theme::AMBER))
                            .child(text),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    header_pill("stage-open-file", false, cx, |p, cx| {
                        p.action(Action::OpenLocalFile, cx);
                    })
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .child(
                        player
                            .icons
                            .symbol(Symbol::FolderOpen, 14, theme::TEXT_SECONDARY),
                    )
                    .child("Open"),
                )
                .child(
                    header_pill("toggle-queue", queue_active, cx, |p, cx| {
                        p.open_playlist_drawer(cx);
                    })
                    .text_color(rgb(if queue_active {
                        theme::AMBER
                    } else {
                        theme::TEXT_PRIMARY
                    }))
                    .child(player.icons.symbol(
                        Symbol::Playlist,
                        14,
                        if queue_active {
                            theme::AMBER
                        } else {
                            theme::TEXT_SECONDARY
                        },
                    ))
                    .child("Queue")
                    .child(
                        div()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(rgba(0xf2eee614))
                            .text_size(px(10.))
                            .line_height(px(13.))
                            .font_features(theme::TABULAR_DIGITS.clone())
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(count.to_string()),
                    ),
                )
                .child(
                    header_pill("toggle-downloads", dl_active, cx, |p, cx| {
                        p.open_downloads_drawer(cx);
                    })
                    .px(px(8.))
                    .child(player.icons.symbol(
                        Symbol::Download,
                        14,
                        if dl_active {
                            theme::AMBER
                        } else {
                            theme::TEXT_SECONDARY
                        },
                    )),
                )
                .child(
                    header_pill("toggle-shortcuts", player.shortcuts_open, cx, |p, cx| {
                        p.close_popovers();
                        p.shortcuts_open = !p.shortcuts_open;
                        cx.notify();
                    })
                    .px(px(8.))
                    .child(player.icons.symbol(
                        Symbol::Keyboard,
                        14,
                        if player.shortcuts_open {
                            theme::AMBER
                        } else {
                            theme::TEXT_SECONDARY
                        },
                    )),
                ),
        )
}

/// Full-window warm-obsidian Screening Room welcome stage shown when no video is active.
pub fn empty_stage(player: &Player, cx: &mut Context<Player>) -> Div {
    let count = player.app.playlist_entries.len();
    let dl_count = player.app.download_controller.tasks().len();

    let header = div()
        .h(px(64.))
        .w_full()
        .px(px(24.))
        .border_b_1()
        .border_color(rgba(theme::BORDER_HAIRLINE))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(player.icons.symbol(Symbol::VesperMark, 22, theme::AMBER))
                .child(
                    div()
                        .text_size(px(18.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .child("Vesper"),
                )
                .child(div().w(px(1.)).h(px(14.)).bg(rgba(theme::BORDER_HUD)))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child("Screening Room"),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    header_pill(
                        "empty-queue-btn",
                        player.sidebar_open && player.app.sidebar_tab == Tab::Playlist,
                        cx,
                        |p, cx| p.open_playlist_drawer(cx),
                    )
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .child(
                        player
                            .icons
                            .symbol(Symbol::Playlist, 14, theme::TEXT_SECONDARY),
                    )
                    .child("Queue")
                    .child(
                        div()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(rgba(0xf2eee614))
                            .text_size(px(10.))
                            .font_features(theme::TABULAR_DIGITS.clone())
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(count.to_string()),
                    ),
                )
                .child(
                    header_pill(
                        "empty-downloads-btn",
                        player.sidebar_open && player.app.sidebar_tab == Tab::Downloads,
                        cx,
                        |p, cx| p.open_downloads_drawer(cx),
                    )
                    .text_color(rgb(theme::TEXT_PRIMARY))
                    .child(
                        player
                            .icons
                            .symbol(Symbol::Download, 14, theme::TEXT_SECONDARY),
                    )
                    .child("Downloads")
                    .when(dl_count > 0, |d| {
                        d.child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(rgba(0xf2eee614))
                                .text_size(px(10.))
                                .font_features(theme::TABULAR_DIGITS.clone())
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child(dl_count.to_string()),
                        )
                    }),
                )
                .child(
                    header_pill("empty-shortcuts-btn", player.shortcuts_open, cx, |p, cx| {
                        p.close_popovers();
                        p.shortcuts_open = !p.shortcuts_open;
                        cx.notify();
                    })
                    .px(px(8.))
                    .child(player.icons.symbol(
                        Symbol::Keyboard,
                        14,
                        theme::TEXT_SECONDARY,
                    )),
                ),
        );

    let dropzone = div()
        .w(px(540.))
        .max_w_full()
        .p(px(32.))
        .rounded(px(20.))
        .border_1()
        .border_dashed()
        .border_color(rgba(0xf2eee626))
        .bg(rgb(theme::SURFACE_ELEVATED))
        .shadow(theme::hud_shadows())
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.))
        .child(
            div()
                .w(px(56.))
                .h(px(56.))
                .rounded(px(16.))
                .border_1()
                .border_color(theme::tint(theme::AMBER, 85))
                .bg(theme::tint(theme::AMBER, 24))
                .flex()
                .items_center()
                .justify_center()
                .child(player.icons.symbol(Symbol::VesperMark, 26, theme::AMBER)),
        )
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_PRIMARY))
                .child("Drop media to begin"),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .text_center()
                .child("Drop local video files onto the stage, paste a link with ⌘V, or browse."),
        )
        .child(
            div()
                .mt(px(6.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(
                    div()
                        .id("welcome-open-file")
                        .h(px(38.))
                        .px(px(16.))
                        .rounded(px(10.))
                        .bg(rgb(theme::AMBER))
                        .hover(|s| s.bg(rgb(theme::AMBER_HOVER)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::AMBER_INK))
                        .on_click(cx.listener(|p, _, _, cx| p.action(Action::OpenLocalFile, cx)))
                        .child(
                            player
                                .icons
                                .symbol(Symbol::FolderOpen, 15, theme::AMBER_INK),
                        )
                        .child("Open File")
                        .child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(rgba(0x1e160d20))
                                .text_size(px(10.))
                                .child("O"),
                        ),
                )
                .child(
                    div()
                        .id("welcome-paste-link")
                        .h(px(38.))
                        .px(px(14.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgba(theme::BORDER_HUD))
                        .bg(rgb(theme::SURFACE_SUBTLE))
                        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT_PRIMARY))
                        .on_click(cx.listener(|p, _, _, cx| p.open_copied_link(cx)))
                        .child(player.icons.symbol(Symbol::Link, 15, theme::TEXT_SECONDARY))
                        .child("Paste Link")
                        .child(theme::kbd_chip("⌘V")),
                )
                .child(
                    div()
                        .id("welcome-examples")
                        .h(px(38.))
                        .px(px(14.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(if player.examples_menu {
                            theme::tint(theme::AMBER, 90)
                        } else {
                            rgba(theme::BORDER_HUD)
                        })
                        .bg(if player.examples_menu {
                            theme::tint(theme::AMBER, 24)
                        } else {
                            rgb(theme::SURFACE_SUBTLE)
                        })
                        .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if player.examples_menu {
                            theme::AMBER
                        } else {
                            theme::TEXT_PRIMARY
                        }))
                        .on_click(cx.listener(|p, _, _, cx| {
                            p.examples_menu = !p.examples_menu;
                            cx.notify();
                        }))
                        .child(player.icons.symbol(
                            Symbol::Stream,
                            15,
                            if player.examples_menu {
                                theme::AMBER
                            } else {
                                theme::TEXT_SECONDARY
                            },
                        ))
                        .child("Examples"),
                ),
        )
        .when(player.examples_menu, |card| {
            card.child(
                div()
                    .mt(px(4.))
                    .pt(px(12.))
                    .w_full()
                    .border_t_1()
                    .border_color(rgba(theme::BORDER_HAIRLINE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(10.))
                    .child(demo_chip(
                        player,
                        "welcome-hls",
                        "Play HLS Demo",
                        Symbol::Stream,
                        Action::OpenHlsDemo,
                        cx,
                    ))
                    .child(demo_chip(
                        player,
                        "welcome-dash",
                        "Play DASH Demo",
                        Symbol::DashGrid,
                        Action::OpenDashDemo,
                        cx,
                    )),
            )
        });

    let resume_card = player.app.latest_bookmark.clone().map(|path| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        div()
            .id("welcome-continue-watching")
            .w(px(540.))
            .max_w_full()
            .px(px(16.))
            .py(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgba(theme::BORDER_HAIRLINE))
            .bg(rgb(theme::SURFACE_ELEVATED))
            .hover(|s| {
                s.bg(rgb(theme::SURFACE_ACTIVE))
                    .border_color(theme::tint(theme::AMBER, 96))
            })
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(12.))
            .on_click(cx.listener(move |p, _, _, cx| {
                let generation = p.app.launch.generation();
                p.open_paths(std::slice::from_ref(&path), false, cx);
                p.app.resume_on_open = p.app.launch.generation() != generation;
            }))
            .child(
                div()
                    .w(px(34.))
                    .h(px(34.))
                    .rounded(px(10.))
                    .bg(theme::tint(theme::AMBER, 28))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(player.icons.symbol(Symbol::Play, 15, theme::AMBER)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme::AMBER))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Continue watching"),
                    )
                    .child(
                        label(name, theme::TEXT_PRIMARY)
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    ),
            )
            .child(
                player
                    .icons
                    .symbol(Symbol::ChevronRight, 16, theme::TEXT_SECONDARY),
            )
    });

    div()
        .absolute()
        .inset_0()
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(0x191a18), 0.),
            linear_color_stop(rgb(theme::CANVAS_BG), 1.),
        ))
        .flex()
        .flex_col()
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .px(px(24.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .child(dropzone)
                .children(resume_card),
        )
}

fn demo_chip(
    player: &Player,
    id: impl Into<ElementId>,
    title: &'static str,
    symbol: Symbol,
    action: Action,
    cx: &mut Context<Player>,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .px(px(12.))
        .rounded(px(9.))
        .border_1()
        .border_color(rgba(theme::BORDER_HAIRLINE))
        .bg(rgb(theme::SURFACE_SUBTLE))
        .hover(|s| {
            s.bg(rgb(theme::SURFACE_HOVER))
                .border_color(theme::tint(theme::AMBER, 85))
        })
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::TEXT_PRIMARY))
        .on_click(cx.listener(move |p, _, _, cx| p.action(action, cx)))
        .child(player.icons.symbol(symbol, 14, theme::AMBER))
        .child(title)
}

struct DrawerButtonStyle {
    symbol: Symbol,
    accent: u32,
    active: bool,
    enabled: bool,
}

fn drawer_action_button(
    player: &Player,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    style: DrawerButtonStyle,
    cx: &mut Context<Player>,
    on_click: impl Fn(&mut Player, &mut Context<Player>) + 'static,
) -> Stateful<Div> {
    let mut btn = div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h(px(34.))
        .px(px(8.))
        .rounded(px(9.))
        .border_1()
        .border_color(if style.active {
            theme::tint(theme::AMBER, 96)
        } else {
            rgba(theme::BORDER_HAIRLINE)
        })
        .bg(if style.active {
            theme::tint(theme::AMBER, 28)
        } else {
            rgb(theme::SURFACE_SUBTLE)
        })
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_size(px(12.))
        .line_height(px(15.))
        .font_weight(FontWeight::MEDIUM)
        .child(player.icons.symbol(style.symbol, 14, style.accent))
        .child(label(
            text,
            if style.active {
                theme::AMBER
            } else {
                theme::TEXT_PRIMARY
            },
        ));
    if style.enabled {
        btn = btn
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgb(theme::SURFACE_HOVER))
                    .border_color(rgba(theme::BORDER_HUD))
            })
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)));
    } else {
        btn = btn.opacity(0.42);
    }
    btn
}

fn drawer_header(
    player: &Player,
    model: &DesktopOverlayViewModel,
    cx: &mut Context<Player>,
) -> Div {
    let queue_active = model.sidebar_tab == Tab::Playlist;
    let dl_active = model.sidebar_tab == Tab::Downloads;
    let queue_count = model.playlist_items.len();

    let mut box_ = div().flex_none().flex().flex_col().gap(px(10.));

    // Segmented tab bar + close button
    box_ = box_.child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .h(px(36.))
                    .p(px(3.))
                    .rounded(px(10.))
                    .bg(rgb(theme::SURFACE_SUBTLE))
                    .border_1()
                    .border_color(rgba(theme::BORDER_HAIRLINE))
                    .flex()
                    .gap(px(3.))
                    .child(
                        div()
                            .id("queue-tab")
                            .flex_1()
                            .h_full()
                            .rounded(px(7.))
                            .cursor_pointer()
                            .bg(if queue_active {
                                rgb(theme::SURFACE_ACTIVE)
                            } else {
                                rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if queue_active {
                                theme::tint(theme::AMBER, 85)
                            } else {
                                rgba(0x00000000)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if queue_active {
                                theme::AMBER
                            } else {
                                theme::TEXT_SECONDARY
                            }))
                            .on_click(cx.listener(|p, _, _, cx| {
                                p.action(Action::SelectSidebarTab(Tab::Playlist), cx)
                            }))
                            .child("Queue")
                            .child(
                                div()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(rgba(0xf2eee612))
                                    .text_size(px(10.))
                                    .font_features(theme::TABULAR_DIGITS.clone())
                                    .child(queue_count.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .id("downloads-tab")
                            .flex_1()
                            .h_full()
                            .rounded(px(7.))
                            .cursor_pointer()
                            .bg(if dl_active {
                                rgb(theme::SURFACE_ACTIVE)
                            } else {
                                rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if dl_active {
                                theme::tint(theme::AMBER, 85)
                            } else {
                                rgba(0x00000000)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if dl_active {
                                theme::AMBER
                            } else {
                                theme::TEXT_SECONDARY
                            }))
                            .on_click(cx.listener(|p, _, _, cx| {
                                p.action(Action::SelectSidebarTab(Tab::Downloads), cx)
                            }))
                            .child("Downloads")
                            .when(!model.download_tasks.is_empty(), |t| {
                                t.child(theme::status_dot(if model.export_plugin_installed {
                                    theme::SUCCESS
                                } else {
                                    theme::AMBER
                                }))
                            }),
                    ),
            )
            .child(
                div()
                    .id("close-drawer")
                    .w(px(32.))
                    .h(px(32.))
                    .rounded(px(9.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(theme::SURFACE_HOVER)))
                    .on_click(cx.listener(|p, _, _, cx| p.toggle_sidebar(cx)))
                    .child(
                        player
                            .icons
                            .symbol(Symbol::Close, 15, theme::TEXT_SECONDARY),
                    ),
            ),
    );

    // Uniform 3-button source action strip
    box_ = box_.child(
        div()
            .flex()
            .gap(px(8.))
            .child(drawer_action_button(
                player,
                "open-file",
                "File",
                DrawerButtonStyle {
                    symbol: Symbol::FolderOpen,
                    accent: theme::AMBER,
                    active: false,
                    enabled: true,
                },
                cx,
                |p, cx| p.action(Action::OpenLocalFile, cx),
            ))
            .child(drawer_action_button(
                player,
                "open-link",
                "Paste",
                DrawerButtonStyle {
                    symbol: Symbol::Link,
                    accent: theme::TEXT_SECONDARY,
                    active: false,
                    enabled: true,
                },
                cx,
                |p, cx| p.open_copied_link(cx),
            ))
            .child(drawer_action_button(
                player,
                "examples",
                "Demos",
                DrawerButtonStyle {
                    symbol: Symbol::Stream,
                    accent: if player.examples_menu {
                        theme::AMBER
                    } else {
                        theme::TEXT_SECONDARY
                    },
                    active: player.examples_menu,
                    enabled: true,
                },
                cx,
                |p, cx| {
                    p.examples_menu = !p.examples_menu;
                    cx.notify();
                },
            )),
    );

    if player.examples_menu {
        box_ = box_.child(
            div()
                .p(px(8.))
                .rounded(px(12.))
                .border_1()
                .border_color(rgba(theme::BORDER_HAIRLINE))
                .bg(rgb(theme::SURFACE_ELEVATED))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(crate::media_menu::choice(
                    "open-hls",
                    "Play HLS demo",
                    cx,
                    |p, cx| p.action(Action::OpenHlsDemo, cx),
                ))
                .child(crate::media_menu::choice(
                    "open-dash",
                    "Play DASH demo",
                    cx,
                    |p, cx| p.action(Action::OpenDashDemo, cx),
                ))
                .child(crate::media_menu::choice(
                    "download-hls",
                    "Download HLS demo",
                    cx,
                    |p, cx| p.action(Action::CreateDownloadHlsDemo, cx),
                ))
                .child(crate::media_menu::choice(
                    "download-dash",
                    "Download DASH demo",
                    cx,
                    |p, cx| p.action(Action::CreateDownloadDashDemo, cx),
                )),
        );
    }

    if player.app.source.is_none()
        && let Some(path) = player.app.latest_bookmark.clone()
    {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        box_ = box_.child(
            div()
                .id("continue-watching")
                .px(px(10.))
                .py(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme::tint(theme::AMBER, 70))
                .bg(theme::tint(theme::AMBER, 18))
                .hover(|s| s.bg(theme::tint(theme::AMBER, 30)))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.))
                .on_click(cx.listener(move |p, _, _, cx| {
                    let generation = p.app.launch.generation();
                    p.open_paths(std::slice::from_ref(&path), false, cx);
                    p.app.resume_on_open = p.app.launch.generation() != generation;
                }))
                .child(player.icons.symbol(Symbol::Play, 13, theme::AMBER))
                .child(
                    label(format!("Resume · {name}"), theme::TEXT_PRIMARY)
                        .flex_1()
                        .text_size(px(12.)),
                ),
        );
    }

    box_
}

fn empty_box(message: &'static str) -> Div {
    div()
        .w_full()
        .py(px(28.))
        .px(px(16.))
        .rounded(px(12.))
        .border_1()
        .border_dashed()
        .border_color(rgba(theme::BORDER_HAIRLINE))
        .bg(rgba(0xf2eee605))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .child(label(message, theme::TEXT_SECONDARY))
}

fn playlist(player: &Player, model: &DesktopOverlayViewModel, cx: &mut Context<Player>) -> Div {
    let mut list = div().flex().flex_col().gap(px(6.));
    if model.playlist_items.is_empty() {
        return list.child(empty_box("Queue is empty — drop files to add"));
    }

    for (index, item) in model.playlist_items.iter().enumerate() {
        let active = item.is_active;
        let status_caption = if active {
            match item.status.as_str() {
                "LOADING" => "Loading…",
                "FAILED" => "Failed to open",
                _ => "Now playing",
            }
        } else {
            "Ready"
        };
        let status_color = if active && item.status == "FAILED" {
            theme::DANGER
        } else if active {
            theme::AMBER
        } else {
            theme::TEXT_MUTED
        };

        let row =
            div()
                .id(("playlist-item", index))
                .w_full()
                .h(px(54.))
                .px(px(10.))
                .relative()
                .flex_none()
                .rounded(px(10.))
                .border_1()
                .border_color(if active {
                    theme::tint(theme::AMBER, 85)
                } else {
                    rgba(theme::BORDER_HAIRLINE)
                })
                .bg(if active {
                    rgb(theme::SURFACE_ACTIVE)
                } else {
                    rgb(theme::SURFACE_ELEVATED)
                })
                .cursor_pointer()
                .when(!active, |v| {
                    v.hover(|s| {
                        s.bg(rgb(theme::SURFACE_HOVER))
                            .border_color(rgba(theme::BORDER_HUD))
                    })
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.action(Action::FocusPlaylistItem(index), cx)
                }))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(active, |v| {
                    v.child(
                        div()
                            .w(px(3.))
                            .h(px(26.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(theme::AMBER)),
                    )
                })
                .child(
                    div()
                        .w(px(30.))
                        .h(px(30.))
                        .flex_none()
                        .rounded(px(8.))
                        .bg(if active {
                            theme::tint(theme::AMBER, 28)
                        } else {
                            rgba(0xf2eee60a)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if active {
                            player
                                .icons
                                .symbol(Symbol::Waveform, 14, theme::AMBER)
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(11.))
                                .font_features(theme::TABULAR_DIGITS.clone())
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format!("{:02}", index + 1))
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            label(item.label.clone(), theme::TEXT_PRIMARY)
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                }),
                        )
                        .child(
                            label(status_caption, status_color)
                                .text_size(px(11.))
                                .line_height(px(14.)),
                        ),
                );
        list = list.child(row);
    }
    list
}

fn downloads(player: &Player, model: &DesktopOverlayViewModel, cx: &mut Context<Player>) -> Div {
    let can_download_current = player
        .app
        .is_control_action_available(Action::CreateDownloadCurrentSource);
    let mut list = div().flex().flex_col().gap(px(10.)).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(drawer_action_button(
                player,
                "download-current",
                "Download current",
                DrawerButtonStyle {
                    symbol: Symbol::Download,
                    accent: if can_download_current {
                        theme::AMBER
                    } else {
                        theme::TEXT_MUTED
                    },
                    active: false,
                    enabled: can_download_current,
                },
                cx,
                |p, cx| p.action(Action::CreateDownloadCurrentSource, cx),
            ))
            .child(
                div()
                    .flex_none()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgba(theme::BORDER_HAIRLINE))
                    .bg(rgb(theme::SURFACE_ELEVATED))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.))
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(theme::status_dot(if model.export_plugin_installed {
                        theme::SUCCESS
                    } else {
                        theme::TEXT_MUTED
                    }))
                    .child(if model.export_plugin_installed {
                        "MP4 ready"
                    } else {
                        "MP4 off"
                    }),
            ),
    );

    for pending in &model.pending_downloads {
        list = list.child(
            div()
                .p(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(rgba(theme::BORDER_HAIRLINE))
                .bg(rgb(theme::SURFACE_ELEVATED))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    label(pending.label.clone(), theme::TEXT_PRIMARY)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(
                    label(
                        format!("Preparing · {}", pending.source_uri),
                        theme::TEXT_SECONDARY,
                    )
                    .text_size(px(11.)),
                ),
        );
    }

    if model.pending_downloads.is_empty() && model.download_tasks.is_empty() {
        list = list.child(empty_box("No offline downloads yet"));
    }

    for task in &model.download_tasks {
        list = list.child(task_card(player, task, model.export_plugin_installed, cx));
    }
    list
}

/// Right-anchored floating slide-over drawer. Never resizes or reflows the video stage.
pub fn panel(
    player: &Player,
    model: &DesktopOverlayViewModel,
    cx: &mut Context<Player>,
) -> Stateful<Div> {
    let (id, content) = match model.sidebar_tab {
        Tab::Playlist => ("queue-scroll", playlist(player, model, cx)),
        Tab::Downloads => ("download-scroll", downloads(player, model, cx)),
    };

    let mut drawer = div()
        .id("screening-drawer")
        .absolute()
        .right(px(12.))
        .top(px(12.))
        .bottom(px(12.))
        .w(px(340.))
        .rounded(px(16.))
        .border_1()
        .border_color(rgba(theme::BORDER_HUD))
        .bg(rgba(theme::SURFACE_DRAWER))
        .shadow(theme::hud_shadows())
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
        .child(drawer_header(player, model, cx))
        .child(
            div()
                .id(id)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(content),
        );

    if model.sidebar_tab == Tab::Downloads
        && let Some(message) = &model.download_message
    {
        drawer = drawer.child(
            div()
                .flex_none()
                .px(px(10.))
                .py(px(7.))
                .rounded(px(9.))
                .border_1()
                .border_color(rgba(theme::BORDER_HAIRLINE))
                .bg(rgb(theme::SURFACE_SUBTLE))
                .text_size(px(11.))
                .child(label(message.clone(), theme::TEXT_SECONDARY)),
        );
    }

    drawer
}

fn task_card(
    player: &Player,
    task: &DesktopDownloadTaskViewData,
    export_installed: bool,
    cx: &mut Context<Player>,
) -> Div {
    let id = task.task_id;
    let (icon, accent) = if task.error_message.is_some() || task.status == "FAILED" {
        (Symbol::AlertTriangle, theme::DANGER)
    } else if task.is_exporting {
        (Symbol::Export, theme::AMBER)
    } else if task.completed_path.is_some() || task.status == "COMPLETED" {
        (Symbol::CheckCircle, theme::SUCCESS)
    } else if task.status == "PAUSED" {
        (Symbol::Download, theme::TEXT_SECONDARY)
    } else {
        (Symbol::Download, theme::AMBER)
    };

    let mut card = div()
        .w_full()
        .flex_none()
        .p(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgba(theme::BORDER_HAIRLINE))
        .bg(rgb(theme::SURFACE_ELEVATED))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(28.))
                        .h(px(28.))
                        .flex_none()
                        .rounded(px(8.))
                        .bg(theme::tint(accent, 24))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(player.icons.symbol(icon, 14, accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            label(task.label.clone(), theme::TEXT_PRIMARY)
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(11.))
                                .font_features(theme::TABULAR_DIGITS.clone())
                                .child(
                                    label(task.status.clone(), accent)
                                        .font_weight(FontWeight::MEDIUM),
                                )
                                .child(div().text_color(rgb(theme::TEXT_MUTED)).child("·"))
                                .child(
                                    label(task.progress_summary.clone(), theme::TEXT_SECONDARY)
                                        .flex_1(),
                                ),
                        ),
                ),
        );

    if let Some(ratio) = task.export_progress.or(task.progress_ratio) {
        card = card.child(
            div()
                .h(px(3.))
                .w_full()
                .rounded_full()
                .bg(rgba(0xf2eee618))
                .child(
                    div()
                        .h_full()
                        .w(relative(ratio.clamp(0., 1.)))
                        .rounded_full()
                        .bg(rgb(accent)),
                ),
        );
    }

    let detail = if task.is_exporting {
        Some(format!(
            "Exporting {:.0}%",
            task.export_progress.unwrap_or(0.) * 100.
        ))
    } else {
        task.error_message
            .as_ref()
            .or(task.completed_path.as_ref())
            .cloned()
    };
    if let Some(detail) = detail {
        card = card.child(
            label(
                detail,
                if task.error_message.is_some() {
                    theme::DANGER
                } else {
                    theme::TEXT_SECONDARY
                },
            )
            .text_size(px(11.))
            .line_height(px(14.)),
        );
    }

    let mut actions = div().flex().items_center().gap(px(6.));
    if let Some(text) = &task.primary_action_label {
        let caption = match text.as_str() {
            "PAUSE" => "Pause",
            "RESUME" => "Resume",
            "OPEN" => "Play",
            "RETRY" => "Retry",
            other => other,
        };
        let is_open = text == "OPEN";
        actions = actions.child(drawer_action_button(
            player,
            ("task-primary", id),
            caption.to_owned(),
            DrawerButtonStyle {
                symbol: if is_open {
                    Symbol::Play
                } else {
                    Symbol::Download
                },
                accent: if is_open {
                    theme::AMBER
                } else {
                    theme::TEXT_PRIMARY
                },
                active: is_open,
                enabled: true,
            },
            cx,
            move |p, cx| p.action(Action::DownloadPrimaryAction(id), cx),
        ));
    }
    if task.export_action_label.is_some() {
        actions = actions.child(drawer_action_button(
            player,
            ("task-export", id),
            "MP4",
            DrawerButtonStyle {
                symbol: Symbol::Export,
                accent: theme::TEXT_PRIMARY,
                active: false,
                enabled: task.is_export_enabled && export_installed,
            },
            cx,
            move |p, cx| p.action(Action::DownloadExport(id), cx),
        ));
    }
    actions = actions.child(
        div()
            .id(("task-remove", id))
            .w(px(34.))
            .h(px(34.))
            .flex_none()
            .rounded(px(9.))
            .border_1()
            .border_color(rgba(theme::BORDER_HAIRLINE))
            .bg(rgb(theme::SURFACE_SUBTLE))
            .when(task.is_remove_enabled, |b| {
                b.cursor_pointer()
                    .hover(|s| {
                        s.bg(theme::tint(theme::DANGER, 28))
                            .border_color(theme::tint(theme::DANGER, 96))
                    })
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.action(Action::DownloadRemove(id), cx);
                    }))
            })
            .when(!task.is_remove_enabled, |b| b.opacity(0.42))
            .flex()
            .items_center()
            .justify_center()
            .child(
                player
                    .icons
                    .symbol(Symbol::Remove, 13, theme::TEXT_SECONDARY),
            ),
    );

    card.child(actions)
}
