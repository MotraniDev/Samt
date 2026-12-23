//! Previous prayer, progress towards the next one, and the final-minutes highlight.

use chrono::{NaiveDate, TimeDelta};
use samt_core::{KnownLocations, PrayerEngine, PrayerEvent, PrayerTimeline, SettingsJson};

fn schedule(date: NaiveDate) -> samt_core::PrayerSchedule {
    let settings = SettingsJson::create_default();
    let location = KnownLocations::kennadsa();
    let tz =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    PrayerEngine::calculate(
        date,
        &location,
        &settings.get_active_calculation_profile(),
        Some(tz),
    )
}

fn day(d: u32) -> NaiveDate {
    // 2025-01-15 is a Wednesday.
    NaiveDate::from_ymd_opt(2025, 1, d).unwrap()
}

#[test]
fn previous_prayer_skips_sunrise() {
    let (yesterday, today) = (schedule(day(14)), schedule(day(15)));
    let after_sunrise = today.get(PrayerEvent::Sunrise).unwrap() + TimeDelta::minutes(5);

    let (event, time) =
        PrayerTimeline::get_previous_with_yesterday(&yesterday, &today, after_sunrise).unwrap();

    assert_eq!(event, PrayerEvent::Fajr);
    assert_eq!(Some(time), today.get(PrayerEvent::Fajr));
}

#[test]
fn before_fajr_the_previous_prayer_is_yesterdays_isha() {
    let (yesterday, today) = (schedule(day(14)), schedule(day(15)));
    let before_fajr = today.get(PrayerEvent::Fajr).unwrap() - TimeDelta::minutes(5);

    let (event, time) =
        PrayerTimeline::get_previous_with_yesterday(&yesterday, &today, before_fajr).unwrap();

    assert_eq!(event, PrayerEvent::Isha);
    assert_eq!(Some(time), yesterday.get(PrayerEvent::Isha));
}

#[test]
fn elapsed_fraction_is_clamped() {
    let today = schedule(day(15));
    let (from, to) = (
        today.get(PrayerEvent::Dhuhr).unwrap(),
        today.get(PrayerEvent::Asr).unwrap(),
    );
    let half = from + (to - from) / 2;

    assert!((PrayerTimeline::elapsed_fraction(from, to, half) - 0.5).abs() < 0.001);
    assert_eq!(
        PrayerTimeline::elapsed_fraction(from, to, from - TimeDelta::hours(1)),
        0.0
    );
    assert_eq!(
        PrayerTimeline::elapsed_fraction(from, to, to + TimeDelta::hours(1)),
        1.0
    );
}

#[test]
fn final_stretch_is_the_last_ten_minutes() {
    assert!(!PrayerTimeline::is_final_stretch(TimeDelta::seconds(601)));
    assert!(PrayerTimeline::is_final_stretch(TimeDelta::seconds(600)));
    assert!(PrayerTimeline::is_final_stretch(TimeDelta::seconds(1)));
    assert!(!PrayerTimeline::is_final_stretch(TimeDelta::zero()));
}
