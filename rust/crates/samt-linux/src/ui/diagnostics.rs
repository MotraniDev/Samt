//! Diagnostics page (Phase 3, task C): the inputs of the calculation, every
//! computed time for a chosen date, and what the process is doing. As on
//! Windows, the inputs are saved; the date only changes the table.

use chrono::{DateTime, Months, NaiveDate, TimeDelta, Utc};
use chrono_tz::Tz;
use rune::{El, TextStyle, col, row, text};
use samt_core::{
    AppSettings, AsrMadhab, CalculationMethods, HijriConverter, KnownLocations, LatinDigits,
    LocationProfile, NotificationPlanner, PrayerEngine, PrayerEvent,
};
use uuid::Uuid;

use crate::autostart::UnitStatus;
use crate::i18n;
use crate::rtl::{Direction, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card, small_stepper};

/// A date picked on the stepper, and the day it was picked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PickedDate {
    date: NaiveDate,
    on: NaiveDate,
}

#[derive(Debug, PartialEq, Eq)]
struct TimeRow {
    event: PrayerEvent,
    time: String,
    /// Before rounding and minute adjustments.
    raw: String,
}

/// The date the table shows. A pick lasts until the day changes.
fn shown_date(picked: Option<PickedDate>, today: NaiveDate) -> NaiveDate {
    picked.filter(|p| p.on == today).map_or(today, |p| p.date)
}

fn active_location(settings: &AppSettings) -> (LocationProfile, Tz) {
    let location = settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let tz =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    (location, tz)
}

/// Today where the active location is.
fn today(s: &State) -> NaiveDate {
    let (_, tz) = active_location(&s.settings);
    s.now_utc.with_timezone(&tz).date_naive()
}

fn pick_date(s: &mut State, date: NaiveDate) {
    let on = today(s);
    s.diag_date = (date != on).then_some(PickedDate { date, on });
}

fn step_days(s: &mut State, days: i64) {
    let date = shown_date(s.diag_date, today(s));
    pick_date(s, date + TimeDelta::days(days));
}

fn step_months(s: &mut State, months: i32) {
    let date = shown_date(s.diag_date, today(s));
    let by = Months::new(months.unsigned_abs());
    let next = if months < 0 {
        date.checked_sub_months(by)
    } else {
        date.checked_add_months(by)
    };
    pick_date(s, next.unwrap_or(date));
}

/// Every computed time of `date`, in the order Windows lists them.
fn time_rows(settings: &AppSettings, date: NaiveDate) -> Vec<TimeRow> {
    let (location, tz) = active_location(settings);
    let profile = settings.get_active_calculation_profile();
    let schedule = PrayerEngine::calculate(date, &location, &profile, Some(tz));
    PrayerEvent::CORE_DISPLAY_ORDER
        .into_iter()
        .chain([PrayerEvent::Jumuah])
        .filter_map(|event| {
            Some(TimeRow {
                event,
                time: LatinDigits::time_hm(schedule.get(event)?),
                raw: LatinDigits::time_hms(*schedule.raw_times.get(&event)?),
            })
        })
        .collect()
}

/// Prayer alerts still to fire today, planned as the scheduler plans them.
fn alerts_left(settings: &AppSettings, now: DateTime<Utc>) -> usize {
    let (location, tz) = active_location(settings);
    let now = now.with_timezone(&tz).fixed_offset();
    let profile = settings.get_active_calculation_profile();
    let schedule = PrayerEngine::calculate(now.date_naive(), &location, &profile, Some(tz));
    NotificationPlanner::plan(
        &schedule,
        &settings.notification_rules,
        now,
        location.suppress_dhuhr_notifications_on_friday,
    )
    .len()
}

/// Resident memory in MB, from the text of `/proc/self/status`.
fn resident_mb(status: &str) -> Option<String> {
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kb: u32 = line.split_whitespace().next()?.parse().ok()?;
    Some(LatinDigits::number_f64(f64::from(kb) / 1024.0, 1))
}

// The same writes as the Locations page and the calendar settings.

fn choose_location(s: &mut State, id: Uuid) {
    s.mutate_settings(|cfg| cfg.active_location_id = Some(id));
}

fn choose_method(s: &mut State, id: &str) {
    s.loc_form.methods_open = false;
    s.mutate_settings(|cfg| cfg.active_calculation_profile_id = id.to_string());
}

fn choose_asr(s: &mut State, madhab: AsrMadhab) {
    s.mutate_settings(|cfg| cfg.asr_madhab = madhab);
}

fn step_offset(s: &mut State, delta: i32) {
    s.mutate_settings(|cfg| {
        cfg.hijri_day_offset = HijriConverter::clamp_day_offset(cfg.hijri_day_offset + delta)
    });
}

fn body_text(content: &str, size: f32, weight: f32) -> El {
    text(ensure_latin_digits(content)).font(
        TextStyle::new(size, weight)
            .family(UI_FAMILY)
            .lh(size * 1.45),
    )
}

fn number_text(content: &str, size: f32, weight: f32) -> El {
    text(ensure_latin_digits(content)).font(
        TextStyle::new(size, weight)
            .family(NUMERIC_FAMILY)
            .lh(size * 1.45)
            .features("'tnum' 1"),
    )
}

fn note(content: &str, p: Palette) -> El {
    body_text(content, 11.5, 400.0)
        .color(p.ivory_muted)
        .wrap()
        .w_full()
}

fn group_label(content: &str, p: Palette) -> El {
    body_text(content, 12.0, 600.0).color(p.ivory_muted)
}

/// One entry of a single-choice list.
fn choice_row(
    key: String,
    label: &str,
    selected: bool,
    dir: Direction,
    p: Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let label = ensure_latin_digits(label);
    align_start(col().w_full(), dir)
        .child(
            body_text(&label, 12.5, 600.0)
                .color(p.ivory)
                .wrap_anywhere(),
        )
        .key(key)
        .role("button")
        .label(label.as_str())
        .focusable(true)
        .px(10.0)
        .py(6.0)
        .radius(9.0)
        .fill(if selected { p.badge_bg } else { p.surface })
        .border(1.0, if selected { p.gold } else { p.hairline })
        .on_press(on_press)
}

/// A name at the start edge and its value at the end edge.
fn fact(label: &str, value: El, dir: Direction, p: Palette) -> El {
    logical_row(
        dir,
        [body_text(label, 12.5, 400.0).color(p.ivory_muted), value],
    )
    .w_full()
    .items_center()
    .justify_between()
    .gap(10.0)
}

fn inputs_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let (location, _) = active_location(&s.settings);

    let mut card = section_card(i18n::t(lang, "diag.inputs"), dir, p)
        .child(note(i18n::t(lang, "diag.saved_hint"), p))
        .child(group_label(i18n::t(lang, "diag.location"), p));
    for saved in &s.settings.locations {
        let id = saved.id;
        card = card.child(choice_row(
            format!("diag/loc/{id}"),
            &saved.display_name,
            id == location.id,
            dir,
            p,
            move |s: &mut State| choose_location(s, id),
        ));
    }

    let coordinate = |value: f64| {
        let value = LatinDigits::number_f64(value, 4);
        let value = if dir.is_rtl() {
            bidi_isolate_ltr(&value)
        } else {
            value
        };
        number_text(&value, 12.5, 600.0).color(p.ivory)
    };
    card = card
        .child(fact(
            i18n::t(lang, "locations.latitude"),
            coordinate(location.latitude),
            dir,
            p,
        ))
        .child(fact(
            i18n::t(lang, "locations.longitude"),
            coordinate(location.longitude),
            dir,
            p,
        ))
        .child(fact(
            i18n::t(lang, "locations.timezone"),
            number_text(&location.time_zone_id, 12.5, 600.0).color(p.ivory),
            dir,
            p,
        ));

    card = card.child(group_label(i18n::t(lang, "method.title"), p));
    let open = s.loc_form.methods_open;
    let active = CalculationMethods::get_by_id(&s.settings.active_calculation_profile_id).id;
    for preset in CalculationMethods::all_presets()
        .into_iter()
        .filter(|x| open || x.id == active)
    {
        let id = preset.id;
        card = card.child(choice_row(
            format!("diag/method/{id}"),
            i18n::t(lang, &format!("method.name.{id}")),
            id == active,
            dir,
            p,
            move |s: &mut State| choose_method(s, &id),
        ));
    }
    let toggle = pill_button(
        "diag/method/toggle",
        i18n::t(
            lang,
            if open {
                "method.close"
            } else {
                "method.change"
            },
        ),
        open,
        p,
        |s: &mut State| s.loc_form.methods_open = !s.loc_form.methods_open,
    );

    let asr = |key: &'static str, label: &str, madhab: AsrMadhab| {
        pill_button(
            key,
            i18n::t(lang, label),
            s.settings.asr_madhab == madhab,
            p,
            move |s: &mut State| choose_asr(s, madhab),
        )
    };
    let offset = s.settings.hijri_day_offset;
    let offset = if offset > 0 {
        format!("+{offset}")
    } else {
        offset.to_string()
    };

    card.child(logical_row(dir, [toggle]))
        .child(group_label(i18n::t(lang, "method.asr"), p))
        .child(
            logical_row(
                dir,
                [
                    asr(
                        "diag/asr/standard",
                        "method.asr_standard",
                        AsrMadhab::Standard,
                    ),
                    asr("diag/asr/hanafi", "method.asr_hanafi", AsrMadhab::Hanafi),
                ],
            )
            .gap(6.0),
        )
        .child(small_stepper(
            "diag/offset",
            i18n::t(lang, "settings.cal_offset"),
            &bidi_isolate_ltr(&offset),
            dir,
            p,
            |s: &mut State| step_offset(s, -1),
            |s: &mut State| step_offset(s, 1),
        ))
}

fn times_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let today = today(s);
    let date = shown_date(s.diag_date, today);
    // Digits only: the stepper's monospace font cannot join Arabic month names.
    let iso = LatinDigits::date_iso(date);
    let hijri = HijriConverter::from_gregorian(date, s.settings.hijri_day_offset);
    let hijri = LatinDigits::hijri(
        hijri.day,
        i18n::hijri_month_name(lang, hijri.month),
        hijri.year,
    );

    let mut card = section_card(i18n::t(lang, "diag.results"), dir, p)
        .child(small_stepper(
            "diag/date",
            i18n::t(lang, "diag.date"),
            &bidi_isolate_ltr(&iso),
            dir,
            p,
            |s: &mut State| step_days(s, -1),
            |s: &mut State| step_days(s, 1),
        ))
        .child(small_stepper(
            "diag/month",
            i18n::t(lang, "diag.month"),
            &bidi_isolate_ltr(&iso[..7]),
            dir,
            p,
            |s: &mut State| step_months(s, -1),
            |s: &mut State| step_months(s, 1),
        ))
        .child(note(&hijri, p));
    if date != today {
        card = card.child(logical_row(
            dir,
            [pill_button(
                "diag/date/today",
                i18n::t(lang, "diag.date_today"),
                true,
                p,
                |s: &mut State| s.diag_date = None,
            )],
        ));
    }
    card = card.child(note(i18n::t(lang, "diag.date_hint"), p));

    // Fixed widths keep the two time columns aligned.
    let line = |name: El, time: El, raw: El| {
        logical_row(
            dir,
            [
                align_start(col().grow(1.0).min_w(0.0), dir).child(name),
                col().w(64.0).items_center().child(time),
                col().w(84.0).items_center().child(raw),
            ],
        )
        .w_full()
        .items_center()
        .gap(8.0)
    };
    card = card.child(line(
        row(),
        group_label(i18n::t(lang, "diag.col_time"), p),
        group_label(i18n::t(lang, "diag.col_raw"), p),
    ));
    for item in time_rows(&s.settings, date) {
        card = card.child(
            line(
                body_text(i18n::prayer_name(lang, item.event), 13.5, 400.0).color(p.ivory),
                number_text(&item.time, 15.0, 600.0).color(p.gold),
                number_text(&item.raw, 12.0, 400.0).color(p.ivory_muted),
            )
            .key(format!("diag/time/{}", item.event.as_str())),
        );
    }
    card
}

fn process_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let memory = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| resident_mb(&status))
        .map_or_else(
            || "—".to_string(),
            |mb| i18n::t(lang, "diag.memory_value").replace("{n}", &mb),
        );
    let autostart = match s.autostart.status {
        UnitStatus::Enabled => "diag.autostart_yes",
        UnitStatus::Disabled | UnitStatus::NotInstalled | UnitStatus::Masked => "diag.autostart_no",
        UnitStatus::NotChecked | UnitStatus::Fixed | UnitStatus::Unknown => {
            "diag.autostart_unknown"
        }
    };
    let value = |content: &str| body_text(content, 12.5, 600.0).color(p.ivory);

    section_card(i18n::t(lang, "diag.process"), dir, p)
        .child(fact(i18n::t(lang, "diag.memory"), value(&memory), dir, p))
        .child(fact(
            i18n::t(lang, "diag.alerts_left"),
            value(&alerts_left(&s.settings, s.now_utc).to_string()),
            dir,
            p,
        ))
        .child(fact(
            i18n::t(lang, "diag.autostart"),
            value(i18n::t(lang, autostart)),
            dir,
            p,
        ))
}

pub(crate) fn view(s: &State, p: Palette) -> El {
    let lang = s.lang();
    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(inputs_card(s, p))
        .child(times_card(s, p))
        .child(process_card(s, p))
        .child(
            align_start(col().w_full(), s.dir()).child(note(i18n::t(lang, "diag.disclaimer"), p)),
        )
}

/// Snapshot scene `diagnostics`.
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Diagnostics;
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use samt_core::{KnownLocations, LatinDigits, PrayerEngine, SettingsJson};

    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// Fixed clock: Saturday 19 December 2026, 14:18 in Kennadsa.
    fn headless() -> State {
        State::new(SettingsJson::create_default(), true, None, None, None)
    }

    /// The engine's own answer for the saved settings.
    fn engine(settings: &AppSettings, day: NaiveDate) -> samt_core::domain::PrayerSchedule {
        let location = settings.get_active_location().unwrap();
        let tz = KnownLocations::resolve_timezone(
            &location.time_zone_id,
            location.country_code.as_deref(),
        );
        PrayerEngine::calculate(
            day,
            location,
            &settings.get_active_calculation_profile(),
            Some(tz),
        )
    }

    #[test]
    fn the_table_is_the_engines_output_for_the_date() {
        let mut settings = SettingsJson::create_default();
        settings.minute_adjustments.insert("Fajr".into(), 2);
        let day = date(2027, 3, 13);
        let sched = engine(&settings, day);

        let rows = time_rows(&settings, day);

        let events: Vec<PrayerEvent> = rows.iter().map(|r| r.event).collect();
        assert_eq!(events, PrayerEvent::CORE_DISPLAY_ORDER);
        for row in rows {
            assert_eq!(row.time, LatinDigits::time_hm(sched.times[&row.event]));
            assert_eq!(row.raw, LatinDigits::time_hms(sched.raw_times[&row.event]));
        }
    }

    #[test]
    fn friday_adds_jumuah_last() {
        let rows = time_rows(&SettingsJson::create_default(), date(2026, 12, 18));
        assert_eq!(rows.len(), PrayerEvent::CORE_DISPLAY_ORDER.len() + 1);
        assert_eq!(rows.last().unwrap().event, PrayerEvent::Jumuah);
    }

    #[test]
    fn stepping_the_date_saves_nothing() {
        let mut s = headless();
        let before = s.settings.clone();

        step_days(&mut s, 1);
        step_days(&mut s, 1);
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2026, 12, 21));
        step_months(&mut s, 2);
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2027, 2, 21));

        assert_eq!(s.settings, before);
    }

    #[test]
    fn a_new_day_brings_the_table_back_to_today() {
        let mut s = headless();
        step_days(&mut s, 5);
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2026, 12, 24));

        // Still the same local day at 23:30, the next one at 00:30 (UTC+1).
        s.now_utc = Utc.with_ymd_and_hms(2026, 12, 19, 22, 30, 0).unwrap();
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2026, 12, 24));
        s.now_utc = Utc.with_ymd_and_hms(2026, 12, 19, 23, 30, 0).unwrap();
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2026, 12, 20));

        // A step after that starts from the new day.
        step_days(&mut s, -1);
        assert_eq!(shown_date(s.diag_date, today(&s)), date(2026, 12, 19));
    }

    #[test]
    fn stepping_back_to_today_follows_the_clock_again() {
        let mut s = headless();
        step_days(&mut s, 1);
        step_days(&mut s, -1);
        assert_eq!(s.diag_date, None);
    }

    #[test]
    fn the_choices_are_saved_like_on_the_other_pages() {
        let mut s = headless();
        let other = s.settings.locations[1].id;

        choose_location(&mut s, other);
        choose_method(&mut s, "mwl");
        choose_asr(&mut s, AsrMadhab::Hanafi);
        step_offset(&mut s, 1);

        assert_eq!(s.settings.active_location_id, Some(other));
        assert_eq!(s.settings.active_calculation_profile_id, "mwl");
        assert_eq!(s.settings.asr_madhab, AsrMadhab::Hanafi);
        assert_eq!(s.settings.hijri_day_offset, 1);
    }

    #[test]
    fn the_hijri_offset_stays_within_three_days() {
        let mut s = headless();
        for _ in 0..5 {
            step_offset(&mut s, 1);
        }
        assert_eq!(s.settings.hijri_day_offset, 3);
        for _ in 0..9 {
            step_offset(&mut s, -1);
        }
        assert_eq!(s.settings.hijri_day_offset, -3);
    }

    #[test]
    fn alerts_left_counts_what_is_still_to_fire_today() {
        let mut settings = SettingsJson::create_default();
        let at = |h| Utc.with_ymd_and_hms(2026, 12, 19, h, 0, 0).unwrap();
        let all_day = alerts_left(
            &settings,
            Utc.with_ymd_and_hms(2026, 12, 18, 23, 0, 0).unwrap(),
        );
        assert!(all_day >= 5, "{all_day}");
        assert!(alerts_left(&settings, at(14)) < all_day);
        assert_eq!(alerts_left(&settings, at(22)), 0);

        for rule in &mut settings.notification_rules {
            rule.enabled = false;
        }
        assert_eq!(alerts_left(&settings, at(0)), 0);
    }

    #[test]
    fn memory_is_read_from_the_process_status() {
        let status = "Name:\tsamt-linux\nVmPeak:\t  999999 kB\nVmRSS:\t   51712 kB\n";
        assert_eq!(resident_mb(status).as_deref(), Some("50.5"));
        assert_eq!(resident_mb("Name:\tsamt-linux\n"), None);
    }
}
