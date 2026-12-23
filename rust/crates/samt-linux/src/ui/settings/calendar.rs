use rune::{El, TextStyle, text};
use samt_core::HijriConverter;

use crate::i18n;
use crate::rtl::{bidi_isolate_ltr, logical_row};
use crate::state::{State, Tab};
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card, small_stepper, step_clock_hm};

// Calendar & special-day reminders card.
pub(crate) fn calendar_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    section_card(i18n::t(lang, "settings.cal_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.cal_master"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "cal_cfg/master",
                        i18n::t(
                            lang,
                            if s.settings.special_day_reminders_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.special_day_reminders_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_reminders_enabled =
                                    !cfg.special_day_reminders_enabled
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "cal_cfg/islamic",
                        i18n::t(lang, "settings.cal_islamic"),
                        s.settings.special_day_islamic_set_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_islamic_set_enabled =
                                    !cfg.special_day_islamic_set_enabled
                            });
                        },
                    ),
                    pill_button(
                        "cal_cfg/country",
                        i18n::t(lang, "settings.cal_country"),
                        s.settings.special_day_country_set_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_country_set_enabled =
                                    !cfg.special_day_country_set_enabled
                            });
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(small_stepper(
            "cal_cfg/time",
            i18n::t(lang, "settings.cal_time"),
            &s.settings.special_day_reminder_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.special_day_reminder_time =
                        step_clock_hm(&cfg.special_day_reminder_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.special_day_reminder_time =
                        step_clock_hm(&cfg.special_day_reminder_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "cal_cfg/offset",
            i18n::t(lang, "settings.cal_offset"),
            &bidi_isolate_ltr(&if s.settings.hijri_day_offset > 0 {
                format!("+{}", s.settings.hijri_day_offset)
            } else {
                s.settings.hijri_day_offset.to_string()
            }),
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.hijri_day_offset =
                        HijriConverter::clamp_day_offset(cfg.hijri_day_offset - 1)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.hijri_day_offset =
                        HijriConverter::clamp_day_offset(cfg.hijri_day_offset + 1)
                });
            },
        ))
}

/// Snapshot scene `calendar_delivery` (task B).
pub(crate) fn scene_delivery(s: &mut State) {
    s.tab = Tab::Settings;
}
