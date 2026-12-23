use rune::{El, TextStyle, col, text};
use samt_core::{CalendarReminderDelivery, HijriConverter};

use crate::i18n;
use crate::rtl::{bidi_isolate_ltr, logical_row};
use crate::state::{State, Tab};
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card, small_stepper, step_clock_hm};

/// The two calendar cards: special days, then how own reminders are delivered.
pub(crate) fn calendar_card(s: &State, p: Palette) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(special_days_card(s, p))
        .child(delivery_card(s, p))
}

/// Flip one delivery channel. As on Windows, no channel means notification.
fn toggle_delivery(
    current: CalendarReminderDelivery,
    flag: CalendarReminderDelivery,
) -> CalendarReminderDelivery {
    let next = CalendarReminderDelivery::from_bits_truncate(current.bits() ^ flag.bits());
    if next == CalendarReminderDelivery::NONE {
        CalendarReminderDelivery::WINDOWS_NOTIFICATION
    } else {
        next
    }
}

fn delivery_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let selected = s.settings.calendar_reminder_delivery;

    let channels = [
        (
            "cal_cfg/delivery_notify",
            "settings.cal_delivery_notify",
            CalendarReminderDelivery::WINDOWS_NOTIFICATION,
        ),
        (
            "cal_cfg/delivery_sound",
            "settings.cal_delivery_sound",
            CalendarReminderDelivery::SOUND,
        ),
        (
            "cal_cfg/delivery_window",
            "settings.cal_delivery_window",
            CalendarReminderDelivery::SILENT_WINDOW,
        ),
    ];
    let pills = channels.map(|(key, label, flag)| {
        pill_button(
            key,
            i18n::t(lang, label),
            selected.contains(flag),
            p,
            move |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.calendar_reminder_delivery =
                        toggle_delivery(cfg.calendar_reminder_delivery, flag);
                });
            },
        )
    });

    section_card(i18n::t(lang, "settings.cal_delivery"), dir, p)
        .child(logical_row(dir, pills).gap(6.0))
        .child(
            text(i18n::t(lang, "settings.cal_delivery_hint"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted)
                .wrap()
                .w_full(),
        )
}

fn special_days_card(s: &State, p: Palette) -> El {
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

/// Snapshot scene `calendar_delivery` (task B): two of the three channels on.
pub(crate) fn scene_delivery(s: &mut State) {
    s.tab = Tab::Settings;
    s.preview_delivery = true;
    s.settings.calendar_reminder_delivery = CalendarReminderDelivery::WINDOWS_NOTIFICATION
        .union(CalendarReminderDelivery::SILENT_WINDOW);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_combine_and_none_means_notification() {
        let notify = CalendarReminderDelivery::WINDOWS_NOTIFICATION;
        let sound = CalendarReminderDelivery::SOUND;
        let both = toggle_delivery(notify, sound);
        assert_eq!(both, notify.union(sound));
        assert_eq!(toggle_delivery(both, notify), sound);
        assert_eq!(toggle_delivery(sound, sound), notify);
        assert_eq!(toggle_delivery(notify, notify), notify);
    }
}
