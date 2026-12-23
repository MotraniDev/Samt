use std::collections::BTreeSet;

use rune::El;
use samt_core::{NotificationChannel, NotificationRulesComposer, PrayerEvent};

use crate::i18n;
use crate::rtl::logical_row;
use crate::state::{State, Tab};
use crate::theme::Palette;
use crate::ui::widgets::{pill_button, section_card, small_stepper};

fn update_rules(s: &mut State, f: impl FnOnce(&mut samt_core::NotificationRulesUiModel)) {
    s.mutate_settings(|cfg| {
        let mut model = NotificationRulesComposer::parse(&cfg.notification_rules);
        f(&mut model);
        let all_five: BTreeSet<PrayerEvent> = PrayerEvent::FIVE_DAILY.into_iter().collect();
        let before_set = if model.before_alerts_enabled {
            model.before_enabled_prayers.clone()
        } else {
            all_five.clone()
        };
        let start_set = if model.start_alerts_enabled {
            model.start_enabled_prayers.clone()
        } else {
            all_five
        };
        cfg.notification_rules = NotificationRulesComposer::compose(
            model.general_before_minutes,
            &model.before_exceptions,
            &before_set,
            &start_set,
            model.before_channels,
            model.start_channels,
            model.before_alerts_enabled,
            model.start_alerts_enabled,
        );
    });
}

pub(crate) fn before_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let model = NotificationRulesComposer::parse(&s.settings.notification_rules);
    let fajr_ex = model
        .before_exceptions
        .get(&PrayerEvent::Fajr)
        .copied()
        .flatten()
        .unwrap_or(0);

    let fajr_ex_label = if fajr_ex == 0 {
        "0m".to_string()
    } else {
        format!("{fajr_ex}m")
    };

    section_card(i18n::t(lang, "settings.before_title"), dir, p)
        .child(
            logical_row(
                dir,
                [pill_button(
                    "rules/before_toggle",
                    if model.before_alerts_enabled {
                        i18n::t(lang, "settings.on")
                    } else {
                        i18n::t(lang, "settings.off")
                    },
                    model.before_alerts_enabled,
                    p,
                    |s: &mut State| {
                        update_rules(s, |m| m.before_alerts_enabled = !m.before_alerts_enabled);
                    },
                )],
            )
            .gap(8.0),
        )
        .child(small_stepper(
            "rules/before_min",
            i18n::t(lang, "settings.before_general"),
            &format!("{}m", model.general_before_minutes),
            dir,
            p,
            |s: &mut State| {
                update_rules(s, |m| {
                    m.general_before_minutes = (m.general_before_minutes - 5).clamp(5, 60);
                });
            },
            |s: &mut State| {
                update_rules(s, |m| {
                    m.general_before_minutes = (m.general_before_minutes + 5).clamp(5, 60);
                });
            },
        ))
        .child(small_stepper(
            "rules/fajr_ex",
            i18n::t(lang, "settings.before_fajr"),
            &fajr_ex_label,
            dir,
            p,
            |s: &mut State| {
                update_rules(s, |m| {
                    let cur = m
                        .before_exceptions
                        .get(&PrayerEvent::Fajr)
                        .copied()
                        .flatten()
                        .unwrap_or(0);
                    let next = (cur - 5).max(0);
                    if next == 0 {
                        m.before_exceptions.insert(PrayerEvent::Fajr, None);
                    } else {
                        m.before_exceptions.insert(PrayerEvent::Fajr, Some(next));
                        m.before_enabled_prayers.insert(PrayerEvent::Fajr);
                    }
                });
            },
            |s: &mut State| {
                update_rules(s, |m| {
                    let cur = m
                        .before_exceptions
                        .get(&PrayerEvent::Fajr)
                        .copied()
                        .flatten()
                        .unwrap_or(0);
                    let next = (cur + 5).clamp(5, 60);
                    m.before_exceptions.insert(PrayerEvent::Fajr, Some(next));
                    m.before_enabled_prayers.insert(PrayerEvent::Fajr);
                });
            },
        ))
}

pub(crate) fn start_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let model = NotificationRulesComposer::parse(&s.settings.notification_rules);
    let ch = model.start_channels;

    section_card(i18n::t(lang, "settings.start_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "rules/start_toggle",
                        if model.start_alerts_enabled {
                            i18n::t(lang, "settings.on")
                        } else {
                            i18n::t(lang, "settings.off")
                        },
                        model.start_alerts_enabled,
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| m.start_alerts_enabled = !m.start_alerts_enabled);
                        },
                    ),
                    pill_button(
                        "rules/ch_notify",
                        i18n::t(lang, "settings.channel_notify"),
                        ch.contains(NotificationChannel::WINDOWS_TOAST),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels = if m
                                    .start_channels
                                    .contains(NotificationChannel::WINDOWS_TOAST)
                                {
                                    m.start_channels.remove(NotificationChannel::WINDOWS_TOAST)
                                } else {
                                    m.start_channels.union(NotificationChannel::WINDOWS_TOAST)
                                };
                            });
                        },
                    ),
                    pill_button(
                        "rules/ch_overlay",
                        i18n::t(lang, "settings.channel_overlay"),
                        ch.contains(NotificationChannel::OVERLAY),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels =
                                    if m.start_channels.contains(NotificationChannel::OVERLAY) {
                                        m.start_channels.remove(NotificationChannel::OVERLAY)
                                    } else {
                                        m.start_channels.union(NotificationChannel::OVERLAY)
                                    };
                            });
                        },
                    ),
                    pill_button(
                        "rules/ch_audio",
                        i18n::t(lang, "settings.channel_audio"),
                        ch.contains(NotificationChannel::AUDIO),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels =
                                    if m.start_channels.contains(NotificationChannel::AUDIO) {
                                        m.start_channels.remove(NotificationChannel::AUDIO)
                                    } else {
                                        m.start_channels.union(NotificationChannel::AUDIO)
                                    };
                            });
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(pill_button(
            "settings/missed",
            &format!(
                "{}: {}",
                i18n::t(lang, "settings.missed_resume"),
                if s.settings.show_missed_alert_on_resume {
                    i18n::t(lang, "settings.on")
                } else {
                    i18n::t(lang, "settings.off")
                }
            ),
            s.settings.show_missed_alert_on_resume,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.show_missed_alert_on_resume = !cfg.show_missed_alert_on_resume;
                });
            },
        ))
}

/// Snapshot scene `alerts` (task A).
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Settings;
}
