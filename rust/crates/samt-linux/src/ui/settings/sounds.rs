use rune::{El, FileDialogOptions, TextStyle, col, text};
use samt_core::{AppSettings, SoundCatalogItem, SoundCatalogRole};

use crate::i18n;
use crate::rtl::{align_start, logical_row};
use crate::sounds;
use crate::state::State;
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card, short_label};

pub(crate) fn sound_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let is_ar = lang == "ar";
    let caption = |key: &'static str| {
        text(i18n::t(lang, key))
            .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
            .color(p.ivory_muted)
    };

    // Built-ins filtered by role, then the user's files, which fit either slot.
    let choices = |role: SoundCatalogRole| -> Vec<(String, String)> {
        SoundCatalogItem::built_in_catalog()
            .iter()
            .filter(|item| item.role == role || item.role == SoundCatalogRole::Any)
            .map(|item| {
                let label = if is_ar {
                    item.display_name_ar
                } else {
                    item.display_name_en
                };
                (item.id.to_string(), label.to_string())
            })
            .chain(
                s.settings
                    .user_sounds
                    .iter()
                    .map(|u| (u.id.clone(), short_label(&u.display_name))),
            )
            .collect()
    };
    let pill_rows = |prefix: &str,
                     selected: &str,
                     options: Vec<(String, String)>,
                     select: fn(&mut AppSettings, String)| {
        let mut rows = align_start(col().w_full().gap(6.0), dir);
        for chunk in options.chunks(3) {
            let pills: Vec<El> = chunk
                .iter()
                .map(|(id, label)| {
                    let id = id.clone();
                    pill_button(
                        format!("{prefix}/{id}"),
                        label,
                        selected == id,
                        p,
                        move |s: &mut State| {
                            let id = id.clone();
                            s.mutate_settings(|cfg| select(cfg, id));
                        },
                    )
                })
                .collect();
            rows = rows.child(logical_row(dir, pills).gap(6.0));
        }
        rows
    };

    let adhan_rows = pill_rows(
        "snd/adhan",
        &s.settings.adhan_sound_id,
        choices(SoundCatalogRole::Adhan),
        |cfg, id| cfg.adhan_sound_id = id,
    );
    let pre_rows = pill_rows(
        "snd/pre",
        &s.settings.pre_alert_sound_id,
        choices(SoundCatalogRole::PreAlert),
        |cfg, id| cfg.pre_alert_sound_id = id,
    );

    let mut card = section_card(i18n::t(lang, "settings.sound_adhan"), dir, p)
        .child(adhan_rows)
        .child(caption("settings.sound_pre"))
        .child(pre_rows)
        .child(caption("settings.sound_yours"));

    for sound in &s.settings.user_sounds {
        let id = sound.id.clone();
        card = card.child(
            logical_row(
                dir,
                [
                    text(short_label(&sound.display_name))
                        .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        format!("snd/remove/{id}"),
                        i18n::t(lang, "action.delete"),
                        false,
                        p,
                        move |s: &mut State| {
                            if let Some(ctrl) = &s.controller {
                                ctrl.stop_audio();
                            }
                            let id = id.clone();
                            s.mutate_settings(|cfg| {
                                sounds::remove(cfg, &id, &sounds::user_sounds_dir())
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        );
    }

    let add_button = pill_button(
        "snd/add",
        i18n::t(lang, "settings.sound_add"),
        false,
        p,
        |_: &mut State| {},
    )
    .on_press_tx(|_: &mut State, tx| {
        let extensions: Vec<String> = sounds::EXTENSIONS
            .iter()
            .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
            .collect();
        let extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
        let options = FileDialogOptions::default().filter("MP3 / WAV", &extensions);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match sounds::import(&path, &sounds::user_sounds_dir()) {
                Ok(entry) => {
                    s.sound_error = None;
                    s.mutate_settings(|cfg| sounds::add(cfg, entry));
                }
                Err(sounds::ImportError::Unsupported) => {
                    s.sound_error = Some("settings.sound_unsupported");
                }
                Err(sounds::ImportError::Io(err)) => {
                    eprintln!("samt-linux: could not add sound ({err})");
                    s.sound_error = Some("settings.sound_failed");
                }
            },
            Ok(None) => {}
            Err(err) => {
                eprintln!("samt-linux: file dialog failed ({err})");
                s.sound_error = Some("settings.sound_failed");
            }
        });
    });

    card = card
        .child(logical_row(dir, [add_button]))
        .child(caption("settings.sound_formats"));
    if let Some(key) = s.sound_error {
        card = card.child(
            text(i18n::t(lang, key))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.danger)
                .wrap()
                .w_full(),
        );
    }

    let preview = |key: &str, label: String, sound_id: fn(&AppSettings) -> String| {
        pill_button(key.to_string(), &label, false, p, move |s: &mut State| {
            if let Some(ctrl) = &s.controller {
                ctrl.preview_sound(&sound_id(&s.settings));
            }
        })
    };
    card.child(
        logical_row(
            dir,
            [
                preview(
                    "snd/preview_adhan",
                    format!(
                        "{} ({})",
                        i18n::t(lang, "action.preview"),
                        i18n::t(lang, "settings.sound_adhan")
                    ),
                    |cfg| cfg.adhan_sound_id.clone(),
                ),
                pill_button(
                    "snd/stop",
                    i18n::t(lang, "action.stop"),
                    false,
                    p,
                    |s: &mut State| {
                        if let Some(ctrl) = &s.controller {
                            ctrl.stop_audio();
                        }
                    },
                ),
            ],
        )
        .gap(6.0),
    )
}
