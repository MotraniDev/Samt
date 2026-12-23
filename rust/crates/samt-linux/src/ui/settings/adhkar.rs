use rune::{El, TextStyle, text};

use crate::i18n;
use crate::rtl::logical_row;
use crate::state::State;
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card, small_stepper, step_clock_hm};

// Adhkar reminders card.
pub(crate) fn adhkar_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    section_card(i18n::t(lang, "settings.adhkar_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.adhkar_master"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "adhkar_cfg/master",
                        i18n::t(
                            lang,
                            if s.settings.adhkar_reminders_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.adhkar_reminders_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_reminders_enabled = !cfg.adhkar_reminders_enabled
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
                        "adhkar_cfg/morning",
                        i18n::t(lang, "settings.adhkar_morning"),
                        s.settings.adhkar_morning_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_morning_enabled = !cfg.adhkar_morning_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/evening",
                        i18n::t(lang, "settings.adhkar_evening"),
                        s.settings.adhkar_evening_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_evening_enabled = !cfg.adhkar_evening_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/after",
                        i18n::t(lang, "settings.adhkar_after_prayer"),
                        s.settings.adhkar_after_prayer_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_after_prayer_enabled = !cfg.adhkar_after_prayer_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/sleep",
                        i18n::t(lang, "settings.adhkar_sleep"),
                        s.settings.adhkar_sleep_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_sleep_enabled = !cfg.adhkar_sleep_enabled
                            });
                        },
                    ),
                ],
            )
            .gap(5.0),
        )
        .child(small_stepper(
            "adhkar_cfg/m_time",
            i18n::t(lang, "settings.adhkar_morning"),
            &s.settings.adhkar_morning_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_morning_time = step_clock_hm(&cfg.adhkar_morning_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_morning_time = step_clock_hm(&cfg.adhkar_morning_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/e_time",
            i18n::t(lang, "settings.adhkar_evening"),
            &s.settings.adhkar_evening_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_evening_time = step_clock_hm(&cfg.adhkar_evening_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_evening_time = step_clock_hm(&cfg.adhkar_evening_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/s_time",
            i18n::t(lang, "settings.adhkar_sleep"),
            &s.settings.adhkar_sleep_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_sleep_time = step_clock_hm(&cfg.adhkar_sleep_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_sleep_time = step_clock_hm(&cfg.adhkar_sleep_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/delay",
            i18n::t(lang, "settings.adhkar_delay"),
            &format!("{}m", s.settings.adhkar_after_prayer_delay_minutes),
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_after_prayer_delay_minutes =
                        (cfg.adhkar_after_prayer_delay_minutes - 5).max(0)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_after_prayer_delay_minutes =
                        (cfg.adhkar_after_prayer_delay_minutes + 5).min(180)
                });
            },
        ))
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.adhkar_auto_advance"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "adhkar_cfg/auto",
                        i18n::t(
                            lang,
                            if s.settings.adhkar_auto_advance_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.adhkar_auto_advance_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_auto_advance_enabled = !cfg.adhkar_auto_advance_enabled
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
}
