//! WGPUI elements for the same floating transport used by basic-player.
use std::sync::Arc;
use std::time::{Duration, Instant};

use player_render_wgpu::{PLAYBACK_RATES, PlaybackRect, PlaybackUiAction, PlaybackUiLayout};
use player_runtime::PresentationState;
use wgpui::{prelude::*, *};

use crate::{
    Player,
    desktop_symbols::{self, DesktopSymbol},
    desktop_transport,
};

const HIDE_DELAY: Duration = Duration::from_secs(2);
const FADE: Duration = Duration::from_millis(220);
const PANEL: u32 = 0x1e1e20d6;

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
    width: u32,
    height: u32,
}

impl Layout {
    pub fn new(window: &Window, aspect: f32) -> Self {
        let view = window.viewport_size();
        let (w, h) = (f32::from(view.width), f32::from(view.height));
        let width = (w.round() as u32).max(1);
        let height = (h.round() as u32).max(1);
        let video_width = w.min(h * aspect);
        Self {
            transport: desktop_transport::window_layout(window, width, height)
                .expect("nonempty stage"),
            video_width,
            video_height: video_width / aspect,
            width,
            height,
        }
    }

    pub fn seek_ratio(&self, x: Pixels) -> f64 {
        let track = self.transport.progress_rect;
        ((f64::from(f32::from(x)) - f64::from(track.x)) / f64::from(track.width.max(1)))
            .clamp(0., 1.)
    }

    pub fn button(&self, action: PlaybackUiAction) -> PlaybackRect {
        self.transport
            .controls
            .iter()
            .find(|c| c.action == action)
            .expect("transport button")
            .rect
    }

    // The context menu reuses the horizontal speed strip, translated to the pointer.
    fn menu_bounds(&self, anchor: Point<Pixels>) -> PlaybackRect {
        let first = self.button(PlaybackUiAction::SetRate(PLAYBACK_RATES[0].0));
        let last = self.button(PlaybackUiAction::SetRate(PLAYBACK_RATES.last().unwrap().0));
        let width = last.x + last.width - first.x + 8;
        let height = first.height + 8;
        PlaybackRect {
            x: (f32::from(anchor.x) as u32).min(self.width.saturating_sub(width)),
            y: (f32::from(anchor.y) as u32).min(self.height.saturating_sub(height)),
            width,
            height,
        }
    }

    pub fn rate_rect(&self, rate: f32, menu: Option<Point<Pixels>>) -> PlaybackRect {
        let mut rect = self.button(PlaybackUiAction::SetRate(rate));
        if let Some(anchor) = menu {
            let menu = self.menu_bounds(anchor);
            let first = self.button(PlaybackUiAction::SetRate(PLAYBACK_RATES[0].0));
            rect.x = menu.x + 4 + rect.x - first.x;
            rect.y = menu.y + 4;
        }
        rect
    }
}

struct Icon {
    symbol: DesktopSymbol,
    normal: Arc<RenderImage>,
    hover: Arc<RenderImage>,
}
pub struct Icons(Vec<Icon>);

impl Icons {
    pub fn new() -> Self {
        use DesktopSymbol::*;
        let mut icons = Vec::new();
        for (symbol, extent) in [
            (SeekStart, 18),
            (SeekBack, 22),
            (Play, 28),
            (Pause, 28),
            (SeekForward, 22),
            (SeekEnd, 18),
            (Stop, 18),
        ] {
            let side = extent * 2;
            let mut mask = vec![0; (4 * side * side) as usize];
            desktop_symbols::draw_symbol(
                &mut mask,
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
            let tint = |rgb: [u8; 3]| {
                let image = image::RgbaImage::from_fn(side, side, |x, y| {
                    let coverage = mask[(4 * (side * y + x)) as usize];
                    image::Rgba([rgb[0], rgb[1], rgb[2], coverage])
                });
                Arc::new(RenderImage::new([image::Frame::new(image)]))
            };
            let normal = if extent == 18 {
                [208, 214, 224]
            } else {
                [244, 246, 248]
            };
            icons.push(Icon {
                symbol,
                normal: tint(normal),
                hover: tint([255; 3]),
            });
        }
        Self(icons)
    }

    fn get(&self, action: PlaybackUiAction, playing: bool, hovered: bool) -> Arc<RenderImage> {
        let symbol = match action {
            PlaybackUiAction::TogglePause if playing => DesktopSymbol::Pause,
            PlaybackUiAction::TogglePause => DesktopSymbol::Play,
            PlaybackUiAction::SeekStart => DesktopSymbol::SeekStart,
            PlaybackUiAction::SeekBack => DesktopSymbol::SeekBack,
            PlaybackUiAction::SeekForward => DesktopSymbol::SeekForward,
            PlaybackUiAction::SeekEnd => DesktopSymbol::SeekEnd,
            PlaybackUiAction::Stop => DesktopSymbol::Stop,
            _ => unreachable!("only transport buttons use icons"),
        };
        let icon = self.0.iter().find(|i| i.symbol == symbol).unwrap();
        if hovered {
            icon.hover.clone()
        } else {
            icon.normal.clone()
        }
    }
}

fn at(rect: PlaybackRect) -> Div {
    div()
        .absolute()
        .left(px(rect.x as f32))
        .top(px(rect.y as f32))
        .w(px(rect.width as f32))
        .h(px(rect.height as f32))
}

fn clock(t: Duration) -> String {
    let seconds = t.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn transport(
    player: &mut Player,
    layout: &Layout,
    window: &mut Window,
    cx: &mut Context<Player>,
) -> Div {
    let snap = player.runtime.snapshot();
    let time = &snap.timeline;
    let pinned = player.menu.is_some() || player.drag.is_some() || player.error.is_some();
    let opacity = player.visibility.opacity(pinned, window);
    let layer = div().absolute().inset_0();
    if opacity <= 0. {
        return layer;
    }
    let bar = layout.transport.bar_rect;
    let track = layout.transport.progress_rect;
    let mut layer = layer
        .opacity(opacity)
        .child(at(bar).rounded(px(18.)).bg(rgba(PANEL)))
        .child(at(track).rounded(px(2.)).bg(rgba(0xffffff18)));

    if let Some(ratio) = player.drag.or_else(|| time.displayed_ratio()) {
        let played = (f64::from(track.width) * ratio.clamp(0., 1.)).round() as u32;
        let center = track.x + played.max(5).min(track.width.saturating_sub(5));
        layer = layer
            .child(
                at(PlaybackRect {
                    width: played,
                    ..track
                })
                .rounded(px(2.))
                .bg(rgb(0xf4f4f4)),
            )
            .child(
                at(PlaybackRect {
                    x: center.saturating_sub(5),
                    y: (track.y + track.height / 2).saturating_sub(5),
                    width: 10,
                    height: 10,
                })
                .rounded_full()
                .bg(rgba(0xfffffffa)),
            );
    }
    let position = player
        .drag
        .and_then(|r| time.position_for_ratio(r))
        .unwrap_or(time.position);
    let end = time.duration.map(clock).unwrap_or_else(|| "--:--".into());
    layer = layer.child(desktop_transport::timestamps(
        &layout.transport,
        clock(position),
        end,
    ));
    layer = layer.child(
        at(layout.transport.progress_hit_rect)
            .id("timeline")
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(Player::begin_seek)),
    );
    if let Some(anchor) = player.menu {
        layer = layer.child(
            at(layout.menu_bounds(anchor))
                .id("speed-menu")
                .rounded(px(10.))
                .bg(rgba(PANEL))
                .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if e.button == MouseButton::Left {
                        this.menu = None;
                        cx.notify();
                    }
                })),
        );
    }

    let pointer = window.mouse_position();
    for (i, control) in layout.transport.controls.iter().enumerate() {
        let action = control.action;
        let (rect, rate) = match action {
            PlaybackUiAction::SetRate(r) => (layout.rate_rect(r, player.menu), Some(r)),
            _ => (control.rect, None),
        };
        let hovered = rect.contains(f32::from(pointer.x) as u32, f32::from(pointer.y) as u32);
        let mut button = at(rect)
            .id(("transport-button", i))
            .flex()
            .justify_center()
            .items_center()
            .cursor_pointer()
            .on_hover(cx.listener(|_, _, _, cx| cx.notify()))
            .on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)));
        if let Some(rate) = rate {
            let active = (rate - snap.playback_rate).abs() < 0.05;
            let (bg, fg) = if active {
                (0xfafafaee, 0x181818)
            } else if hovered {
                (0xffffff12, 0xf4f6f8)
            } else {
                (0xffffff08, 0xb2bcc8)
            };
            let text = PLAYBACK_RATES.iter().find(|(r, _)| *r == rate).unwrap().1;
            button = button
                .rounded(px(8.))
                .bg(rgba(bg))
                .child(desktop_transport::label(text, fg));
        } else {
            let playing = snap.state == PresentationState::Playing;
            if hovered {
                let alpha = if action == PlaybackUiAction::TogglePause {
                    22
                } else {
                    18
                };
                button = button.rounded_full().bg(rgba(0xffffff00 | alpha));
            }
            button = button.child(img(player.icons.get(action, playing, hovered)).size_full());
        }
        layer = layer.child(button);
    }
    layer
}
