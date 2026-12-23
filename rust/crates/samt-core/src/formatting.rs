use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta, Timelike};

/// App rule: always use Western (Latin) digits `0–9` for times and numbers,
/// even when the UI language is Arabic (RTL). Mirrors `Samt.Core.Formatting.LatinDigits`.
pub struct LatinDigits;

impl LatinDigits {
    pub fn ensure_latin(input: &str) -> String {
        if !Self::contains_indic_digits(input) {
            return input.to_string();
        }
        input
            .chars()
            .map(|ch| match ch {
                '\u{0660}'..='\u{0669}' => {
                    char::from_u32('0' as u32 + (ch as u32 - 0x0660)).unwrap()
                }
                '\u{06F0}'..='\u{06F9}' => {
                    char::from_u32('0' as u32 + (ch as u32 - 0x06F0)).unwrap()
                }
                other => other,
            })
            .collect()
    }

    pub fn contains_indic_digits(input: &str) -> bool {
        input
            .chars()
            .any(|ch| matches!(ch, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}'))
    }

    pub fn time_hm(dt: DateTime<FixedOffset>) -> String {
        format!("{:02}:{:02}", dt.hour(), dt.minute())
    }

    pub fn time_hms(dt: DateTime<FixedOffset>) -> String {
        format!("{:02}:{:02}:{:02}", dt.hour(), dt.minute(), dt.second())
    }

    pub fn naive_time_hm(t: NaiveTime) -> String {
        format!("{:02}:{:02}", t.hour(), t.minute())
    }

    pub fn naive_time_hms(t: NaiveTime) -> String {
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    }

    pub fn duration(value: TimeDelta) -> String {
        let secs = value.num_seconds().max(0);
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        if hours >= 1 {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }

    pub fn duration_hms(value: TimeDelta) -> String {
        let secs = value.num_seconds().max(0);
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }

    pub fn date_iso(date: NaiveDate) -> String {
        date.format("%Y-%m-%d").to_string()
    }

    pub fn hijri(day: i32, month_name: &str, year: i32) -> String {
        Self::ensure_latin(&format!("{day} {month_name} {year}"))
    }

    pub fn number_f64(value: f64, decimals: usize) -> String {
        Self::ensure_latin(&format!("{value:.decimals$}"))
    }
}
