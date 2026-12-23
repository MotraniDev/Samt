use std::path::PathBuf;

use rune::color::hex;
#[cfg(any(test, feature = "omarchy"))]
use rune::color::{srgb_decode, srgb_encode};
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
    Light,
    Ramadan,
    Algeria,
    Morocco,
    SystemOmarchy,
}

impl ThemePackage {
    pub fn from_setting(setting: &str) -> Self {
        match setting.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "ramadan" => Self::Ramadan,
            "algeria" => Self::Algeria,
            "morocco" => Self::Morocco,
            "omarchy" | "system_omarchy" => {
                if cfg!(feature = "omarchy") && omarchy_present() {
                    Self::SystemOmarchy
                } else {
                    Self::NightMosque
                }
            }
            // Windows' "system" and "dark" land here too; the stored value is kept.
            _ => Self::NightMosque,
        }
    }

    /// The i18n key of the package's name.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::NightMosque => "settings.theme_night",
            Self::Light => "settings.theme_light",
            Self::Ramadan => "settings.theme_ramadan",
            Self::Algeria => "settings.theme_algeria",
            Self::Morocco => "settings.theme_morocco",
            Self::SystemOmarchy => "settings.theme_omarchy",
        }
    }

    /// The package's own colours. The desktop theme has none of its own, so
    /// Night Mosque stands in for it.
    fn fixed_palette(self) -> Palette {
        match self {
            Self::NightMosque | Self::SystemOmarchy => night_mosque_palette(),
            Self::Light => light_palette(),
            Self::Ramadan => ramadan_palette(),
            Self::Algeria => algeria_palette(),
            Self::Morocco => morocco_palette(),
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
    /// Text on a solid `danger` button.
    pub on_danger: Color,
    /// The countdown in the last ten minutes.
    pub urgent: Color,
    /// Opacity of the countdown on the dim beat of those minutes.
    pub urgent_dim: f32,
    /// Name and time of a prayer that has passed.
    pub passed_name: Color,
    pub passed_time: Color,
    /// The quietest line of the hero.
    pub faint: Color,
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
        on_danger: c("#F4EFE4"),
        urgent: c("#F29E4C"),
        urgent_dim: 0.6,
        passed_name: c("#F4EFE4").alpha(0.62),
        passed_time: c("#C4A35A").alpha(0.55),
        faint: c("#C9C2B3").alpha(0.85),
    }
}

// The four packages below keep the gold, background, green and surface of
// `ThemeService.cs`; every other tone is chosen so that text stays readable.

/// Dark text on pale blue and cream.
pub fn light_palette() -> Palette {
    let gold = c("#8B6914");
    let muted = c("#2F3945");
    Palette {
        // Lighter than the package background, so the gold app name reads.
        bg_top: c("#F0F4F9"),
        bg_bottom: c("#E8EEF5"),
        hero_top: c("#FBF9F3"),
        hero_mid: c("#EEF0E6"),
        // A tint of the package green #2A6B50: dark text is lost on the solid one.
        hero_bottom: c("#DCE5DA"),
        surface: c("#F7F4EC"),
        surface_active: c("#EFE8D5"),
        gold,
        // The package gold is too pale for small text off the cream surface.
        gold_soft: c("#6E5210"),
        ivory: c("#14202E"),
        ivory_muted: muted,
        hairline: c("#14202E").alpha(0.16),
        active_border: gold,
        badge_bg: c("#E2C982").alpha(0.26),
        badge_fg: c("#5C440C"),
        danger: c("#A62F1B"),
        on_danger: c("#FFFFFF"),
        urgent: c("#974600"),
        urgent_dim: 0.8,
        // Solid: a faded gold or ink would be unreadable on cream.
        passed_name: muted,
        passed_time: muted,
        faint: muted,
    }
}

/// What differs between the dark regional packages.
struct DarkTones {
    bg_top: &'static str,
    background: &'static str,
    hero_mid: &'static str,
    green: &'static str,
    surface: &'static str,
    surface_active: &'static str,
    gold: &'static str,
    gold_soft: &'static str,
    ivory: &'static str,
    ivory_muted: &'static str,
    /// Dim enough that a calendar cell washed with it still carries light text.
    badge: &'static str,
    badge_fg: &'static str,
    danger: &'static str,
    urgent: &'static str,
    passed_name_alpha: f32,
    passed_time_alpha: f32,
    faint_alpha: f32,
}

fn dark_palette(t: DarkTones) -> Palette {
    let gold = c(t.gold);
    let gold_soft = c(t.gold_soft);
    let ivory = c(t.ivory);
    let muted = c(t.ivory_muted);
    Palette {
        bg_top: c(t.bg_top),
        bg_bottom: c(t.background),
        hero_top: c(t.surface),
        hero_mid: c(t.hero_mid),
        hero_bottom: c(t.green),
        surface: c(t.surface),
        surface_active: c(t.surface_active),
        gold,
        gold_soft,
        ivory,
        ivory_muted: muted,
        hairline: gold_soft.alpha(0.20),
        active_border: gold,
        badge_bg: c(t.badge).alpha(0.40),
        badge_fg: c(t.badge_fg),
        danger: c(t.danger),
        on_danger: c(t.background),
        urgent: c(t.urgent),
        urgent_dim: 0.8,
        passed_name: ivory.alpha(t.passed_name_alpha),
        passed_time: gold.alpha(t.passed_time_alpha),
        faint: muted.alpha(t.faint_alpha),
    }
}

pub fn ramadan_palette() -> Palette {
    dark_palette(DarkTones {
        bg_top: "#150C1D",
        background: "#1A0F24",
        hero_mid: "#32223A",
        green: "#3D2A1F",
        surface: "#241833",
        surface_active: "#362844",
        gold: "#E5C276",
        gold_soft: "#F0D79E",
        ivory: "#F6F0E6",
        ivory_muted: "#D8CFDE",
        badge: "#6B5236",
        badge_fg: "#F0D79E",
        danger: "#EC8870",
        urgent: "#F7A552",
        passed_name_alpha: 0.62,
        passed_time_alpha: 0.62,
        faint_alpha: 0.85,
    })
}

pub fn algeria_palette() -> Palette {
    dark_palette(DarkTones {
        bg_top: "#071810",
        background: "#0A1F14",
        hero_mid: "#0A4427",
        green: "#006233",
        surface: "#0F2A1C",
        surface_active: "#1B3823",
        gold: "#D4AF37",
        gold_soft: "#EFD787",
        ivory: "#F6F2E8",
        // Light enough to read on the flag green of the hero.
        ivory_muted: "#D3DDD3",
        badge: "#6A5F1E",
        badge_fg: "#F9E8AE",
        danger: "#F0917A",
        urgent: "#FFBD75",
        passed_name_alpha: 0.65,
        passed_time_alpha: 0.76,
        faint_alpha: 0.92,
    })
}

pub fn morocco_palette() -> Palette {
    dark_palette(DarkTones {
        bg_top: "#140707",
        background: "#1A0A0A",
        hero_mid: "#591C09",
        green: "#8B2500",
        surface: "#2A1210",
        surface_active: "#3D2113",
        gold: "#C9A227",
        gold_soft: "#ECD07A",
        ivory: "#F7F0E6",
        ivory_muted: "#DDD0C4",
        badge: "#735617",
        badge_fg: "#EFD484",
        danger: "#FF8E78",
        urgent: "#FFBA70",
        passed_name_alpha: 0.65,
        passed_time_alpha: 0.76,
        faint_alpha: 0.90,
    })
}

#[cfg(feature = "omarchy")]
pub fn omarchy_palette(t: &omarchy_rune::Theme) -> Palette {
    desktop_palette(t.bg(), t.fg(), t.accent(), t.dim(), t.urgent())
}

/// The desktop theme's own colours as a palette.
#[cfg(feature = "omarchy")]
fn desktop_palette(bg: Color, fg: Color, accent: Color, dim: Color, danger: Color) -> Palette {
    let mut palette = Palette {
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
        ivory_muted: dim,
        hairline: fg.alpha(0.14),
        active_border: accent,
        badge_bg: accent.alpha(0.18),
        badge_fg: accent,
        danger,
        on_danger: fg,
        urgent: c("#F29E4C"),
        urgent_dim: 0.6,
        passed_name: fg.alpha(0.62),
        passed_time: accent.alpha(0.55),
        faint: dim.alpha(0.85),
    };
    // Dark desktops are drawn with their colours as they are.
    if bg.luminance() > fg.luminance() {
        readable_on_light(&mut palette);
    }
    palette
}

/// Light desktop themes often have a very pale dim colour, and the orange of the
/// final ten minutes was chosen for dark ones. Darkens the muted texts and that
/// countdown where they are under 4.5:1 and leaves the rest alone.
#[cfg(feature = "omarchy")]
fn readable_on_light(p: &mut Palette) {
    let hero = [p.hero_top, p.hero_mid, p.hero_bottom];
    let inner = over(p.bg_top.alpha(0.45), p.surface);
    let field = over(p.bg_top.alpha(0.65), p.surface);
    // The overlay and pop-up cards over the worst desktop behind them.
    let cards = hero.map(|h| over(h.alpha(0.95), Color::BLACK));
    // Solid and pale, so badges look the same and the calendar's stronger
    // wash of this colour on Ramadan days stays light.
    p.badge_bg = over(p.badge_bg, p.bg_top);
    let ramadan_cell = over(p.badge_bg.alpha(0.55), p.surface);
    let mut panels = vec![p.bg_top, p.surface, p.surface_active, inner, field];
    panels.extend(hero);
    panels.extend(cards);
    panels.push(over(p.badge_bg, p.surface));
    panels.push(ramadan_cell);
    // Calendar cells also carry the other date at 75%.
    let cells = [p.surface, p.surface_active, inner, ramadan_cell];
    let all =
        |text: Color, on: &[Color], floor: f32| on.iter().all(|&b| contrast(text, b) >= floor);

    p.ivory_muted = darken_until(p.ivory_muted, |t| {
        all(t, &panels, 4.5) && all(t.alpha(0.75), &cells, 4.5)
    });
    p.faint = darken_until(p.faint, |t| all(t, &hero, 4.5));
    p.passed_name = darken_until(p.passed_name, |t| all(t, &[p.surface], 4.5));
    p.passed_time = darken_until(p.passed_time, |t| all(t, &[p.surface], 4.5));
    // As on the Light theme, the dim beat stays strong enough to read.
    p.urgent_dim = 0.8;
    p.urgent = darken_until(p.urgent, |t| {
        all(t, &hero, 4.5) && all(t.alpha(0.8), &hero, 3.0)
    });
}

/// `text` as it is when it passes, else made solid and darkened until it does.
#[cfg(feature = "omarchy")]
fn darken_until(text: Color, passes: impl Fn(Color) -> bool) -> Color {
    if passes(text) {
        return text;
    }
    (0..=20u8)
        .map(|step| {
            text.alpha(1.0)
                .mix(Color::BLACK, f32::from(step) / 20.0)
                .alpha(1.0)
        })
        .find(|&t| passes(t))
        .unwrap_or(Color::BLACK)
}

/// `top` over an opaque `bottom`, blended in sRGB as the window draws it.
#[cfg(any(test, feature = "omarchy"))]
fn over(top: Color, bottom: Color) -> Color {
    let mix = |t: f32, b: f32| srgb_decode(srgb_encode(t) * top.a + srgb_encode(b) * (1.0 - top.a));
    Color {
        r: mix(top.r, bottom.r),
        g: mix(top.g, bottom.g),
        b: mix(top.b, bottom.b),
        a: 1.0,
    }
}

/// WCAG contrast of `text` on an opaque `background`.
#[cfg(any(test, feature = "omarchy"))]
fn contrast(text: Color, background: Color) -> f32 {
    let (a, b) = (over(text, background).luminance(), background.luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(feature = "omarchy")]
pub fn resolve_palette(pkg: ThemePackage, theme: &omarchy_rune::Theme) -> Palette {
    if pkg == ThemePackage::SystemOmarchy && omarchy_present() {
        omarchy_palette(theme)
    } else {
        pkg.fixed_palette()
    }
}

#[cfg(not(feature = "omarchy"))]
pub fn resolve_palette(pkg: ThemePackage) -> Palette {
    pkg.fixed_palette()
}

/// The colours for a stored `theme` value, for what is drawn without the window:
/// the Adhan overlay and the reminder pop-up. The desktop theme is read now, so
/// it is right after a restart and after the desktop changes.
pub fn palette_for_setting(setting: &str) -> Palette {
    let package = ThemePackage::from_setting(setting);
    #[cfg(feature = "omarchy")]
    if package == ThemePackage::SystemOmarchy {
        return resolve_palette(package, &omarchy_rune::Theme::load());
    }
    package.fixed_palette()
}

pub fn env_reduce_motion() -> bool {
    matches!(
        std::env::var("SAMT_REDUCE_MOTION").as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXED: [ThemePackage; 5] = [
        ThemePackage::NightMosque,
        ThemePackage::Light,
        ThemePackage::Ramadan,
        ThemePackage::Algeria,
        ThemePackage::Morocco,
    ];

    #[test]
    fn every_setting_value_maps_to_a_package() {
        use ThemePackage::{Algeria, Light, Morocco, NightMosque, Ramadan};
        for (setting, package) in [
            ("night_mosque", NightMosque),
            ("system", NightMosque),
            ("dark", NightMosque),
            ("", NightMosque),
            ("something_new", NightMosque),
            ("light", Light),
            (" Light ", Light),
            ("ramadan", Ramadan),
            ("algeria", Algeria),
            ("MOROCCO", Morocco),
        ] {
            assert_eq!(ThemePackage::from_setting(setting), package, "{setting:?}");
        }
        // The desktop theme needs an Omarchy host and the feature.
        let desktop = if cfg!(feature = "omarchy") && omarchy_present() {
            ThemePackage::SystemOmarchy
        } else {
            NightMosque
        };
        for setting in ["omarchy", "system_omarchy"] {
            assert_eq!(ThemePackage::from_setting(setting), desktop);
        }
    }

    #[test]
    fn each_package_keeps_the_windows_colours() {
        // gold, background, surface and (dark packages) green, from ThemeService.cs.
        for (package, gold, background, surface, green) in [
            (ThemePackage::Light, "#8B6914", "#E8EEF5", "#F7F4EC", None),
            (
                ThemePackage::Ramadan,
                "#E5C276",
                "#1A0F24",
                "#241833",
                Some("#3D2A1F"),
            ),
            (
                ThemePackage::Algeria,
                "#D4AF37",
                "#0A1F14",
                "#0F2A1C",
                Some("#006233"),
            ),
            (
                ThemePackage::Morocco,
                "#C9A227",
                "#1A0A0A",
                "#2A1210",
                Some("#8B2500"),
            ),
        ] {
            let p = package.fixed_palette();
            assert_eq!(p.gold, c(gold), "{package:?}");
            assert_eq!(p.bg_bottom, c(background), "{package:?}");
            assert_eq!(p.surface, c(surface), "{package:?}");
            if let Some(green) = green {
                assert_eq!(p.hero_bottom, c(green), "{package:?}");
            }
        }
    }

    struct Drawn {
        what: &'static str,
        text: Color,
        on: Vec<Color>,
        floor: f32,
    }

    /// Every text colour the app draws, with the backgrounds it sits on.
    fn drawn(p: Palette) -> Vec<Drawn> {
        let window = vec![p.bg_top, p.bg_bottom];
        let hero = vec![p.hero_top, p.hero_mid, p.hero_bottom];
        // The overlay and pop-up cards let a little of the desktop through;
        // take the worst one for the theme's text.
        let desktop = if p.ivory.luminance() > 0.5 {
            Color::WHITE
        } else {
            Color::BLACK
        };
        let cards: Vec<Color> = hero
            .iter()
            .flat_map(|h| [0.95, 0.97].map(|a| over(h.alpha(a), desktop)))
            .collect();
        // Rows inside a card, and text fields.
        let inner = over(p.bg_top.alpha(0.45), p.surface);
        let field = over(p.bg_top.alpha(0.65), p.surface);
        let panels = [
            window.clone(),
            hero.clone(),
            cards.clone(),
            vec![p.surface, p.surface_active, inner, field],
        ]
        .concat();
        let tinted = vec![over(p.badge_bg, p.surface)];
        // Ramadan days in the calendar take a stronger wash of the badge colour.
        let ramadan_cell = vec![over(p.badge_bg.alpha(0.55), p.surface)];
        let plain_cells = vec![p.surface, p.surface_active, inner];
        let badges: Vec<Color> = [panels.clone(), window.clone()]
            .concat()
            .into_iter()
            .map(|b| over(p.badge_bg, b))
            .collect();

        let row = |what, text, on: &[Color]| Drawn {
            what,
            text,
            on: on.to_vec(),
            floor: 4.5,
        };
        let mut rows = vec![
            row("text", p.ivory, &panels),
            // Rune washes a selection with 20% of the foreground the view sets.
            row("selected text", p.ivory, &[over(p.ivory.alpha(0.2), field)]),
            row("text on a tint", p.ivory, &tinted),
            row("text on a Ramadan day", p.ivory, &ramadan_cell),
            row("muted", p.ivory_muted, &panels),
            row("muted on a tint", p.ivory_muted, &tinted),
            row("muted on a Ramadan day", p.ivory_muted, &ramadan_cell),
            row("other date", p.ivory_muted.alpha(0.75), &plain_cells),
            row(
                "other date on a Ramadan day",
                p.ivory_muted.alpha(0.75),
                &ramadan_cell,
            ),
            row("soft gold", p.gold_soft, &panels),
            row("soft gold on a tint", p.gold_soft, &tinted),
            row("soft gold on a Ramadan day", p.gold_soft, &ramadan_cell),
            row("source line", p.gold_soft.alpha(0.85), &[p.surface, inner]),
            row("app name", p.gold, &[p.bg_top]),
            row("prayer time", p.gold, &[p.surface]),
            row("badge and selected pill", p.badge_fg, &badges),
            row("passed name", p.passed_name, &[p.surface]),
            row("passed time", p.passed_time, &[p.surface]),
            row("qibla line", p.faint, &hero),
            row("final ten minutes", p.urgent, &hero),
            row("error", p.danger, &[p.surface]),
            row("stop Adhan", p.on_danger, &[p.danger]),
            row(
                "delete pill",
                p.ivory,
                &[p.surface, inner, p.bg_top].map(|b| over(p.danger.alpha(0.18), b)),
            ),
            row("current Adhkar dot", p.bg_top, &[p.gold]),
            row(
                "finished Adhkar dot",
                p.ivory,
                &[p.bg_top, p.bg_bottom].map(|b| over(p.gold.alpha(0.4), b)),
            ),
        ];
        // The 72 pt countdown on its dim beat, and hint text in an empty field:
        // large or incidental text, held to 3:1.
        for (what, text, on) in [
            (
                "final ten minutes, dim beat",
                p.urgent.alpha(p.urgent_dim),
                hero,
            ),
            ("placeholder", p.ivory_muted.alpha(0.6), vec![field]),
        ] {
            rows.push(Drawn {
                what,
                text,
                on,
                floor: 3.0,
            });
        }
        rows
    }

    /// Night Mosque is kept exactly as shipped. These are the places where it
    /// is under the floor, with what it reaches today.
    const NIGHT_MOSQUE_AS_SHIPPED: &[(&str, f32)] = &[
        ("muted on a Ramadan day", 3.1),
        ("other date on a Ramadan day", 2.4),
        ("soft gold on a Ramadan day", 3.3),
        ("badge and selected pill", 4.1),
        ("passed time", 2.9),
        ("qibla line", 4.3),
        ("final ten minutes", 4.4),
        ("stop Adhan", 2.9),
        ("final ten minutes, dim beat", 2.5),
    ];

    /// (background, foreground, accent, dim, urgent) of installed Omarchy themes.
    #[cfg(feature = "omarchy")]
    type Desktop = (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    );
    #[cfg(feature = "omarchy")]
    const LIGHT_DESKTOPS: [Desktop; 5] = [
        // catppuccin-latte, flexoki-light, lupine, rose-pine, white
        ("#eff1f5", "#4c4f69", "#1e66f5", "#9ca0b0", "#d20f39"),
        ("#fffcf0", "#100f0f", "#205ea6", "#878580", "#d14d41"),
        ("#fafafa", "#212121", "#3264eb", "#757575", "#c900c4"),
        ("#faf4ed", "#575279", "#56949f", "#9893a5", "#b4637a"),
        ("#ffffff", "#000000", "#6e6e6e", "#c0c0c0", "#2a2a2a"),
    ];
    #[cfg(feature = "omarchy")]
    const DARK_DESKTOPS: [Desktop; 2] = [
        // tokyo-night, gruvbox
        ("#1a1b26", "#a9b1d6", "#7aa2f7", "#565f89", "#f7768e"),
        ("#282828", "#d4be98", "#7daea3", "#7c6f64", "#ea6962"),
    ];

    #[cfg(feature = "omarchy")]
    #[test]
    fn a_light_desktop_gets_readable_muted_and_countdown_colours() {
        let asked = [
            "muted",
            "muted on a tint",
            "muted on a Ramadan day",
            "other date",
            "other date on a Ramadan day",
            "passed name",
            "passed time",
            "qibla line",
            "placeholder",
            "final ten minutes",
            "final ten minutes, dim beat",
        ];
        let mut low = Vec::new();
        for (bg, fg, accent, dim, danger) in LIGHT_DESKTOPS {
            let p = desktop_palette(c(bg), c(fg), c(accent), c(dim), c(danger));
            for d in drawn(p).iter().filter(|d| asked.contains(&d.what)) {
                let worst =
                    d.on.iter()
                        .map(|b| contrast(d.text, *b))
                        .fold(f32::MAX, f32::min);
                if worst < d.floor {
                    low.push(format!("{bg}: {} {worst:.2} < {}", d.what, d.floor));
                }
            }
        }
        assert!(low.is_empty(), "\n{}", low.join("\n"));
    }

    #[cfg(feature = "omarchy")]
    #[test]
    fn a_dark_desktop_keeps_its_colours() {
        for (bg, fg, accent, dim, danger) in DARK_DESKTOPS {
            let (fg, accent, dim) = (c(fg), c(accent), c(dim));
            let p = desktop_palette(c(bg), fg, accent, dim, c(danger));
            assert_eq!(p.ivory_muted, dim);
            assert_eq!(p.faint, dim.alpha(0.85));
            assert_eq!(p.passed_name, fg.alpha(0.62));
            assert_eq!(p.passed_time, accent.alpha(0.55));
            assert_eq!((p.urgent, p.urgent_dim), (c("#F29E4C"), 0.6));
        }
    }

    #[test]
    fn every_theme_name_is_translated_in_arabic() {
        for package in FIXED.into_iter().chain([ThemePackage::SystemOmarchy]) {
            let key = package.label_key();
            let arabic = crate::i18n::t("ar", key);
            assert_ne!(arabic, key, "{package:?}");
            assert_ne!(arabic, crate::i18n::t("en", key), "{package:?}");
        }
    }

    #[test]
    fn night_mosque_looks_as_it_did() {
        let p = night_mosque_palette();
        assert_eq!(p.urgent, c("#F29E4C"));
        assert_eq!(p.urgent_dim, 0.6);
        assert_eq!(p.on_danger, p.ivory);
        assert_eq!(p.passed_name, p.ivory.alpha(0.62));
        assert_eq!(p.passed_time, p.gold.alpha(0.55));
        assert_eq!(p.faint, p.ivory_muted.alpha(0.85));
    }

    #[test]
    fn text_is_readable_in_every_package() {
        let mut low = Vec::new();
        for package in FIXED {
            let p = package.fixed_palette();
            for d in drawn(p) {
                let floor = NIGHT_MOSQUE_AS_SHIPPED
                    .iter()
                    .find(|(what, _)| package == ThemePackage::NightMosque && *what == d.what)
                    .map_or(d.floor, |(_, shipped)| *shipped);
                let worst =
                    d.on.iter()
                        .map(|b| contrast(d.text, *b))
                        .fold(f32::MAX, f32::min);
                if worst < floor {
                    low.push(format!("{package:?}: {} {worst:.2} < {floor}", d.what));
                }
            }
        }
        assert!(low.is_empty(), "\n{}", low.join("\n"));
    }
}
