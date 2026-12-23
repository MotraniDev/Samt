//! Ramadan presentation rules (Phase 1, task C).

use chrono::NaiveDate;

use crate::domain::PrayerEvent;
use crate::time::HijriConverter;

/// Whether the civil `date` falls in Ramadan once the user's Hijri day offset
/// is applied. The offset is clamped to the supported range.
pub fn is_ramadan(date: NaiveDate, hijri_day_offset: i32) -> bool {
    HijriConverter::is_ramadan(date, HijriConverter::clamp_day_offset(hijri_day_offset))
}

/// Maghrib in Ramadan is also Iftar, and is labelled so.
pub fn is_iftar(event: PrayerEvent, date: NaiveDate, hijri_day_offset: i32) -> bool {
    event == PrayerEvent::Maghrib && is_ramadan(date, hijri_day_offset)
}
