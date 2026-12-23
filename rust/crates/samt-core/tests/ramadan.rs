//! Ramadan start and end days, and the Iftar label rule.
//!
//! Ramadan 1446 as .NET's `HijriCalendar` has it (see `hijriCases` in
//! `testdata/parity/timeline-and-extras.json`): 2025-02-28 to 2025-03-29.

use chrono::{NaiveDate, TimeDelta};
use samt_core::PrayerEvent;
use samt_core::ramadan::{is_iftar, is_ramadan};

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2025, month, day).unwrap()
}

/// Ramadan must cover exactly `first..=last` for this Hijri day offset.
fn assert_ramadan_spans(offset: i32, first: NaiveDate, last: NaiveDate) {
    let day = TimeDelta::days(1);
    assert!(!is_ramadan(first - day, offset), "offset {offset}: eve");
    assert!(is_ramadan(first, offset), "offset {offset}: first day");
    assert!(is_ramadan(last, offset), "offset {offset}: last day");
    assert!(!is_ramadan(last + day, offset), "offset {offset}: Eid");
}

#[test]
fn start_and_end_without_offset() {
    assert_ramadan_spans(0, date(2, 28), date(3, 29));
}

#[test]
fn a_positive_offset_starts_ramadan_a_day_earlier() {
    assert_ramadan_spans(1, date(2, 27), date(3, 28));
}

#[test]
fn a_negative_offset_starts_ramadan_a_day_later() {
    assert_ramadan_spans(-1, date(3, 1), date(3, 30));
}

#[test]
fn an_out_of_range_offset_is_clamped_to_three_days() {
    assert_ramadan_spans(30, date(2, 25), date(3, 26));
    assert_ramadan_spans(-30, date(3, 3), date(4, 1));
}

#[test]
fn only_maghrib_in_ramadan_is_iftar() {
    assert!(is_iftar(PrayerEvent::Maghrib, date(2, 28), 0));
    assert!(!is_iftar(PrayerEvent::Maghrib, date(2, 27), 0));
    assert!(is_iftar(PrayerEvent::Maghrib, date(2, 27), 1));
    assert!(!is_iftar(PrayerEvent::Isha, date(2, 28), 0));
    assert!(!is_iftar(PrayerEvent::Fajr, date(2, 28), 0));
}
