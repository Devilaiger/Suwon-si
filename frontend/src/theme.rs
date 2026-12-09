//! Shared visual design system tokens and small reusable GPUI styling helpers.
//! Grounded on neutral light surfaces, crisp typography hierarchy, restrained provider accents,
//! and a unified violet primary accent.

use gpui::{prelude::*, *};
use std::time::Duration;

// -----------------------------------------------------------------------------
// Surface Palette
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResolvedTheme {
    #[default]
    Light,
    Dark,
    Midnight,
    HighContrast,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Appearance {
    Light,
    Dark,
    Midnight,
    HighContrast,
    #[default]
    System,
}

thread_local! { static THEME: std::cell::Cell<ResolvedTheme> = const { std::cell::Cell::new(ResolvedTheme::Light) }; }

pub fn resolved_theme() -> ResolvedTheme {
    THEME.with(|v| v.get())
}

pub fn is_dark() -> bool {
    !matches!(resolved_theme(), ResolvedTheme::Light)
}

pub fn apply_appearance(mode: Appearance, system: WindowAppearance) {
    let resolved = match mode {
        Appearance::Light => ResolvedTheme::Light,
        Appearance::Dark => ResolvedTheme::Dark,
        Appearance::Midnight => ResolvedTheme::Midnight,
        Appearance::HighContrast => ResolvedTheme::HighContrast,
        Appearance::System => {
            if matches!(system, WindowAppearance::Dark | WindowAppearance::VibrantDark) {
                ResolvedTheme::Dark
            } else {
                ResolvedTheme::Light
            }
        }
    };
    THEME.with(|v| v.set(resolved));
}

#[inline]
fn palette(light: u32, dark: u32, midnight: u32, contrast: u32) -> u32 {
    match resolved_theme() {
        ResolvedTheme::Light => light,
        ResolvedTheme::Dark => dark,
        ResolvedTheme::Midnight => midnight,
        ResolvedTheme::HighContrast => contrast,
    }
}

/// Computes WCAG 2.1 contrast ratio (`1.0`..=`21.0`) between two 0xRRGGBB colors.
pub fn contrast_ratio(fg: u32, bg: u32) -> f32 {
    fn chan(byte: u32) -> f32 {
        let s = (byte & 0xff) as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }
    fn lum(hex: u32) -> f32 {
        0.2126 * chan(hex >> 16) + 0.7152 * chan(hex >> 8) + 0.0722 * chan(hex)
    }
    let l1 = lum(fg);
    let l2 = lum(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

// -----------------------------------------------------------------------------
// Surface Palette (Light · Dark · Midnight · HighContrast)
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn BG_CANVAS() -> u32 { palette(0xffffff, 0x19191e, 0x0d0f14, 0x000000) }
#[allow(non_snake_case)]
pub fn BG_ELEVATED() -> u32 { palette(0xffffff, 0x303036, 0x1a1d26, 0x12131a) }
#[allow(non_snake_case)]
pub fn CHAT_USER_BUBBLE_BG() -> u32 { palette(0xf2f3f6, 0x2c2c33, 0x222633, 0x1a1c26) }
#[allow(non_snake_case)]
pub fn CHAT_USER_BUBBLE_RIM() -> u32 { palette(0x00000018, 0xffffff1c, 0xffffff28, 0xffffff59) }
#[allow(non_snake_case)]
pub fn CHAT_ROW_HOVER() -> u32 { palette(0x00000005, 0xffffff07, 0xffffff09, 0xffffff12) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_BG() -> u32 { palette(0xf1f3f5, 0x26262c, 0x161922, 0x0e1017) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_BORDER() -> u32 { palette(0xd5dae2, 0x35353d, 0x2b3040, 0x6e738c) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_BG() -> u32 { palette(0xffffff, 0x33333a, 0x1f2330, 0x151722) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_BORDER() -> u32 { palette(0xcfd5df, 0x42424b, 0x363b4d, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn COMPOSER_PILL_BG() -> u32 { palette(0xe5e7eb, 0x373740, 0x282d3b, 0x222534) }
#[allow(non_snake_case)]
pub fn COMPOSER_PILL_BORDER() -> u32 { palette(0xc6ccd6, 0x4b4b56, 0x3f465b, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_GLASS() -> u32 { palette(0xe5e7ebcc, 0x3b3b4252, 0x25293678, 0x181a24e6) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_RIM() -> u32 { palette(0x00000022, 0xffffff18, 0xffffff24, 0xffffff55) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_GLASS() -> u32 { palette(0xfffffff5, 0x4b4b545a, 0x22263499, 0x10121af2) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_RIM() -> u32 { palette(0x00000024, 0xffffff20, 0xffffff2a, 0xffffff66) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_GLASS() -> u32 { palette(0x00000010, 0xffffff14, 0xffffff18, 0xffffff22) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_GLASS_HOVER() -> u32 { palette(0x0000001c, 0xffffff24, 0xffffff2c, 0xffffff38) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_RIM() -> u32 { palette(0x0000002c, 0xffffff2c, 0xffffff38, 0xffffff78) }
#[allow(non_snake_case)]
pub fn COMPOSER_FOOTER_INK() -> u32 { palette(0x4e5663ff, 0xffffff9a, 0xc8d0e0ff, 0xe8ebf4ff) }
#[allow(non_snake_case)]
pub fn BG_SIDEBAR_LEFT() -> u32 { palette(0xf6f7f8, 0x202025, 0x12141b, 0x090a0f) }
#[allow(non_snake_case)]
pub fn BG_SIDEBAR_RIGHT() -> u32 { palette(0xf6f7f8, 0x202025, 0x12141b, 0x090a0f) }
#[allow(non_snake_case)]
pub fn BG_SUBTLE() -> u32 { palette(0xf3f4f6, 0x38383f, 0x262a36, 0x1d1f2a) }
#[allow(non_snake_case)]
pub fn BG_CARD_SUBTLE() -> u32 { palette(0xf9fafb, 0x28282f, 0x161922, 0x0f1017) }
#[allow(non_snake_case)]
pub fn BG_CALLOUT() -> u32 { palette(0xf8fafc, 0x303039, 0x1c202b, 0x151722) }
#[allow(non_snake_case)]
pub fn BG_HOVER() -> u32 { palette(0xebedf0, 0x44444f, 0x2f3444, 0x2a2d3d) }
#[allow(non_snake_case)]
pub fn BG_ROW_HOVER() -> u32 { palette(0xf1f3f5, 0x34343d, 0x222634, 0x1d202c) }
#[allow(non_snake_case)]
pub fn BG_ACTIVE_ROW() -> u32 { palette(0xece8fa, 0x383451, 0x2a2947, 0x2b2559) }
#[allow(non_snake_case)]
pub fn BG_SEARCH_MATCH() -> u32 { palette(0xfefce8, 0x54451e, 0x4d3d16, 0x6b5312) }
pub const BG_BACKDROP: u32 = 0x0f172a66;
#[allow(non_snake_case)]
pub fn BG_TOAST(is_err: bool) -> u32 {
    if is_err { palette(0x991b1b, 0x64191e, 0x5c1419, 0x7f1d1d) }
    else { palette(0x1e2028, 0x2c2d38, 0x232734, 0x1d202b) }
}
#[allow(non_snake_case)]
pub fn BORDER_TOAST(is_err: bool) -> u32 {
    if is_err { palette(0xfca5a5, 0xf87171, 0xf87171, 0xfecaca) }
    else { palette(0x383b4a, 0x63667d, 0x5b627a, 0xb4b8d0) }
}
#[allow(non_snake_case)]
pub fn INK_TOAST(is_err: bool) -> u32 {
    if is_err { 0xfff5f5 } else { 0xf8fafc }
}

// -----------------------------------------------------------------------------
// Border Palette
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn BORDER_HAIRLINE() -> u32 { palette(0xe6e8ee, 0x33333c, 0x242836, 0x4b4f63) }
#[allow(non_snake_case)]
pub fn BORDER_SUBTLE() -> u32 { palette(0xd8dde6, 0x454552, 0x33384a, 0x6e738c) }
#[allow(non_snake_case)]
pub fn BORDER_DEFAULT() -> u32 { palette(0xc8ceda, 0x565666, 0x43495e, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn BORDER_CALLOUT() -> u32 { palette(0xe2e8f0, 0x514d67, 0x3c415c, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn BORDER_STRONG() -> u32 { palette(0x9aa3b2, 0x7a798c, 0x636a85, 0xb5bbd4) }

// -----------------------------------------------------------------------------
// Typography & Ink Colors
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn INK_PRIMARY() -> u32 { palette(0x111827, 0xf5f4fa, 0xf8fafc, 0xffffff) }
#[allow(non_snake_case)]
pub fn INK_BODY() -> u32 { palette(0x1f2937, 0xe3e2eb, 0xe5e9f2, 0xf3f4f8) }
#[allow(non_snake_case)]
pub fn INK_SECONDARY() -> u32 { palette(0x374151, 0xc8c6d6, 0xcad0df, 0xe2e6f0) }
#[allow(non_snake_case)]
pub fn INK_MUTED() -> u32 { palette(0x4b5563, 0xb5b3c2, 0xb4bccf, 0xd4d8e4) }
#[allow(non_snake_case)]
pub fn INK_SUBTLE() -> u32 { palette(0x555d69, 0xa8a6b8, 0xa8b0c4, 0xcad0de) }

// -----------------------------------------------------------------------------
// Restrained Primary Accent (Violet) & Semantic Tones
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn ACCENT_PRIMARY() -> u32 { palette(0x514691, 0x514691, 0x6357b0, 0x6d5ce8) }
#[allow(non_snake_case)]
pub fn ACCENT_PRIMARY_HOVER() -> u32 { palette(0x423575, 0x6153a8, 0x7467c4, 0x8070f5) }
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_BG() -> u32 { palette(0xf2effb, 0x353045, 0x2b2944, 0x322b5e) }
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_BORDER() -> u32 { palette(0xbcb0e2, 0x736497, 0x7a6bb5, 0xa799e8) }
#[allow(non_snake_case)]
pub fn ACCENT_INK() -> u32 { palette(0x4c327d, 0xd2c6ff, 0xddd4ff, 0xede8ff) }
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_TEXT() -> u32 { palette(0x432b6f, 0xe1d8ff, 0xe9e3ff, 0xf5f2ff) }

pub const STATUS_READY_DOT: u32 = 0x10b981;
#[allow(non_snake_case)]
pub fn STATUS_READY_BG() -> u32 { palette(0xecfdf5, 0x203d2d, 0x193529, 0x143d29) }
#[allow(non_snake_case)]
pub fn STATUS_READY_BORDER() -> u32 { palette(0x86efac, 0x3d7151, 0x3a7354, 0x5ec98f) }
#[allow(non_snake_case)]
pub fn STATUS_READY_INK() -> u32 { palette(0x146c32, 0x8ee2ad, 0x99ebb7, 0xb8f7cf) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_BG() -> u32 { palette(0xeff6ff, 0x21354b, 0x1a2d45, 0x153052) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_BORDER() -> u32 { palette(0x93c5fd, 0x3b5c80, 0x3c628c, 0x6ba6f5) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_INK() -> u32 { palette(0x1e40af, 0xa8d0ff, 0xb3d7ff, 0xd1e7ff) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_BG() -> u32 { palette(0xfffbeb, 0x44371d, 0x3b2f16, 0x45350f) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_BORDER() -> u32 { palette(0xfcd34d, 0x7b6634, 0x856d34, 0xcfa442) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_INK() -> u32 { palette(0x854d0e, 0xf3d38c, 0xf7da97, 0xffe9ad) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_BG() -> u32 { palette(0xfef2f2, 0x442a2c, 0x3d2226, 0x4d1c22) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_BORDER() -> u32 { palette(0xfca5a5, 0x784247, 0x854349, 0xd66b75) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_INK() -> u32 { palette(0xb91c1c, 0xffb2b5, 0xffbec2, 0xffd6d8) }

pub const WINDOW_CLOSE_HOVER_BG: u32 = 0xc42b1c;
pub const WINDOW_CLOSE_HOVER_FG: u32 = 0xffffff;

// Math & code surface tokens
#[allow(non_snake_case)]
pub fn MATH_BG() -> u32 { palette(0xf5f7fa, 0x303039, 0x1e2230, 0x161824) }
#[allow(non_snake_case)]
pub fn MATH_BORDER() -> u32 { palette(0xe2e8f0, 0x514d67, 0x3c415c, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn MATH_INK() -> u32 { palette(0x1e293b, 0xe3e2eb, 0xe5e9f2, 0xffffff) }
pub const CODE_BG: u32 = 0x0f172a;
pub const CODE_HEADER_BG: u32 = 0x1e293b;
pub const CODE_BORDER: u32 = 0x1e293b;
pub const CODE_TEXT: u32 = 0xe2e8f0;
pub const CODE_MUTED: u32 = 0x94a3b8;
pub const CODE_COMMENT: u32 = 0x64748b;
pub const CODE_KEYWORD: u32 = 0x7dd3fc;
pub const CODE_KEYVALUE: u32 = 0x86efac;
pub const CODE_HEADING: u32 = 0xfde68a;

// -----------------------------------------------------------------------------
// Layout Proportions & Motion Durations
// -----------------------------------------------------------------------------
pub const TOP_RESIZE_EDGE_PX: f32 = 4.0;
pub const LEFT_SIDEBAR_WIDTH: f32 = 240.0;
pub const LEFT_SIDEBAR_COMPACT: f32 = 200.0;
pub const RIGHT_SIDEBAR_WIDTH: f32 = 300.0;
pub const RIGHT_SIDEBAR_COMPACT: f32 = 250.0;
pub const HEADER_HEIGHT: f32 = 56.0;
pub const CONVERSATION_MAX_WIDTH: f32 = 760.0;

pub const POPUP_ANIM_MS: u64 = 130;
pub const MSG_ANIM_MS: u64 = 160;
pub const THINKING_PULSE_MS: u64 = 950;

pub fn modal_width(vp_w: f32, preferred: f32) -> f32 {
    if vp_w <= 1.0 {
        preferred
    } else {
        (vp_w - 32.0).max(280.0).min(preferred)
    }
}

pub fn modal_max_height(vp_h: f32, preferred: f32) -> f32 {
    if vp_h <= 1.0 {
        preferred
    } else {
        (vp_h - 40.0).max(300.0).min(preferred)
    }
}

pub fn platform_search_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K"
    } else {
        "Ctrl+K"
    }
}

/// Native Windows/Linux top-right caption buttons using GPUI `WindowControlArea` hitboxes
/// (`SW_MINIMIZE`, `SW_MAXIMIZE`/`SW_NORMAL` toggle, `WM_CLOSE`), inset below the top resize rim.
pub fn render_windows_caption_controls(is_maximized: bool) -> Div {
    #[cfg(target_os = "macos")]
    {
        let _ = is_maximized;
        return div();
    }
    #[cfg(not(target_os = "macos"))]
    {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_0p5()
            .flex_shrink_0()
            .child(
                div()
                    .id("btn-win-min")
                    .window_control_area(WindowControlArea::Min)
                    .w(px(32.0))
                    .h(px(30.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(BG_HOVER())))
                    .child(div().w(px(10.0)).h(px(1.5)).rounded_full().bg(rgb(INK_SECONDARY()))),
            )
            .child(
                div()
                    .id("btn-win-max")
                    .window_control_area(WindowControlArea::Max)
                    .w(px(32.0))
                    .h(px(30.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(BG_HOVER())))
                    .child(if is_maximized {
                        div()
                            .relative()
                            .size(px(10.0))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .right_0()
                                    .size(px(7.5))
                                    .border_1()
                                    .border_color(rgb(INK_SECONDARY()))
                                    .rounded(px(1.0)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .size(px(7.5))
                                    .bg(rgb(BG_SIDEBAR_RIGHT()))
                                    .border_1()
                                    .border_color(rgb(INK_SECONDARY()))
                                    .rounded(px(1.0)),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .size(px(9.0))
                            .border_1()
                            .border_color(rgb(INK_SECONDARY()))
                            .rounded(px(1.5))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .id("btn-win-close")
                    .window_control_area(WindowControlArea::Close)
                    .w(px(32.0))
                    .h(px(30.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(INK_SECONDARY()))
                    .hover(|s| s.bg(rgb(WINDOW_CLOSE_HOVER_BG)).text_color(rgb(WINDOW_CLOSE_HOVER_FG)))
                    .child("✕"),
            )
    }
}

/// Returns whether the user or environment requests reduced UI motion without unsafe platform FFI.
pub fn prefers_reduced_motion_default() -> bool {
    matches!(
        std::env::var("GLOBAL_CHAT_REDUCED_MOTION").ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes")
    )
}

/// Consistent uppercase muted section label used across sidebars and inspectors.
pub fn section_label(text: &str) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(INK_MUTED()))
        .child(text.to_string())
}

/// Restraint-styled neutral badge pill (compact height, crisp contrast, zero neon glow).
pub fn compact_badge(label: &str, bg_hex: u32, fg_hex: u32, border_hex: Option<u32>) -> Div {
    let d = div()
        .px_1p5()
        .py_0p5()
        .rounded_md()
        .bg(rgb(bg_hex))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(fg_hex))
        .flex_shrink_0();
    if let Some(bd) = border_hex {
        d.border_1().border_color(rgb(bd)).child(label.to_string())
    } else {
        d.child(label.to_string())
    }
}

/// Applies a fast, subtle vertical settle entrance when animations are enabled.
pub fn with_subtle_popup_entrance(
    el: Stateful<Div>,
    anim_id: impl Into<ElementId>,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        el.into_any_element()
    } else {
        el.with_animation(
            anim_id,
            Animation::new(Duration::from_millis(POPUP_ANIM_MS))
                .with_easing(|t| 1.0 - (1.0 - t).powi(3)),
            |node, delta| node.mt(px((1.0 - delta) * 4.0)).opacity(0.65 + 0.35 * delta),
        )
        .into_any_element()
    }
}

/// Monochrome vector-div smiley glyph that avoids color emoji font fallback on Windows.
pub fn monochrome_smiley_icon(color_hex: u32) -> Div {
    let fg = rgb(color_hex);
    div()
        .size(px(14.0))
        .rounded_full()
        .border_1()
        .border_color(fg)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(div().size(px(2.0)).rounded_full().bg(fg))
                .child(div().size(px(2.0)).rounded_full().bg(fg)),
        )
        .child(
            div()
                .w(px(6.0))
                .h(px(2.5))
                .border_b_1()
                .border_l_1()
                .border_r_1()
                .border_color(fg)
                .rounded_b_full(),
        )
}

pub const SPACING: [f32; 6] = [4., 8., 12., 16., 24., 32.];
pub const CONVERSATION_MIN_WIDTH: f32 = 360.;
pub const LEFT_MIN: f32 = 190.;
pub const LEFT_MAX: f32 = 340.;
pub const RIGHT_MIN: f32 = 240.;
pub const RIGHT_MAX: f32 = 420.;

/// Collapse secondary panels without changing the user's saved visibility/width.
pub fn visible_panels(width: f32, left: bool, right: bool, lw: f32, rw: f32) -> (bool, bool) {
    let right = right && width >= CONVERSATION_MIN_WIDTH + if left { lw + 6. } else { 0. } + rw + 6.;
    let left = left && width >= CONVERSATION_MIN_WIDTH + lw + 6.;
    (left, right)
}
