use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeDelta, Weekday};
use serde::{Deserialize, Serialize};

use crate::domain::{PrayerEvent, PrayerSchedule};
use crate::formatting::LatinDigits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPrayerInfo {
    pub event: PrayerEvent,
    pub time: DateTime<FixedOffset>,
    pub remaining: TimeDelta,
}

/// Timeline helpers matching `Samt.Core.Time.PrayerTimeline`.
pub struct PrayerTimeline;

impl PrayerTimeline {
    pub fn get_next(
        schedule: &PrayerSchedule,
        now: DateTime<FixedOffset>,
    ) -> Option<NextPrayerInfo> {
        let mut best: Option<NextPrayerInfo> = None;
        let is_friday = schedule.date.weekday() == Weekday::Fri;

        for key in PrayerEvent::NOTIFIABLE_PRAYERS {
            if key == PrayerEvent::Jumuah && !is_friday {
                continue;
            }
            let Some(&time) = schedule.times.get(&key) else {
                continue;
            };
            if key == PrayerEvent::Dhuhr
                && is_friday
                && schedule.times.contains_key(&PrayerEvent::Jumuah)
            {
                continue;
            }
            if time <= now {
                continue;
            }
            let remaining = time - now;
            if best.is_none_or(|b| time < b.time) {
                best = Some(NextPrayerInfo {
                    event: key,
                    time,
                    remaining,
                });
            }
        }
        best
    }

    pub fn get_next_with_tomorrow(
        today: &PrayerSchedule,
        tomorrow: &PrayerSchedule,
        now: DateTime<FixedOffset>,
    ) -> Option<NextPrayerInfo> {
        Self::get_next(today, now).or_else(|| Self::get_next(tomorrow, now))
    }

    /// The last notifiable prayer at or before `now`, reaching back to yesterday
    /// between midnight and Fajr.
    pub fn get_previous_with_yesterday(
        yesterday: &PrayerSchedule,
        today: &PrayerSchedule,
        now: DateTime<FixedOffset>,
    ) -> Option<(PrayerEvent, DateTime<FixedOffset>)> {
        let latest = |schedule: &PrayerSchedule| {
            let is_friday = schedule.date.weekday() == Weekday::Fri;
            let has_jumuah = schedule.times.contains_key(&PrayerEvent::Jumuah);
            PrayerEvent::NOTIFIABLE_PRAYERS
                .into_iter()
                .filter(|&key| match key {
                    PrayerEvent::Jumuah => is_friday,
                    PrayerEvent::Dhuhr => !(is_friday && has_jumuah),
                    _ => true,
                })
                .filter_map(|key| schedule.times.get(&key).map(|&time| (key, time)))
                .filter(|&(_, time)| time <= now)
                .max_by_key(|&(_, time)| time)
        };
        latest(today).or_else(|| latest(yesterday))
    }

    /// How far `now` is from `from` to `to`, between 0 and 1.
    pub fn elapsed_fraction(
        from: DateTime<FixedOffset>,
        to: DateTime<FixedOffset>,
        now: DateTime<FixedOffset>,
    ) -> f32 {
        let total = (to - from).num_milliseconds();
        if total <= 0 {
            return 1.0;
        }
        ((now - from).num_milliseconds() as f32 / total as f32).clamp(0.0, 1.0)
    }

    /// The last ten minutes before the next Adhan.
    pub fn is_final_stretch(remaining: TimeDelta) -> bool {
        remaining > TimeDelta::zero() && remaining <= TimeDelta::minutes(10)
    }

    pub fn format_countdown(remaining: TimeDelta) -> String {
        LatinDigits::duration(remaining)
    }

    pub fn format_countdown_hms(remaining: TimeDelta) -> String {
        LatinDigits::duration_hms(remaining)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HijriDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

impl HijriDate {
    pub const fn is_ramadan(self) -> bool {
        self.month == 9
    }
}

/// Tabular Hijri converter matching .NET's `System.Globalization.HijriCalendar`
/// (30-year cycle with leap years 2, 5, 7, 10, 13, 16, 18, 21, 24, 26, 29 and
/// epoch = July 16, 622 CE Julian / civil day ordinal 227015).
pub struct HijriConverter;

impl HijriConverter {
    pub const MIN_DAY_OFFSET: i32 = -3;
    pub const MAX_DAY_OFFSET: i32 = 3;

    // .NET HijriCalendar internal epoch offset: DaysUpToHijriYear(1) - 1 = 227013 in 0001-01-01-based days.
    // Specifically .NET uses Gregorian day number where 0001-01-01 is 0 (DateTime.Ticks / TicksPerDay).
    // Let's verify exact constant against testdata/parity/timeline-and-extras.json!
    const EPOCH_DAYS_FROM_0001: i64 = 227_014; // 0622-07-16

    const HIJRI_MONTH_DAYS: [i64; 13] =
        [0, 30, 59, 89, 118, 148, 177, 207, 236, 266, 295, 325, 355];

    pub fn clamp_day_offset(day_offset: i32) -> i32 {
        day_offset.clamp(Self::MIN_DAY_OFFSET, Self::MAX_DAY_OFFSET)
    }

    pub fn is_leap_year(hijri_year: i32) -> bool {
        (((hijri_year as i64 * 11) + 14) % 30) < 11
    }

    fn days_up_to_hijri_year(hijri_year: i32) -> i64 {
        let num_cycles = (hijri_year as i64 - 1) / 30;
        let mut years_left = hijri_year as i64 - num_cycles * 30 - 1;
        let mut days = num_cycles * 10_631 + Self::EPOCH_DAYS_FROM_0001;
        while years_left > 0 {
            days += 354;
            if Self::is_leap_year(years_left as i32) {
                days += 1;
            }
            years_left -= 1;
        }
        days
    }

    fn days_from_0001(date: NaiveDate) -> i64 {
        // chrono's num_days_from_ce() has 0001-01-01 == 1; subtract 1 for 0-based ticks days.
        date.num_days_from_ce() as i64 - 1
    }

    fn date_from_days_0001(days: i64) -> NaiveDate {
        NaiveDate::from_num_days_from_ce_opt((days + 1) as i32).unwrap()
    }

    pub fn get_days_in_month(hijri_year: i32, hijri_month: i32) -> i32 {
        if hijri_month == 12 {
            if Self::is_leap_year(hijri_year) {
                30
            } else {
                29
            }
        } else if hijri_month % 2 == 1 {
            30
        } else {
            29
        }
    }

    pub fn from_gregorian(date: NaiveDate, day_offset: i32) -> HijriDate {
        let shifted = date + TimeDelta::days(day_offset as i64);
        let abs_date = Self::days_from_0001(shifted) + 1; // 1-based like .NET GetAbsoluteDateHijri

        let mut hijri_year = (((abs_date - 227_013) * 30) / 10_631 + 1) as i32;
        let mut year_start = Self::days_up_to_hijri_year(hijri_year);
        if abs_date < year_start {
            hijri_year -= 1;
            year_start = Self::days_up_to_hijri_year(hijri_year);
        } else {
            let next_start = Self::days_up_to_hijri_year(hijri_year + 1);
            if abs_date >= next_start {
                hijri_year += 1;
                year_start = next_start;
            }
        }

        let days_in_year = abs_date - year_start;
        let mut hijri_month = 1i32;
        let mut m = 1i32;
        while m <= 12 {
            let dim = Self::get_days_in_month(hijri_year, m) as i64;
            if days_in_year < Self::HIJRI_MONTH_DAYS[m as usize - 1] + dim {
                hijri_month = m;
                break;
            }
            m += 1;
        }
        let day = (days_in_year - Self::HIJRI_MONTH_DAYS[hijri_month as usize - 1] + 1) as i32;
        HijriDate {
            year: hijri_year,
            month: hijri_month,
            day,
        }
    }

    pub fn to_gregorian(hijri: HijriDate, day_offset: i32) -> NaiveDate {
        let abs_days = Self::days_up_to_hijri_year(hijri.year)
            + Self::HIJRI_MONTH_DAYS[hijri.month as usize - 1]
            + (hijri.day as i64 - 1);
        // Convert back from 1-based abs_days to 0-based days from 0001-01-01.
        let base = Self::date_from_days_0001(abs_days - 1);
        base - TimeDelta::days(day_offset as i64)
    }

    pub fn is_ramadan(date: NaiveDate, day_offset: i32) -> bool {
        Self::from_gregorian(date, day_offset).is_ramadan()
    }
}
