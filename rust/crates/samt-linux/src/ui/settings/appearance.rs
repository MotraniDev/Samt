use rune::{El, TextStyle, text};

use crate::i18n;
use crate::rtl::logical_row;
use crate::state::State;
use crate::theme::{Palette, ThemePackage, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card};

use super::opacity::opacity_row;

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
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "theme/night",
                        i18n::t(lang, "settings.theme_night"),
                        s.package == ThemePackage::NightMosque,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| cfg.theme = "night_mosque".into());
                        },
                    ),
                    pill_button(
                        "theme/omarchy",
                        i18n::t(lang, "settings.theme_omarchy"),
                        s.package == ThemePackage::SystemOmarchy,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| cfg.theme = "omarchy".into());
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(opacity_row(s, p))
        .child(
            text(i18n::t(lang, "settings.updates_note"))
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        )
}
