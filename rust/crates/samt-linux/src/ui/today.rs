use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeZone, Utc};
use rune::{Curve, El, TextStyle, col, row, text};
use samt_core::{
    KnownLocations, LatinDigits, PrayerEngine, PrayerEvent, PrayerTimeline, QiblaCalculator,
    ramadan,
};
use samt_ipc::ActiveAlertSnapshot;

use crate::i18n;
use crate::rtl::{Direction, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY, env_reduce_motion};
use crate::ui::widgets::{danger_button, pill_button};

/// The prayer's name, with Maghrib marked as Iftar during Ramadan.
fn prayer_label(
    lang: &str,
    event: PrayerEvent,
    date: NaiveDate,
    hijri_day_offset: i32,
) -> &'static str {
    if ramadan::is_iftar(event, date, hijri_day_offset) {
        i18n::t(lang, "ramadan.maghrib_iftar")
    } else {
        i18n::prayer_name(lang, event)
    }
}

struct PrayerRowProps<'a> {
    label: &'a str,
    time_hm: &'a str,
    is_next: bool,
    is_passed: bool,
    adjustment: i32,
}

fn prayer_row(props: PrayerRowProps<'_>, dir: Direction, lang: &str, p: Palette) -> El {
    let PrayerRowProps {
        label,
        time_hm,
        is_next,
        is_passed,
        adjustment,
    } = props;
    let is_rtl = dir.is_rtl();
    let name_style = TextStyle::new(
        if is_rtl { 19.0 } else { 15.5 },
        if is_next { 700.0 } else { 400.0 },
    )
    .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
    .lh(26.0);
    let time_style = TextStyle::new(17.0, 600.0)
        .family(NUMERIC_FAMILY)
        .lh(24.0)
        .features("'tnum' 1");

    let mut start_items = vec![
        text(label)
            .font(name_style)
            .color(if is_passed && !is_next {
                p.ivory.alpha(0.62)
            } else {
                p.ivory
            }),
    ];
    if is_next {
        start_items.push(
            row()
                .px(9.0)
                .py(2.0)
                .radius(999.0)
                .fill(p.badge_bg)
                .border(1.0, p.gold.alpha(0.5))
                .child(
                    text(i18n::t(lang, "hero.next_badge"))
                        .font(TextStyle::new(11.0, 600.0).family(UI_FAMILY).lh(16.0))
                        .color(p.badge_fg),
                ),
        );
    }
    if adjustment != 0 {
        let sign = if adjustment > 0 { "+" } else { "" };
        start_items.push(
            text(bidi_isolate_ltr(&format!("{sign}{adjustment}m")))
                .font(
                    TextStyle::new(11.0, 400.0)
                        .family(NUMERIC_FAMILY)
                        .lh(16.0)
                        .features("'tnum' 1"),
                )
                .color(p.ivory_muted),
        );
    }

    let start_slot = logical_row(dir, start_items).items_center().gap(8.0);
    let end_slot = text(ensure_latin_digits(time_hm))
        .font(time_style)
        .color(if is_next {
            p.gold_soft
        } else if is_passed {
            p.gold.alpha(0.55)
        } else {
            p.gold
        });

    logical_row(dir, [start_slot, end_slot])
        .w_full()
        .px(16.0)
        .py(8.0)
        .radius(12.0)
        .items_center()
        .justify_between()
        .fill(if is_next { p.surface_active } else { p.surface })
        .border(1.0, if is_next { p.active_border } else { p.hairline })
}

pub(crate) fn today_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let loc = s
        .settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let profile = s.settings.get_active_calculation_profile();
    let tz = KnownLocations::resolve_timezone(&loc.time_zone_id, loc.country_code.as_deref());
    let now_fixed = s.now_utc.with_timezone(&tz).fixed_offset();
    let today = now_fixed.date_naive();
    let tomorrow = today + chrono::TimeDelta::days(1);
    let sched = PrayerEngine::calculate(today, &loc, &profile, Some(tz));
    let sched_tmrw = PrayerEngine::calculate(tomorrow, &loc, &profile, Some(tz));
    let next = PrayerTimeline::get_next_with_tomorrow(&sched, &sched_tmrw, now_fixed);
    let qibla = QiblaCalculator::calculate(loc.latitude, loc.longitude);
    let octant = QiblaCalculator::compass_octant_key(qibla.bearing_degrees);

    let sched_prev =
        PrayerEngine::calculate(today - chrono::TimeDelta::days(1), &loc, &profile, Some(tz));
    let previous = PrayerTimeline::get_previous_with_yesterday(&sched_prev, &sched, now_fixed);

    let qibla_line = format!(
        "{}: {} ({})",
        i18n::t(lang, "hero.qibla"),
        bidi_isolate_ltr(&format!("{:.1}° {octant}", qibla.bearing_degrees)),
        bidi_isolate_ltr(&format!("{:.0} km", qibla.distance_km))
    );

    let hero_frame = col()
        .w_full()
        .px(22.0)
        .py(18.0)
        .radius(18.0)
        .items_center()
        .gap(6.0)
        .linear_gradient(
            135.0,
            [(0.0, p.hero_top), (0.55, p.hero_mid), (1.0, p.hero_bottom)],
        )
        .border(1.0, p.gold.alpha(0.38));

    let adhan_now = s
        .active_alert
        .as_ref()
        .filter(|alert| alert.kind == "PrayerStart");
    let hero = match (adhan_now, next) {
        (Some(alert), _) => adhan_now_hero(hero_frame, alert, today, s, p),
        (None, next) => {
            let hero = match next {
                Some(n) => countdown_hero(hero_frame, previous, (n.event, n.time), now_fixed, s, p),
                None => hero_frame,
            };
            hero.child(
                text(ensure_latin_digits(&loc.display_name))
                    .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(19.0))
                    .color(p.ivory_muted),
            )
            .child(
                text(ensure_latin_digits(&qibla_line))
                    .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(17.0))
                    .color(p.ivory_muted.alpha(0.85)),
            )
        }
    };
    let adhan_on_screen = adhan_now.is_some();

    let is_friday = today.weekday() == chrono::Weekday::Fri;
    let display_events = [
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        if is_friday && sched.times.contains_key(&PrayerEvent::Jumuah) {
            PrayerEvent::Jumuah
        } else {
            PrayerEvent::Dhuhr
        },
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
    ];

    let mut schedule = col().w_full().gap(6.0);
    for event in display_events {
        if let Some(dt) = sched.get(event) {
            let is_next = next.is_some_and(|n| n.event == event && n.time.date_naive() == today);
            schedule = schedule.child(prayer_row(
                PrayerRowProps {
                    label: prayer_label(lang, event, today, s.settings.hijri_day_offset),
                    time_hm: &LatinDigits::time_hm(dt),
                    is_next,
                    is_passed: dt <= now_fixed,
                    adjustment: s.settings.get_minute_adjustment(event),
                },
                dir,
                lang,
                p,
            ));
        }
    }

    let imsak_str = sched.imsak().map(LatinDigits::time_hm).unwrap_or_default();
    let midnight_str = sched
        .midnight()
        .map(LatinDigits::time_hm)
        .unwrap_or_default();
    let meta_footer = logical_row(
        dir,
        [
            text(format!("{}: {}", i18n::t(lang, "hero.imsak"), imsak_str))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
            text(format!(
                "{}: {}",
                i18n::t(lang, "hero.midnight"),
                midnight_str
            ))
            .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
            .color(p.ivory_muted),
        ],
    )
    .w_full()
    .px(12.0)
    .py(4.0)
    .justify_between();

    let mut actions = vec![
        pill_button(
            "today/mute",
            if s.muted {
                i18n::t(lang, "action.unmute")
            } else {
                i18n::t(lang, "action.mute")
            },
            s.muted,
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    s.muted = ctrl.toggle_mute();
                } else {
                    s.muted = !s.muted;
                }
            },
        ),
        pill_button(
            "today/overlay",
            i18n::t(lang, "action.test_overlay"),
            false,
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.trigger_test_overlay();
                    s.active_alert = ctrl.status_snapshot(Utc::now(), true).active_alert;
                }
            },
        ),
    ];
    if s.active_alert.is_some() && !adhan_on_screen {
        actions.push(danger_button(
            "today/dismiss",
            i18n::t(lang, "action.dismiss_alert"),
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.dismiss_alert();
                }
                s.active_alert = None;
            },
        ));
    }

    let action_bar = logical_row(dir, actions).w_full().gap(8.0).items_center();

    col()
        .w_full()
        .gap(12.0)
        .child(hero)
        .child(schedule)
        .child(meta_footer)
        .child(action_bar)
}

/// Quiet gold becomes a warmer amber for the last ten minutes.
const FINAL_STRETCH_COLOR: &str = "#F29E4C";

/// The signature element: how long until the next Adhan.
fn countdown_hero(
    frame: El,
    previous: Option<(PrayerEvent, DateTime<FixedOffset>)>,
    next: (PrayerEvent, DateTime<FixedOffset>),
    now: DateTime<FixedOffset>,
    s: &State,
    p: Palette,
) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let name = |event, time: DateTime<FixedOffset>| {
        prayer_label(lang, event, time.date_naive(), s.settings.hijri_day_offset)
    };
    let (next_event, next_time) = next;
    let remaining = next_time - now;
    let urgent = PrayerTimeline::is_final_stretch(remaining);
    let accent = if urgent {
        rune::color::hex(FINAL_STRETCH_COLOR).unwrap_or(p.gold_soft)
    } else {
        p.gold_soft
    };
    // Breathe once a second; the UI ticks at that rate while visible.
    let dimmed = urgent && !env_reduce_motion() && remaining.num_seconds() % 2 == 0;
    let title = i18n::t(lang, "hero.time_until").replace("{prayer}", name(next_event, next_time));

    let endpoint = |event: PrayerEvent, time: DateTime<FixedOffset>| {
        text(ensure_latin_digits(&format!(
            "{} {}",
            name(event, time),
            LatinDigits::time_hm(time)
        )))
        .font(TextStyle::new(12.5, 600.0).family(UI_FAMILY).lh(18.0))
        .color(p.ivory_muted)
    };

    let mut hero = frame
        .child(
            text(title)
                .font(TextStyle::new(17.0, 700.0).family(UI_FAMILY).lh(26.0))
                .color(p.ivory),
        )
        .child(
            text(ensure_latin_digits(&PrayerTimeline::format_countdown_hms(
                remaining,
            )))
            .font(
                TextStyle::new(72.0, 700.0)
                    .family(NUMERIC_FAMILY)
                    .lh(84.0)
                    .tracking(-1.0)
                    .features("'tnum' 1"),
            )
            .color(accent)
            .opacity(if dimmed { 0.6 } else { 1.0 })
            .opacity_motion(Curve::ease_in_out(0.9)),
        );

    if let Some((previous_event, previous_time)) = previous {
        let elapsed = PrayerTimeline::elapsed_fraction(previous_time, next_time, now);
        // The bar fills from the reading start: right in Arabic, left otherwise.
        let track = align_start(col().w_full().radius(999.0).fill(p.hairline), dir)
            .child(row().w_frac(elapsed).h(8.0).radius(999.0).fill(accent));
        hero = hero.child(track).child(
            logical_row(
                dir,
                [
                    endpoint(previous_event, previous_time),
                    endpoint(next_event, next_time),
                ],
            )
            .w_full()
            .justify_between(),
        );
    }
    hero
}

/// Replaces the countdown while the Adhan is on.
fn adhan_now_hero(
    frame: El,
    alert: &ActiveAlertSnapshot,
    today: NaiveDate,
    s: &State,
    p: Palette,
) -> El {
    let lang = s.lang();
    let is_rtl = s.dir().is_rtl();
    let name = PrayerEvent::parse_ignore_case(&alert.prayer_id)
        .map_or(alert.prayer_name_en.as_str(), |e| {
            prayer_label(lang, e, today, s.settings.hijri_day_offset)
        });
    frame
        .py(26.0)
        .border(2.0, p.gold)
        .child(
            text(i18n::t(lang, "hero.adhan_now"))
                .font(TextStyle::new(17.0, 700.0).family(UI_FAMILY).lh(26.0))
                .color(p.ivory),
        )
        .child(
            text(name)
                .font(
                    TextStyle::new(if is_rtl { 56.0 } else { 44.0 }, 700.0)
                        .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
                        .lh(72.0),
                )
                .color(p.gold_soft),
        )
        .child(
            text(ensure_latin_digits(&alert.time_hm))
                .font(TextStyle::new(22.0, 600.0).family(NUMERIC_FAMILY).lh(30.0))
                .color(p.ivory_muted),
        )
        .child(
            row()
                .key("today/stop_adhan")
                .role("button")
                .label(i18n::t(lang, "action.stop_adhan"))
                .focusable(true)
                .px(56.0)
                .py(14.0)
                .radius(14.0)
                .fill(p.danger)
                .on_press(|s: &mut State| {
                    if let Some(ctrl) = &s.controller {
                        ctrl.dismiss_alert();
                    }
                    s.active_alert = None;
                })
                .child(
                    text(i18n::t(lang, "action.stop_adhan"))
                        .font(TextStyle::new(18.0, 700.0).family(UI_FAMILY).lh(26.0))
                        .color(p.ivory),
                ),
        )
}

/// Snapshot scene `ramadan` (task C).
pub(crate) fn scene_ramadan(s: &mut State) {
    s.tab = Tab::Today;
    // 14 Ramadan 1448, between Asr and Maghrib in Kennadsa: the countdown,
    // the progress line and the next row all carry the Iftar label.
    s.now_utc = Utc.with_ymd_and_hms(2027, 2, 20, 16, 47, 15).unwrap();
}
