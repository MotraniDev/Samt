use rune::{El, TextStyle, col, text};

use crate::i18n;
use crate::rtl::{align_start, logical_row};
use crate::state::State;
use crate::theme::{Palette, ThemePackage, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card};

use super::opacity::opacity_row;

/// Key, label, package and the `theme` value each button stores.
const THEMES: [(&str, &str, ThemePackage, &str); 6] = [
    (
        "theme/night",
        "settings.theme_night",
        ThemePackage::NightMosque,
        "night_mosque",
    ),
    (
        "theme/light",
        "settings.theme_light",
        ThemePackage::Light,
        "light",
    ),
    (
        "theme/ramadan",
        "settings.theme_ramadan",
        ThemePackage::Ramadan,
        "ramadan",
    ),
    (
        "theme/algeria",
        "settings.theme_algeria",
        ThemePackage::Algeria,
        "algeria",
    ),
    (
        "theme/morocco",
        "settings.theme_morocco",
        ThemePackage::Morocco,
        "morocco",
    ),
    (
        "theme/omarchy",
        "settings.theme_omarchy",
        ThemePackage::SystemOmarchy,
        "omarchy",
    ),
];
/// Three buttons fit one line at the narrowest window, in every language.
const THEMES_PER_ROW: usize = 3;

/// The theme buttons, in rows chunked here so that Arabic reads in order.
fn theme_picker(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let mut rows = align_start(col().w_full().gap(6.0), dir);
    for chunk in THEMES.chunks(THEMES_PER_ROW) {
        let buttons = chunk.iter().map(|&(key, label, package, value)| {
            pill_button(
                key,
                i18n::t(lang, label),
                s.package == package,
                p,
                move |s: &mut State| s.mutate_settings(|cfg| cfg.theme = value.into()),
            )
        });
        rows = rows.child(logical_row(dir, buttons).gap(6.0));
    }
    rows
}

pub(crate) fn appearance_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    let lang_buttons: Vec<El> = i18n::SUPPORTED_LANGUAGES
        .into_iter()
        .map(|code| {
            pill_button(
                format!("lang/{code}"),
                i18n::language_label(code),
                lang == code,
                p,
                move |s: &mut State| {
                    s.mutate_settings(|cfg| cfg.language = code.to_string());
                },
            )
        })
        .collect();

    section_card(i18n::t(lang, "settings.language"), dir, p)
        .child(logical_row(dir, lang_buttons).gap(6.0))
        .child(
            text(i18n::t(lang, "settings.theme"))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        )
        .child(theme_picker(s, p))
        .child(opacity_row(s, p))
        .child(
            text(i18n::t(lang, "settings.updates_note"))
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        )
}
