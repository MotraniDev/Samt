use std::path::PathBuf;

use rune::color::hex;
use rune::{Color, Family};

// Bundled OFL Arabic fonts (reused from src/Samt.App/Assets/Fonts — zero duplication).
// Large audio assets (~10.5 MB MP3s) are intentionally NOT embedded; see ADR 0004.
const FONT_CAIRO_AR_400: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-arabic-400.ttf");
const FONT_CAIRO_AR_600: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-arabic-600.ttf");
const FONT_CAIRO_AR_700: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-arabic-700.ttf");
const FONT_CAIRO_LAT_400: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-latin-400.ttf");
const FONT_CAIRO_LAT_600: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-latin-600.ttf");
const FONT_CAIRO_LAT_700: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Cairo/Cairo-latin-700.ttf");
const FONT_AMIRI_400: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Amiri/Amiri-Regular.ttf");
const FONT_AMIRI_700: &[u8] =
    include_bytes!("../../../../src/Samt.App/Assets/Fonts/Amiri/Amiri-Bold.ttf");
const FONT_NASKH_400: &[u8] = include_bytes!(
    "../../../../src/Samt.App/Assets/Fonts/NotoNaskhArabic/NotoNaskhArabic-Regular.ttf"
);
const FONT_NASKH_700: &[u8] = include_bytes!(
    "../../../../src/Samt.App/Assets/Fonts/NotoNaskhArabic/NotoNaskhArabic-Bold.ttf"
);

pub const SAMT_FONTS: &[&[u8]] = &[
    FONT_CAIRO_AR_400,
    FONT_CAIRO_AR_600,
    FONT_CAIRO_AR_700,
    FONT_CAIRO_LAT_400,
    FONT_CAIRO_LAT_600,
    FONT_CAIRO_LAT_700,
    FONT_AMIRI_400,
    FONT_AMIRI_700,
    FONT_NASKH_400,
    FONT_NASKH_700,
];

pub const UI_FAMILY: Family = Family::Named("Cairo");
pub const DISPLAY_FAMILY: Family = Family::Named("Amiri");
pub const NASKH_FAMILY: Family = Family::Named("Noto Naskh Arabic");
pub const NUMERIC_FAMILY: Family = Family::SystemMono;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePackage {
    NightMosque,
    SystemOmarchy,
}

impl ThemePackage {
    pub fn from_setting(setting: &str) -> Self {
        match setting.trim().to_ascii_lowercase().as_str() {
            "omarchy" | "system_omarchy" => {
                if cfg!(feature = "omarchy") && omarchy_present() {
                    Self::SystemOmarchy
                } else {
                    Self::NightMosque
                }
            }
            _ => Self::NightMosque,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub hero_top: Color,
    pub hero_mid: Color,
    pub hero_bottom: Color,
    pub surface: Color,
    pub surface_active: Color,
    pub gold: Color,
    pub gold_soft: Color,
    pub ivory: Color,
    pub ivory_muted: Color,
    pub hairline: Color,
    pub active_border: Color,
    pub badge_bg: Color,
    pub badge_fg: Color,
    pub danger: Color,
    pub label: &'static str,
}

fn c(s: &str) -> Color {
    hex(s).unwrap_or(Color::TRANSPARENT)
}

/// Detect whether Omarchy's live desktop theme directory exists on this host.
/// Non-Omarchy Linux desktops safely fall back to Night Mosque.
pub fn omarchy_present() -> bool {
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".config/omarchy/current/theme");
        if p.exists() {
            return true;
        }
    }
    PathBuf::from("/usr/share/omarchy/themes").exists()
}

pub fn night_mosque_palette() -> Palette {
    Palette {
        bg_top: c("#071525"),
        bg_bottom: c("#0B1F33"),
        hero_top: c("#0B1F33"),
        hero_mid: c("#14324F"),
        hero_bottom: c("#1F4D3A"),
        surface: c("#0D2135"),
        surface_active: c("#182B40"),
        gold: c("#C4A35A"),
        gold_soft: c("#E0C989"),
        ivory: c("#F4EFE4"),
        ivory_muted: c("#C9C2B3"),
        hairline: c("#E0C989").alpha(0.20),
        active_border: c("#C4A35A"),
        badge_bg: c("#C4A35A").alpha(0.16),
        badge_fg: c("#E0C989"),
        danger: c("#D96B52"),
        label: "Night Mosque",
    }
}

#[cfg(feature = "omarchy")]
pub fn omarchy_palette(t: &omarchy_rune::Theme) -> Palette {
    let bg = t.bg();
    let fg = t.fg();
    let accent = t.accent();
    Palette {
        bg_top: bg,
        bg_bottom: bg,
        hero_top: bg.mix(accent, 0.18).alpha(1.0),
        hero_mid: bg.mix(accent, 0.08).alpha(1.0),
        hero_bottom: bg.alpha(1.0),
        surface: bg.mix(fg, 0.05).alpha(1.0),
        surface_active: bg.mix(accent, 0.16).alpha(1.0),
        gold: accent,
        gold_soft: accent,
        ivory: fg,
        ivory_muted: t.dim(),
        hairline: fg.alpha(0.14),
        active_border: accent,
        badge_bg: accent.alpha(0.18),
        badge_fg: accent,
        danger: t.urgent(),
        label: "System (Omarchy)",
    }
}

#[cfg(feature = "omarchy")]
pub fn resolve_palette(pkg: ThemePackage, theme: &omarchy_rune::Theme) -> Palette {
    match pkg {
        ThemePackage::NightMosque => night_mosque_palette(),
        ThemePackage::SystemOmarchy => {
            if omarchy_present() {
                omarchy_palette(theme)
            } else {
                night_mosque_palette()
            }
        }
    }
}

#[cfg(not(feature = "omarchy"))]
pub fn resolve_palette(_pkg: ThemePackage) -> Palette {
    night_mosque_palette()
}

pub fn env_reduce_motion() -> bool {
    matches!(
        std::env::var("SAMT_REDUCE_MOTION").as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    )
}
