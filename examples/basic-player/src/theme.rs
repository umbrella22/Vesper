//! Shared "Vesper Screening Room" palette, elevation, and typography tokens
//! for the Rust desktop player.

use std::sync::{Arc, LazyLock};

use wgpui::{BoxShadow, Div, FontFeatures, FontWeight, Rgba, div, prelude::*, px, rgb, rgba};

// Surfaces (warm obsidian charcoal cinema palette)
pub const STAGE_VOID: u32 = 0x090a09;
pub const CANVAS_BG: u32 = 0x141514;
pub const SURFACE_ELEVATED: u32 = 0x1b1c1a;
pub const SURFACE_HUD: u32 = 0x181917e6;
pub const SURFACE_DRAWER: u32 = 0x181917f5;
pub const SURFACE_SUBTLE: u32 = 0x222320;
pub const SURFACE_HOVER: u32 = 0x2b2c28;
pub const SURFACE_ACTIVE: u32 = 0x2d2820;
pub const SURFACE_POPOVER: u32 = 0x1e1f1cf2;
pub const SURFACE_TOOLTIP: u32 = 0x252622;

// Borders
pub const BORDER_HAIRLINE: u32 = 0xf2eee617;
pub const BORDER_HUD: u32 = 0xf2eee624;
pub const BORDER_STRONG: u32 = 0xf2eee636;

// Typography
pub const TEXT_PRIMARY: u32 = 0xf2eee6;
pub const TEXT_SECONDARY: u32 = 0xa7a69f;
pub const TEXT_MUTED: u32 = 0x6e7068;

// Signature warm amber accent
pub const AMBER: u32 = 0xedb374;
pub const AMBER_HOVER: u32 = 0xf5c792;
pub const AMBER_KNOB: u32 = 0xf7d8ae;
pub const AMBER_INK: u32 = 0x1e160d;

// Semantic status accents (muted, used sparingly)
pub const SUCCESS: u32 = 0x7bc49b;
pub const DANGER: u32 = 0xe07a74;

pub static TABULAR_DIGITS: LazyLock<FontFeatures> =
    LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

pub fn tint(hex: u32, alpha: u8) -> Rgba {
    rgba((hex << 8) | u32::from(alpha))
}

pub fn hud_shadows() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(14.), rgba(0x0000007a).into()).blur_radius(px(36.)),
        BoxShadow::new(px(0.), px(4.), rgba(0x0000004d).into()).blur_radius(px(12.)),
    ]
}

pub fn popover_shadows() -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(10.), rgba(0x00000088).into()).blur_radius(px(28.)),
        BoxShadow::new(px(0.), px(2.), rgba(0x00000050).into()).blur_radius(px(8.)),
    ]
}

pub fn kbd_chip(key: &str) -> Div {
    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgba(0xf2eee624))
        .bg(rgba(0xf2eee60a))
        .text_size(px(10.))
        .line_height(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .font_features(TABULAR_DIGITS.clone())
        .text_color(rgb(TEXT_SECONDARY))
        .child(key.to_owned())
}

pub fn status_dot(color: u32) -> Div {
    div()
        .w(px(6.))
        .h(px(6.))
        .flex_none()
        .rounded_full()
        .bg(rgb(color))
}
