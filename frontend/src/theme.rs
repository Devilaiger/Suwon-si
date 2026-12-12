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
    #[default]
    Dark,
    Midnight,
    HighContrast,
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccentColor {
    #[default]
    Violet,
    Indigo,
    Blue,
    Emerald,
    Rose,
    Amber,
}

impl AccentColor {
    pub const ALL: [AccentColor; 6] = [
        AccentColor::Violet,
        AccentColor::Indigo,
        AccentColor::Blue,
        AccentColor::Emerald,
        AccentColor::Rose,
        AccentColor::Amber,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Violet => "Violet",
            Self::Indigo => "Indigo",
            Self::Blue => "Blue",
            Self::Emerald => "Emerald",
            Self::Rose => "Rose",
            Self::Amber => "Amber",
        }
    }

    pub fn swatch_hex(&self) -> u32 {
        match self {
            Self::Violet => 0x6d5ce8,
            Self::Indigo => 0x4f46e5,
            Self::Blue => 0x2563eb,
            Self::Emerald => 0x059669,
            Self::Rose => 0xe11d48,
            Self::Amber => 0xd97706,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemePalette {
    #[default]
    MidnightViolet,
    GraphiteTeal,
    ArcticBlue,
    ObsidianAmber,
}

impl ThemePalette {
    pub const ALL: [ThemePalette; 4] = [
        ThemePalette::MidnightViolet,
        ThemePalette::GraphiteTeal,
        ThemePalette::ArcticBlue,
        ThemePalette::ObsidianAmber,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::MidnightViolet => "Midnight Violet",
            Self::GraphiteTeal => "Graphite Teal",
            Self::ArcticBlue => "Arctic Blue",
            Self::ObsidianAmber => "Obsidian Amber",
        }
    }

    pub fn personality(&self) -> &'static str {
        match self {
            Self::MidnightViolet => "Premium & sophisticated",
            Self::GraphiteTeal => "Calm & modern",
            Self::ArcticBlue => "Clean & technical",
            Self::ObsidianAmber => "Warm & distinctive",
        }
    }

    /// Returns `(main_bg, sidebar_bg, elevated_bg, primary_accent)` swatch colors.
    pub fn swatches(&self) -> (u32, u32, u32, u32) {
        match self {
            Self::MidnightViolet => (0x101016, 0x171720, 0x252536, 0x8B7CFF),
            Self::GraphiteTeal => (0x101617, 0x172022, 0x263436, 0x36C6B0),
            Self::ArcticBlue => (0x10141C, 0x171D29, 0x273347, 0x579BFF),
            Self::ObsidianAmber => (0x141311, 0x1C1A17, 0x302A22, 0xD9A441),
        }
    }

    pub fn default_accent(&self) -> AccentColor {
        match self {
            Self::MidnightViolet => AccentColor::Violet,
            Self::GraphiteTeal => AccentColor::Emerald,
            Self::ArcticBlue => AccentColor::Blue,
            Self::ObsidianAmber => AccentColor::Amber,
        }
    }
}

thread_local! {
    static THEME: std::cell::Cell<ResolvedTheme> = const { std::cell::Cell::new(ResolvedTheme::Light) };
    static ACCENT: std::cell::Cell<AccentColor> = const { std::cell::Cell::new(AccentColor::Violet) };
    static THEME_PALETTE: std::cell::Cell<ThemePalette> = const { std::cell::Cell::new(ThemePalette::MidnightViolet) };
}

pub fn resolved_theme() -> ResolvedTheme {
    THEME.with(|v| v.get())
}

pub fn current_accent() -> AccentColor {
    ACCENT.with(|v| v.get())
}

pub fn apply_accent(accent: AccentColor) {
    ACCENT.with(|v| v.set(accent));
}

pub fn current_theme_palette() -> ThemePalette {
    THEME_PALETTE.with(|v| v.get())
}

pub fn apply_theme_palette(palette: ThemePalette) {
    THEME_PALETTE.with(|v| v.set(palette));
}

#[inline]
fn dark_pal(mv: u32, gt: u32, ab: u32, oa: u32) -> u32 {
    match current_theme_palette() {
        ThemePalette::MidnightViolet => mv,
        ThemePalette::GraphiteTeal => gt,
        ThemePalette::ArcticBlue => ab,
        ThemePalette::ObsidianAmber => oa,
    }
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
// Surface Palette (Light · Dark [4 Palettes] · Midnight · HighContrast)
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn BG_CANVAS() -> u32 { palette(0xffffff, dark_pal(0x101016, 0x101617, 0x10141c, 0x141311), 0x0d0f14, 0x000000) }
#[allow(non_snake_case)]
pub fn BG_ELEVATED() -> u32 { palette(0xffffff, dark_pal(0x252536, 0x263436, 0x273347, 0x302a22), 0x1a1d26, 0x12131a) }
#[allow(non_snake_case)]
pub fn CHAT_USER_BUBBLE_BG() -> u32 { palette(0xf2f3f6, dark_pal(0x1d1d29, 0x1d292b, 0x1d2635, 0x25221d), 0x222633, 0x1a1c26) }
#[allow(non_snake_case)]
pub fn CHAT_USER_BUBBLE_RIM() -> u32 { palette(0x00000018, 0xffffff14, 0xffffff28, 0xffffff59) }
#[allow(non_snake_case)]
pub fn CHAT_ROW_HOVER() -> u32 { palette(0x00000005, 0xffffff06, 0xffffff09, 0xffffff12) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_BG() -> u32 { palette(0xf1f3f5, dark_pal(0x171720, 0x172022, 0x171d29, 0x1c1a17), 0x161922, 0x0e1017) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_BORDER() -> u32 { palette(0xd5dae2, dark_pal(0x252531, 0x253032, 0x252d3a, 0x2c2924), 0x2b3040, 0x6e738c) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_BG() -> u32 { palette(0xffffff, dark_pal(0x1d1d29, 0x1d292b, 0x1d2635, 0x25221d), 0x1f2330, 0x151722) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_BORDER() -> u32 { palette(0xcfd5df, dark_pal(0x2f2f3d, 0x2f3c3f, 0x2f394a, 0x37332d), 0x363b4d, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn COMPOSER_PILL_BG() -> u32 { palette(0xe5e7eb, dark_pal(0x252536, 0x263436, 0x273347, 0x302a22), 0x282d3b, 0x222534) }
#[allow(non_snake_case)]
pub fn COMPOSER_PILL_BORDER() -> u32 { palette(0xc6ccd6, dark_pal(0x37374b, 0x38494c, 0x38465d, 0x453e34), 0x3f465b, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_GLASS() -> u32 { palette(0xe5e7ebcc, dark_pal(0x16161fe6, 0x161f21e6, 0x161c28e6, 0x1b1916e6), 0x25293678, 0x181a24e6) }
#[allow(non_snake_case)]
pub fn COMPOSER_TRAY_RIM() -> u32 { palette(0x00000022, 0xffffff16, 0xffffff24, 0xffffff55) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_GLASS() -> u32 { palette(0xfffffff5, dark_pal(0x252534f2, 0x223033f2, 0x212c3ef2, 0x2a2620f2), 0x22263499, 0x10121af2) }
#[allow(non_snake_case)]
pub fn COMPOSER_CARD_RIM() -> u32 { palette(0x00000024, 0xffffff1c, 0xffffff2a, 0xffffff66) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_GLASS() -> u32 { palette(0x00000010, 0xffffff12, 0xffffff18, 0xffffff22) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_GLASS_HOVER() -> u32 { palette(0x0000001c, 0xffffff20, 0xffffff2c, 0xffffff38) }
#[allow(non_snake_case)]
pub fn COMPOSER_CIRCLE_RIM() -> u32 { palette(0x0000002c, 0xffffff24, 0xffffff38, 0xffffff78) }
#[allow(non_snake_case)]
pub fn COMPOSER_FOOTER_INK() -> u32 { palette(0x4e5663ff, dark_pal(0xa5a2b5ff, 0x9baeaaff, 0xa0adbfff, 0xb6aa97ff), 0xc8d0e0ff, 0xe8ebf4ff) }
#[allow(non_snake_case)]
pub fn BG_SIDEBAR_LEFT() -> u32 { palette(0xf6f7f8, dark_pal(0x171720, 0x172022, 0x171d29, 0x1c1a17), 0x12141b, 0x090a0f) }
#[allow(non_snake_case)]
pub fn BG_SIDEBAR_RIGHT() -> u32 { palette(0xf6f7f8, dark_pal(0x171720, 0x172022, 0x171d29, 0x1c1a17), 0x12141b, 0x090a0f) }
#[allow(non_snake_case)]
pub fn SIDEBAR_LEFT_GLASS() -> u32 { palette(0xf6f7f8eb, dark_pal(0x161722eb, 0x162022eb, 0x161c28eb, 0x1b1916eb), 0x12141beb, 0x090a0ff4) }
#[allow(non_snake_case)]
pub fn SIDEBAR_RIGHT_GLASS() -> u32 { palette(0xf6f7f8eb, dark_pal(0x161722eb, 0x162022eb, 0x161c28eb, 0x1b1916eb), 0x12141beb, 0x090a0ff4) }
#[allow(non_snake_case)]
pub fn SIDEBAR_SURFACE_SOFT() -> u32 { palette(0x00000008, 0xffffff0b, 0xffffff0e, 0xffffff18) }
#[allow(non_snake_case)]
pub fn SIDEBAR_SURFACE_HOVER() -> u32 { palette(0x00000012, 0xffffff14, 0xffffff19, 0xffffff28) }
#[allow(non_snake_case)]
pub fn SIDEBAR_GLASS_RIM() -> u32 { palette(0x00000016, 0xffffff14, 0xffffff16, 0xffffff32) }
#[allow(non_snake_case)]
pub fn SIDEBAR_SEPARATOR() -> u32 { palette(0x00000010, 0xffffff0e, 0xffffff12, 0xffffff24) }
#[allow(non_snake_case)]
pub fn DRAWER_BACKDROP() -> u32 { palette(0x0f172a40, 0x08090e80, 0x06070b88, 0x000000a6) }
#[allow(non_snake_case)]
pub fn BG_SUBTLE() -> u32 { palette(0xf3f4f6, dark_pal(0x21212f, 0x212f32, 0x222c3d, 0x2b2721), 0x262a36, 0x1d1f2a) }
#[allow(non_snake_case)]
pub fn BG_CARD_SUBTLE() -> u32 { palette(0xf9fafb, dark_pal(0x1d1d29, 0x1d292b, 0x1d2635, 0x25221d), 0x161922, 0x0f1017) }
#[allow(non_snake_case)]
pub fn BG_CALLOUT() -> u32 { palette(0xf8fafc, dark_pal(0x1d1d29, 0x1d292b, 0x1d2635, 0x25221d), 0x1c202b, 0x151722) }
#[allow(non_snake_case)]
pub fn BG_HOVER() -> u32 { palette(0xebedf0, dark_pal(0x29293b, 0x2b3b3e, 0x2b384d, 0x363026), 0x2f3444, 0x2a2d3d) }
#[allow(non_snake_case)]
pub fn BG_ROW_HOVER() -> u32 { palette(0xf1f3f5, dark_pal(0x1f1f2c, 0x202d30, 0x1f2838, 0x28241e), 0x222634, 0x1d202c) }
#[allow(non_snake_case)]
pub fn BG_ACTIVE_ROW() -> u32 { palette(0xece8fa, dark_pal(0x272442, 0x1a3837, 0x1c2f4b, 0x372c19), 0x2a2947, 0x2b2559) }
#[allow(non_snake_case)]
pub fn BG_SEARCH_MATCH() -> u32 { palette(0xfefce8, 0x54451e, 0x4d3d16, 0x6b5312) }
pub const BG_BACKDROP: u32 = 0x0f172a66;
#[allow(non_snake_case)]
pub fn BG_TOAST(is_err: bool) -> u32 {
    if is_err { palette(0x991b1b, 0x5c1922, 0x5c1419, 0x7f1d1d) }
    else { palette(0x1e2028, dark_pal(0x252536, 0x263436, 0x273347, 0x302a22), 0x232734, 0x1d202b) }
}
#[allow(non_snake_case)]
pub fn BORDER_TOAST(is_err: bool) -> u32 {
    if is_err { palette(0xfca5a5, 0xf27885, 0xf87171, 0xfecaca) }
    else { palette(0x383b4a, dark_pal(0x3c3c4e, 0x3c4c50, 0x3c495e, 0x464139), 0x5b627a, 0xb4b8d0) }
}
#[allow(non_snake_case)]
pub fn INK_TOAST(is_err: bool) -> u32 {
    if is_err { 0xfff5f5 } else { 0xf8fafc }
}

// -----------------------------------------------------------------------------
// Border Palette (rgba(255,255,255,0.07)-calibrated subtle hairlines)
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn BORDER_HAIRLINE() -> u32 { palette(0xe6e8ee, dark_pal(0x252531, 0x253032, 0x252d3a, 0x2c2924), 0x242836, 0x4b4f63) }
/// Subtle 1px low-opacity panel boundary divider (`rgba(255,255,255,0.07)` on dark themes).
#[allow(non_snake_case)]
pub fn PANEL_HAIRLINE() -> u32 { palette(0x00000014, 0xffffff12, 0xffffff14, 0xffffff2e) }
#[allow(non_snake_case)]
pub fn BORDER_SUBTLE() -> u32 { palette(0xd8dde6, dark_pal(0x2f2f3d, 0x2f3c3f, 0x2f394a, 0x37332d), 0x33384a, 0x6e738c) }
#[allow(non_snake_case)]
pub fn BORDER_DEFAULT() -> u32 { palette(0xc8ceda, dark_pal(0x3c3c4e, 0x3c4c50, 0x3c495e, 0x464139), 0x43495e, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn BORDER_CALLOUT() -> u32 { palette(0xe2e8f0, dark_pal(0x35334a, 0x2e4547, 0x314159, 0x433b2c), 0x3c415c, 0x8b91ad) }
#[allow(non_snake_case)]
pub fn BORDER_STRONG() -> u32 { palette(0x9aa3b2, dark_pal(0x52526b, 0x526569, 0x52627a, 0x61594d), 0x636a85, 0xb5bbd4) }

// -----------------------------------------------------------------------------
// Typography & Ink Colors
// -----------------------------------------------------------------------------
#[allow(non_snake_case)]
pub fn INK_PRIMARY() -> u32 { palette(0x111827, dark_pal(0xf5f3ff, 0xf1faf8, 0xf2f7ff, 0xf9f5ec), 0xf8fafc, 0xffffff) }
#[allow(non_snake_case)]
pub fn INK_BODY() -> u32 { palette(0x1f2937, dark_pal(0xe6e4f2, 0xe0ecea, 0xe1e9f5, 0xede6d8), 0xe5e9f2, 0xf3f4f8) }
#[allow(non_snake_case)]
pub fn INK_SECONDARY() -> u32 { palette(0x374151, dark_pal(0xc8c5d9, 0xc2d1cf, 0xc3cee0, 0xd4c9b8), 0xcad0df, 0xe2e6f0) }
#[allow(non_snake_case)]
pub fn INK_MUTED() -> u32 { palette(0x4b5563, dark_pal(0xa5a2b5, 0x9baeaa, 0xa0adbf, 0xb6aa97), 0xb4bccf, 0xd4d8e4) }
#[allow(non_snake_case)]
pub fn INK_SUBTLE() -> u32 { palette(0x555d69, dark_pal(0x9a97ab, 0x90a39f, 0x94a1b5, 0xaa9e8c), 0xa8b0c4, 0xcad0de) }

// -----------------------------------------------------------------------------
// Dynamic Primary Accent & Semantic Tones
// -----------------------------------------------------------------------------
#[inline]
fn accent_palette(
    violet: (u32, u32, u32, u32),
    indigo: (u32, u32, u32, u32),
    blue: (u32, u32, u32, u32),
    emerald: (u32, u32, u32, u32),
    rose: (u32, u32, u32, u32),
    amber: (u32, u32, u32, u32),
) -> u32 {
    let (l, d, m, c) = match current_accent() {
        AccentColor::Violet => violet,
        AccentColor::Indigo => indigo,
        AccentColor::Blue => blue,
        AccentColor::Emerald => emerald,
        AccentColor::Rose => rose,
        AccentColor::Amber => amber,
    };
    palette(l, d, m, c)
}

#[allow(non_snake_case)]
pub fn ACCENT_PRIMARY() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0x8B7CFF, 0x36C6B0, 0x579BFF, 0xD9A441);
    }
    accent_palette(
        (0x514691, 0x8B7CFF, 0x6357b0, 0x6d5ce8),
        (0x4338ca, 0x4f46e5, 0x4f46e5, 0x4f46e5),
        (0x1d4ed8, 0x579BFF, 0x2563eb, 0x2563eb),
        (0x047857, 0x36C6B0, 0x057a55, 0x047857),
        (0xbe123c, 0xf27885, 0xc81e4a, 0xc81e4a),
        (0xb45309, 0xD9A441, 0xb45309, 0xa14907),
    )
}
#[allow(non_snake_case)]
pub fn ACCENT_PRIMARY_HOVER() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0xB19AFF, 0x68DCCB, 0x78B8FF, 0xF0C36C);
    }
    accent_palette(
        (0x423575, 0xB19AFF, 0x7467c4, 0x8070f5),
        (0x3730a3, 0x6366f1, 0x6366f1, 0x6366f1),
        (0x1e40af, 0x78B8FF, 0x3b82f6, 0x3b82f6),
        (0x065f46, 0x68DCCB, 0x059669, 0x059669),
        (0x9f1239, 0xf79aa4, 0xe11d48, 0xe11d48),
        (0x92400e, 0xF0C36C, 0xd97706, 0xb45309),
    )
}
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_BG() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0x23203d, 0x173332, 0x1a2b45, 0x332815);
    }
    accent_palette(
        (0xf2effb, 0x23203d, 0x2b2944, 0x322b5e),
        (0xeef2ff, 0x232544, 0x232544, 0x25285c),
        (0xeff6ff, 0x1a2b45, 0x1b2b47, 0x183059),
        (0xecfdf5, 0x173332, 0x18342b, 0x133b2c),
        (0xfff1f2, 0x3b1f27, 0x3b1e27, 0x4a1926),
        (0xfffbeb, 0x332815, 0x382c15, 0x42320e),
    )
}
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_BORDER() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0x574d9e, 0x2c7a70, 0x3a69b0, 0x876729);
    }
    accent_palette(
        (0xbcb0e2, 0x574d9e, 0x7a6bb5, 0xa799e8),
        (0xa5b4fc, 0x5b63a8, 0x656ec4, 0x949cf5),
        (0x93c5fd, 0x3a69b0, 0x4777b8, 0x7ab2fa),
        (0x6ee7b7, 0x2c7a70, 0x3b856b, 0x5ccfa6),
        (0xfda4af, 0x8f4358, 0x9c485f, 0xe07592),
        (0xfcd34d, 0x876729, 0x8f7232, 0xd1a345),
    )
}
#[allow(non_snake_case)]
pub fn ACCENT_INK() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0xC4B5FD, 0xA1F0E2, 0xA8D6FF, 0xFFE0A0);
    }
    accent_palette(
        (0x4c327d, 0xC4B5FD, 0xddd4ff, 0xede8ff),
        (0x3730a3, 0xc7d2fe, 0xd4dcff, 0xe8ecff),
        (0x1e40af, 0xA8D6FF, 0xcce2ff, 0xe3efff),
        (0x065f46, 0xA1F0E2, 0xb8f7db, 0xd4fce9),
        (0x9f1239, 0xfecdd3, 0xffd6db, 0xffe8eb),
        (0x92400e, 0xFFE0A0, 0xfeea9f, 0xfff3c4),
    )
}
#[allow(non_snake_case)]
pub fn ACCENT_SOFT_TEXT() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark && current_accent() == current_theme_palette().default_accent() {
        return dark_pal(0xebe5ff, 0xd6faf3, 0xdcedff, 0xfff1d0);
    }
    accent_palette(
        (0x432b6f, 0xebe5ff, 0xe9e3ff, 0xf5f2ff),
        (0x312e81, 0xe0e7ff, 0xe8edff, 0xf3f5ff),
        (0x1e3a8a, 0xdcedff, 0xe3eeff, 0xf0f6ff),
        (0x064e3b, 0xd6faf3, 0xdcfce7, 0xecfdf5),
        (0x881337, 0xffe4e6, 0xffeaec, 0xfff1f2),
        (0x78350f, 0xfff1d0, 0xfef6d4, 0xfffbeb),
    )
}

#[allow(non_snake_case)]
pub fn ACCENT_ON_PRIMARY() -> u32 {
    let bg = ACCENT_PRIMARY();
    if contrast_ratio(0xffffff, bg) >= contrast_ratio(0x101016, bg) {
        0xffffff
    } else {
        0x101016
    }
}

pub const STATUS_READY_DOT: u32 = 0x39D6A0;
#[allow(non_snake_case)]
pub fn STATUS_READY_DOT_COLOR() -> u32 {
    palette(0x10b981, dark_pal(0x39D6A0, 0x52D6A5, 0x40D6A0, 0x63C995), 0x39D6A0, 0x52D6A5)
}
#[allow(non_snake_case)]
pub fn STATUS_WARN_DOT_COLOR() -> u32 {
    palette(0xd97706, dark_pal(0xF0B85B, 0xEAB65B, 0xF1BB62, 0xE9B75D), 0xF0B85B, 0xFFE082)
}
#[allow(non_snake_case)]
pub fn STATUS_DANGER_DOT_COLOR() -> u32 {
    palette(0xdc2626, dark_pal(0xF27885, 0xF27885, 0xF27B86, 0xE87979), 0xF27885, 0xFF94A0)
}
#[allow(non_snake_case)]
pub fn STATUS_READY_BG() -> u32 { palette(0xecfdf5, dark_pal(0x17322a, 0x18342e, 0x16312c, 0x1d3025), 0x193529, 0x143d29) }
#[allow(non_snake_case)]
pub fn STATUS_READY_BORDER() -> u32 { palette(0x86efac, dark_pal(0x2a6953, 0x2e7561, 0x2b6b57, 0x3a6b4d), 0x3a7354, 0x5ec98f) }
#[allow(non_snake_case)]
pub fn STATUS_READY_INK() -> u32 { palette(0x146c32, dark_pal(0x7fe6c0, 0x8be8c5, 0x84e6c1, 0x95deb8), 0x99ebb7, 0xb8f7cf) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_BG() -> u32 { palette(0xeff6ff, dark_pal(0x1b2b44, 0x18303b, 0x1a2d47, 0x262936), 0x1a2d45, 0x153052) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_BORDER() -> u32 { palette(0x93c5fd, dark_pal(0x365b8f, 0x2d6475, 0x3b6da8, 0x4e5b78), 0x3c628c, 0x6ba6f5) }
#[allow(non_snake_case)]
pub fn STATUS_INFO_INK() -> u32 { palette(0x1e40af, dark_pal(0x9bc7ff, 0x92dce8, 0xa8d6ff, 0xb8cbff), 0xb3d7ff, 0xd1e7ff) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_BG() -> u32 { palette(0xfffbeb, dark_pal(0x332818, 0x322918, 0x332a19, 0x362a17), 0x3b2f16, 0x45350f) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_BORDER() -> u32 { palette(0xfcd34d, dark_pal(0x785d30, 0x755d30, 0x7a6032, 0x7d6131), 0x856d34, 0xcfa442) }
#[allow(non_snake_case)]
pub fn STATUS_WARN_INK() -> u32 { palette(0x854d0e, dark_pal(0xf7cd83, 0xf2ca80, 0xf7cf88, 0xf2c97e), 0xf7da97, 0xffe9ad) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_BG() -> u32 { palette(0xfef2f2, dark_pal(0x371d23, 0x361f25, 0x371f27, 0x382020), 0x3d2226, 0x4d1c22) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_BORDER() -> u32 { palette(0xfca5a5, dark_pal(0x7a3d48, 0x7a3f4a, 0x7d404b, 0x7a4242), 0x854349, 0xd66b75) }
#[allow(non_snake_case)]
pub fn STATUS_DANGER_INK() -> u32 { palette(0xb91c1c, dark_pal(0xffaab4, 0xffaab4, 0xffadb7, 0xffadad), 0xffbec2, 0xffd6d8) }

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
pub const LEFT_SIDEBAR_RAIL_WIDTH: f32 = 58.0;
pub const LEFT_SIDEBAR_COMPACT: f32 = 200.0;
pub const RIGHT_SIDEBAR_WIDTH: f32 = 300.0;
pub const RIGHT_SIDEBAR_COMPACT: f32 = 250.0;
pub const HEADER_HEIGHT: f32 = 60.0;
pub const CONVERSATION_MAX_WIDTH: f32 = 760.0;

pub const POPUP_ANIM_MS: u64 = 130;
pub const MSG_ANIM_MS: u64 = 160;
pub const THINKING_PULSE_MS: u64 = 950;
pub const SIDEBAR_SLIDE_MS: u64 = 300;
pub const SECTION_EXPAND_MS: u64 = 240;

/// Evaluates normalized cubic-bezier easing (`x1, y1, x2, y2`) at progress `t` in `[0.0, 1.0]`.
pub fn cubic_bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let sample_x = |u: f32| ((ax * u + bx) * u + cx) * u;
    let slope_x = |u: f32| (3.0 * ax * u + 2.0 * bx) * u + cx;

    let mut u = x;
    for _ in 0..5 {
        let err = sample_x(u) - x;
        if err.abs() < 1e-5 {
            break;
        }
        let d = slope_x(u);
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - err / d).clamp(0.0, 1.0);
    }
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    if (sample_x(u) - x).abs() > 1e-4 {
        u = x;
        for _ in 0..10 {
            let sx = sample_x(u);
            if sx < x {
                lo = u;
            } else {
                hi = u;
            }
            u = 0.5 * (lo + hi);
        }
    }
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    (((ay * u + by) * u + cy) * u).clamp(0.0, 1.0)
}

/// Decelerated smooth easing curve (`cubic-bezier(0.22, 1.0, 0.36, 1.0)`) with zero bounce.
pub fn sidebar_smooth_ease(t: f32) -> f32 {
    cubic_bezier_ease(0.22, 1.0, 0.36, 1.0, t)
}

/// Soft directional panel shadow separating frosted sidebars from the chat canvas without floating-card look.
pub fn sidebar_edge_shadow(from_left: bool) -> Vec<BoxShadow> {
    let dir = if from_left { 6.0 } else { -6.0 };
    let (primary_alpha, ambient_alpha) = if is_dark() { (0.34, 0.16) } else { (0.08, 0.04) };
    vec![
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, primary_alpha),
            offset: point(px(dir), px(0.0)),
            blur_radius: px(20.0),
            spread_radius: px(-2.0),
        },
        BoxShadow {
            color: hsla(0.0, 0.0, 0.0, ambient_alpha),
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(10.0),
            spread_radius: px(0.0),
        },
    ]
}

/// Subtle reveal animation for newly expanded sidebar sections.
pub fn with_section_reveal<T, E: IntoElement + 'static>(
    el: T,
    anim_id: &'static str,
    gen: u64,
    reduced_motion: bool,
    map_child: impl FnOnce(T) -> E,
) -> AnyElement {
    let built = map_child(el);
    if reduced_motion {
        built.into_any_element()
    } else {
        div()
            .overflow_hidden()
            .child(built)
            .with_animation(
                (anim_id, gen),
                Animation::new(Duration::from_millis(SECTION_EXPAND_MS)).with_easing(sidebar_smooth_ease),
                |node, d| node.mt(px((1.0 - d) * -4.0)).opacity(0.25 + 0.75 * d),
            )
            .into_any_element()
    }
}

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
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_lg()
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
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_lg()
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
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_lg()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(rgb(INK_SECONDARY()))
                    .hover(|s| s.bg(rgb(WINDOW_CLOSE_HOVER_BG)).text_color(rgb(WINDOW_CLOSE_HOVER_FG)))
                    .child(crate::icons::control_icon("close").size(px(12.0)).text_color(rgb(INK_SECONDARY()))),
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

/// Returns whether left/right sidebars can dock inline cleanly at `width` without cramping chat.
pub fn can_dock_sidebars(width: f32, left_will_dock: bool, lw: f32, rw: f32) -> (bool, bool) {
    let dock_left = width <= 1.0 || width >= CONVERSATION_MIN_WIDTH + lw + 6.0;
    let left_used = if left_will_dock && dock_left { lw + 6.0 } else { 0.0 };
    let dock_right = width <= 1.0 || width >= CONVERSATION_MIN_WIDTH + left_used + rw + 6.0;
    (dock_left, dock_right)
}
