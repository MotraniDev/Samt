//! The two alert cards: before the prayer and at its time.

use rune::{El, TextStyle, col, row, text};
use samt_core::alert_rules::{AlertCard, AlertChoices, AlertSide, step_minutes};
use samt_core::{NotificationChannel, PrayerEvent};

use crate::i18n;
use crate::rtl::{Direction, align_start, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card};

/// Width of a prayer pill, so the minute controls line up.
const PRAYER_WIDTH: f32 = 84.0;
/// Widths of the minutes and of the − and + buttons around them.
const VALUE_WIDTH: f32 = 124.0;
const STEP_WIDTH: f32 = 32.0;
const GAP: f32 = 4.0;

/// Change one choice and save the composed rules.
fn edit(s: &mut State, change: impl FnOnce(&mut AlertChoices)) {
    s.mutate_settings(|cfg| {
        let mut choices = AlertChoices::load(&cfg.notification_rules);
        change(&mut choices);
        cfg.notification_rules = choices.save(&cfg.notification_rules);
    });
}

fn label(value: &str, size: f32, weight: f32) -> El {
    text(ensure_latin_digits(value)).font(
        TextStyle::new(size, weight)
            .family(UI_FAMILY)
            .lh(size + 5.0)
            .features("'tnum' 1"),
    )
}

fn caption(value: &str, p: Palette) -> El {
    label(value, 12.0, 600.0).color(p.ivory_muted)
}

fn hint(value: &str, p: Palette) -> El {
    label(value, 11.5, 400.0)
        .color(p.ivory_muted)
        .wrap()
        .w_full()
}

/// A column inside a card, dimmed while the card is off.
fn card_body(card: &AlertCard, dir: Direction) -> El {
    let body = align_start(col().w_full().gap(8.0), dir);
    if card.is_on() {
        body
    } else {
        body.opacity(0.55)
    }
}

fn card_switch(
    key: &'static str,
    title_key: &'static str,
    side: AlertSide,
    card: &AlertCard,
    s: &State,
    p: Palette,
) -> El {
    let lang = s.lang();
    let state_key = if card.is_on() {
        "settings.on"
    } else {
        "settings.off"
    };
    logical_row(
        s.dir(),
        [
            label(i18n::t(lang, title_key), 13.0, 400.0).color(p.ivory),
            pill_button(
                key,
                i18n::t(lang, state_key),
                card.is_on(),
                p,
                move |s: &mut State| edit(s, |c| c.toggle_card(side)),
            ),
        ],
    )
    .w_full()
    .gap(10.0)
    .items_center()
    .justify_between()
}

fn channel_row(
    keys: [&'static str; 3],
    audio_label_key: &'static str,
    side: AlertSide,
    card: &AlertCard,
    s: &State,
    p: Palette,
) -> El {
    let lang = s.lang();
    let channels = [
        (
            keys[0],
            "settings.channel_notify",
            NotificationChannel::WINDOWS_TOAST,
        ),
        (
            keys[1],
            "settings.channel_overlay",
            NotificationChannel::OVERLAY,
        ),
        (keys[2], audio_label_key, NotificationChannel::AUDIO),
    ];
    let pills = channels.map(|(key, label_key, channel)| {
        pill_button(
            key,
            i18n::t(lang, label_key),
            card.channels.contains(channel),
            p,
            move |s: &mut State| edit(s, |c| c.toggle_channel(side, channel)),
        )
    });
    logical_row(s.dir(), pills).gap(6.0)
}

fn prayer_pill(
    prefix: &str,
    prayer: PrayerEvent,
    side: AlertSide,
    card: &AlertCard,
    s: &State,
    p: Palette,
) -> El {
    pill_button(
        format!("{prefix}_{}", prayer.as_str().to_ascii_lowercase()),
        i18n::prayer_name(s.lang(), prayer),
        card.prayers.contains(&prayer),
        p,
        move |s: &mut State| edit(s, |c| c.toggle_prayer(side, prayer)),
    )
}

fn minutes_text(lang: &str, minutes: i32) -> String {
    format!("{minutes} {}", i18n::t(lang, "settings.minutes_unit"))
}

fn value_box(value: El) -> El {
    row().w(VALUE_WIDTH).justify_center().child(value)
}

/// `− value +`, always left to right.
fn stepper(
    key: &str,
    value: El,
    p: Palette,
    on_dec: impl Fn(&mut State) + 'static,
    on_inc: impl Fn(&mut State) + 'static,
) -> El {
    logical_row(
        Direction::Ltr,
        [
            pill_button(format!("{key}/dec"), "−", false, p, on_dec)
                .w(STEP_WIDTH)
                .justify_center(),
            value_box(value),
            pill_button(format!("{key}/inc"), "+", false, p, on_inc)
                .w(STEP_WIDTH)
                .justify_center(),
        ],
    )
    .items_center()
    .gap(GAP)
}

/// One prayer of the pre-alert card: its switch and its own minutes.
fn before_prayer_row(prayer: PrayerEvent, choices: &AlertChoices, s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let key = format!("rules/{}_ex", prayer.as_str().to_ascii_lowercase());
    let pill = prayer_pill(
        "rules/before",
        prayer,
        AlertSide::BeforePrayer,
        &choices.before,
        s,
        p,
    )
    .w(PRAYER_WIDTH)
    .justify_center();

    let controls = if choices.before.prayers.contains(&prayer) {
        let own = choices.prayer_minutes.get(&prayer).copied();
        let value = match own {
            Some(m) => label(&minutes_text(lang, m), 13.0, 600.0).color(p.gold_soft),
            None => {
                label(i18n::t(lang, "settings.same_as_general"), 12.0, 400.0).color(p.ivory_muted)
            }
        };
        let step = move |up: bool| {
            move |s: &mut State| {
                edit(s, |c| {
                    let from = c
                        .prayer_minutes
                        .get(&prayer)
                        .copied()
                        .unwrap_or(c.general_minutes);
                    c.set_prayer_minutes(prayer, Some(step_minutes(from, up, 1)));
                });
            }
        };
        let mut items = Vec::new();
        if own.is_some() {
            let same = i18n::t(lang, "settings.same_as_general");
            items.push(
                pill_button(
                    format!("{key}/reset"),
                    "×",
                    false,
                    p,
                    move |s: &mut State| edit(s, |c| c.set_prayer_minutes(prayer, None)),
                )
                .label(same)
                .help(same),
            );
        }
        items.push(stepper(&key, value, p, step(false), step(true)));
        logical_row(dir, items).items_center().gap(6.0)
    } else {
        // As wide as a stepper, so "off" sits under the minutes.
        value_box(label(i18n::t(lang, "settings.off"), 12.0, 400.0).color(p.ivory_muted))
            .w(VALUE_WIDTH + 2.0 * (STEP_WIDTH + GAP))
    };

    logical_row(dir, [pill, controls])
        .w_full()
        .h(28.0)
        .gap(8.0)
        .items_center()
        .justify_between()
}

pub(crate) fn before_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let choices = AlertChoices::load(&s.settings.notification_rules);
    let card = &choices.before;
    let side = AlertSide::BeforePrayer;

    let general = logical_row(
        dir,
        [
            // Wraps, so the stepper stays inside the card at the minimum width.
            align_start(col().grow(1.0).min_w(0.0), dir).child(
                label(i18n::t(lang, "settings.before_general"), 13.0, 400.0)
                    .color(p.ivory)
                    .wrap()
                    .w_full(),
            ),
            stepper(
                "rules/before_min",
                label(&minutes_text(lang, choices.general_minutes), 13.0, 600.0).color(p.gold_soft),
                p,
                |s: &mut State| {
                    edit(s, |c| {
                        c.set_general_minutes(step_minutes(c.general_minutes, false, 0))
                    });
                },
                |s: &mut State| {
                    edit(s, |c| {
                        c.set_general_minutes(step_minutes(c.general_minutes, true, 0))
                    });
                },
            ),
        ],
    )
    .w_full()
    .gap(10.0)
    .items_center()
    .justify_between();

    let mut body = card_body(card, dir)
        .child(caption(i18n::t(lang, "settings.channels"), p))
        .child(channel_row(
            [
                "rules/before_ch_notify",
                "rules/before_ch_overlay",
                "rules/before_ch_audio",
            ],
            "settings.channel_sound",
            side,
            card,
            s,
            p,
        ))
        .child(hint(i18n::t(lang, "settings.sound_hint"), p))
        .child(general)
        .child(caption(i18n::t(lang, "settings.before_prayers"), p))
        .child(hint(i18n::t(lang, "settings.before_prayers_hint"), p));
    for prayer in PrayerEvent::FIVE_DAILY {
        body = body.child(before_prayer_row(prayer, &choices, s, p));
    }

    section_card(i18n::t(lang, "settings.before_title"), dir, p)
        .child(card_switch(
            "rules/before_toggle",
            "settings.before_enabled",
            side,
            card,
            s,
            p,
        ))
        .child(body)
}

pub(crate) fn start_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let choices = AlertChoices::load(&s.settings.notification_rules);
    let card = &choices.at_prayer;
    let side = AlertSide::AtPrayer;

    let prayers =
        PrayerEvent::FIVE_DAILY.map(|prayer| prayer_pill("rules/start", prayer, side, card, s, p));
    let body = card_body(card, dir)
        .child(caption(i18n::t(lang, "settings.channels"), p))
        .child(channel_row(
            ["rules/ch_notify", "rules/ch_overlay", "rules/ch_audio"],
            "settings.channel_audio",
            side,
            card,
            s,
            p,
        ))
        .child(caption(i18n::t(lang, "settings.start_prayers"), p))
        .child(logical_row(dir, prayers).gap(6.0));

    section_card(i18n::t(lang, "settings.start_title"), dir, p)
        .child(card_switch(
            "rules/start_toggle",
            "settings.start_enabled",
            side,
            card,
            s,
            p,
        ))
        .child(body)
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
        .child(hint(i18n::t(lang, "settings.friday_hint"), p))
}

/// Snapshot scene `alerts`: the Settings page with a prayer switched off and
/// another with its own minutes.
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Settings;
    edit(s, |c| {
        c.toggle_prayer(AlertSide::BeforePrayer, PrayerEvent::Asr);
        c.set_prayer_minutes(PrayerEvent::Maghrib, Some(20));
    });
}
