use std::collections::BTreeSet;
use std::sync::OnceLock;

use chrono::{
    DateTime, Datelike, FixedOffset, LocalResult, NaiveDate, NaiveTime, TimeDelta, TimeZone,
};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::AppSettings;
use crate::time::{HijriConverter, HijriDate};

/// Origin of a special-day definition in the offline catalogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpecialDaySource {
    Islamic = 0,
    Country = 1,
}

/// Combined sources present on one civil date after resolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpecialDaySources(u8);

impl SpecialDaySources {
    pub const NONE: Self = Self(0);
    pub const ISLAMIC: Self = Self(1);
    pub const COUNTRY: Self = Self(2);
    pub const BOTH: Self = Self(3);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// Grid / toast mark derived from `SpecialDaySources`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpecialDayMark {
    None = 0,
    Islamic = 1,
    Country = 2,
    Both = 3,
}

/// One offline catalog entry (Islamic Hijri anchor or country Gregorian month/day).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecialDayDefinition {
    pub id: &'static str,
    pub source: SpecialDaySource,
    pub display_key: &'static str,
    pub is_commonly_observed: bool,
    pub hijri_month: Option<i32>,
    pub hijri_day: Option<i32>,
    pub gregorian_month: Option<u32>,
    pub gregorian_day: Option<u32>,
}

/// One civil date after collapsing all matching definitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSpecialDay {
    pub civil_date: NaiveDate,
    pub hijri_date: HijriDate,
    pub definition_ids: Vec<&'static str>,
    pub display_keys: Vec<&'static str>,
    pub sources: SpecialDaySources,
    pub definitions: Vec<&'static SpecialDayDefinition>,
}

impl ResolvedSpecialDay {
    pub fn primary_definition_id(&self) -> &'static str {
        self.definition_ids[0]
    }

    pub fn primary_display_key(&self) -> &'static str {
        self.display_keys[0]
    }

    pub fn mark(&self) -> SpecialDayMark {
        if self.sources == SpecialDaySources::BOTH {
            SpecialDayMark::Both
        } else if self.sources == SpecialDaySources::ISLAMIC {
            SpecialDayMark::Islamic
        } else if self.sources == SpecialDaySources::COUNTRY {
            SpecialDayMark::Country
        } else {
            SpecialDayMark::None
        }
    }
}

/// One cell in a Hijri-month grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HijriMonthCell {
    pub hijri: HijriDate,
    pub civil_date: NaiveDate,
    pub special_day: Option<ResolvedSpecialDay>,
}

impl HijriMonthCell {
    pub const fn is_ramadan(&self) -> bool {
        self.hijri.is_ramadan()
    }

    pub fn mark(&self) -> SpecialDayMark {
        self.special_day
            .as_ref()
            .map(ResolvedSpecialDay::mark)
            .unwrap_or(SpecialDayMark::None)
    }
}

/// Offline country holiday package (civil Gregorian anchors).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountryCalendarPackage {
    pub country_code: &'static str,
    pub definitions: Vec<SpecialDayDefinition>,
}

const fn islamic_def(
    id: &'static str,
    display_key: &'static str,
    month: i32,
    day: i32,
    commonly_observed: bool,
) -> SpecialDayDefinition {
    SpecialDayDefinition {
        id,
        source: SpecialDaySource::Islamic,
        display_key,
        is_commonly_observed: commonly_observed,
        hijri_month: Some(month),
        hijri_day: Some(day),
        gregorian_month: None,
        gregorian_day: None,
    }
}

const fn country_def(
    id: &'static str,
    display_key: &'static str,
    month: u32,
    day: u32,
) -> SpecialDayDefinition {
    SpecialDayDefinition {
        id,
        source: SpecialDaySource::Country,
        display_key,
        is_commonly_observed: false,
        hijri_month: None,
        hijri_day: None,
        gregorian_month: Some(month),
        gregorian_day: Some(day),
    }
}

/// Lean universal Islamic observances matching `Samt.Core.Calendar.IslamicObservanceCatalog`.
pub struct IslamicObservanceCatalog;

impl IslamicObservanceCatalog {
    pub const ALL: &'static [SpecialDayDefinition] = &[
        islamic_def(
            "islamic.new_year",
            "SpecialDay.islamic.new_year",
            1,
            1,
            false,
        ),
        islamic_def("islamic.ashura", "SpecialDay.islamic.ashura", 1, 10, false),
        islamic_def("islamic.mawlid", "SpecialDay.islamic.mawlid", 3, 12, true),
        islamic_def(
            "islamic.isra_miraj",
            "SpecialDay.islamic.isra_miraj",
            7,
            27,
            true,
        ),
        islamic_def(
            "islamic.mid_shaban",
            "SpecialDay.islamic.mid_shaban",
            8,
            15,
            true,
        ),
        islamic_def(
            "islamic.ramadan_start",
            "SpecialDay.islamic.ramadan_start",
            9,
            1,
            false,
        ),
        islamic_def(
            "islamic.laylat_al_qadr_marker",
            "SpecialDay.islamic.laylat_al_qadr_marker",
            9,
            27,
            true,
        ),
        islamic_def(
            "islamic.eid_fitr",
            "SpecialDay.islamic.eid_fitr",
            10,
            1,
            false,
        ),
        islamic_def("islamic.arafah", "SpecialDay.islamic.arafah", 12, 9, false),
        islamic_def(
            "islamic.eid_adha",
            "SpecialDay.islamic.eid_adha",
            12,
            10,
            false,
        ),
        islamic_def(
            "islamic.tashreeq_11",
            "SpecialDay.islamic.tashreeq_11",
            12,
            11,
            false,
        ),
        islamic_def(
            "islamic.tashreeq_12",
            "SpecialDay.islamic.tashreeq_12",
            12,
            12,
            false,
        ),
        islamic_def(
            "islamic.tashreeq_13",
            "SpecialDay.islamic.tashreeq_13",
            12,
            13,
            false,
        ),
    ];

    pub fn all() -> &'static [SpecialDayDefinition] {
        Self::ALL
    }

    pub fn try_get(id: &str) -> Option<&'static SpecialDayDefinition> {
        Self::ALL.iter().find(|d| d.id.eq_ignore_ascii_case(id))
    }
}

/// Offline calendar country packages matching `Samt.Core.Calendar.CountryCalendarCatalog`.
pub struct CountryCalendarCatalog;

impl CountryCalendarCatalog {
    pub const ALGERIA_COUNTRY_CODE: &'static str = "DZ";

    pub fn all() -> &'static [CountryCalendarPackage] {
        static PACKAGES: OnceLock<Vec<CountryCalendarPackage>> = OnceLock::new();
        PACKAGES.get_or_init(|| {
            vec![CountryCalendarPackage {
                country_code: Self::ALGERIA_COUNTRY_CODE,
                definitions: vec![
                    country_def("dz.new_year", "SpecialDay.dz.new_year", 1, 1),
                    country_def("dz.yennayer", "SpecialDay.dz.yennayer", 1, 12),
                    country_def("dz.labour", "SpecialDay.dz.labour", 5, 1),
                    country_def("dz.independence", "SpecialDay.dz.independence", 7, 5),
                    country_def("dz.revolution", "SpecialDay.dz.revolution", 11, 1),
                ],
            }]
        })
    }

    pub fn try_get(country_code: Option<&str>) -> Option<&'static CountryCalendarPackage> {
        let code = country_code?.trim();
        if code.is_empty() {
            return None;
        }
        Self::all()
            .iter()
            .find(|p| p.country_code.eq_ignore_ascii_case(code))
    }

    pub fn get_or_default(country_code: Option<&str>) -> &'static CountryCalendarPackage {
        Self::try_get(country_code).unwrap_or(&Self::all()[0])
    }
}

/// Resolves the effective calendar country code (override -> location -> DZ default).
pub struct CalendarCountryResolver;

impl CalendarCountryResolver {
    pub const DEFAULT_COUNTRY_CODE: &'static str = CountryCalendarCatalog::ALGERIA_COUNTRY_CODE;

    pub fn resolve(country_override: Option<&str>, location_country_code: Option<&str>) -> String {
        if let Some(code) = country_override
            && !code.trim().is_empty()
        {
            return code.trim().to_ascii_uppercase();
        }
        if let Some(code) = location_country_code
            && !code.trim().is_empty()
        {
            return code.trim().to_ascii_uppercase();
        }
        Self::DEFAULT_COUNTRY_CODE.to_string()
    }
}

/// Resolves special days for a civil date or Hijri month from offline catalogs.
pub struct SpecialDayResolver;

impl SpecialDayResolver {
    pub fn for_civil_date(
        civil_date: NaiveDate,
        day_offset: i32,
        country_code: Option<&str>,
    ) -> Option<ResolvedSpecialDay> {
        let offset = HijriConverter::clamp_day_offset(day_offset);
        let hijri = HijriConverter::from_gregorian(civil_date, offset);
        let mut matches: Vec<&'static SpecialDayDefinition> = Vec::new();

        for def in IslamicObservanceCatalog::all() {
            if def.hijri_month == Some(hijri.month) && def.hijri_day == Some(hijri.day) {
                matches.push(def);
            }
        }
        let package = CountryCalendarCatalog::get_or_default(country_code);
        for def in &package.definitions {
            if def.gregorian_month == Some(civil_date.month())
                && def.gregorian_day == Some(civil_date.day())
            {
                matches.push(def);
            }
        }
        if matches.is_empty() {
            return None;
        }
        // Islamic first, then country; ordinal id order within source.
        matches.sort_by(|a, b| {
            let sa = if a.source == SpecialDaySource::Islamic {
                0
            } else {
                1
            };
            let sb = if b.source == SpecialDaySource::Islamic {
                0
            } else {
                1
            };
            sa.cmp(&sb).then_with(|| a.id.cmp(b.id))
        });

        let mut sources = SpecialDaySources::NONE;
        for def in &matches {
            sources = sources.union(match def.source {
                SpecialDaySource::Islamic => SpecialDaySources::ISLAMIC,
                SpecialDaySource::Country => SpecialDaySources::COUNTRY,
            });
        }
        let definition_ids = matches.iter().map(|d| d.id).collect();
        let display_keys = matches.iter().map(|d| d.display_key).collect();

        Some(ResolvedSpecialDay {
            civil_date,
            hijri_date: hijri,
            definition_ids,
            display_keys,
            sources,
            definitions: matches,
        })
    }

    pub fn for_hijri_month(
        hijri_year: i32,
        hijri_month: i32,
        day_offset: i32,
        country_code: Option<&str>,
    ) -> Vec<HijriMonthCell> {
        if !(1..=12).contains(&hijri_month) {
            return Vec::new();
        }
        let offset = HijriConverter::clamp_day_offset(day_offset);
        let day_count = HijriConverter::get_days_in_month(hijri_year, hijri_month);
        let mut cells = Vec::with_capacity(day_count as usize);
        for day in 1..=day_count {
            let hijri = HijriDate {
                year: hijri_year,
                month: hijri_month,
                day,
            };
            let civil = HijriConverter::to_gregorian(hijri, offset);
            let special_day = Self::for_civil_date(civil, offset, country_code);
            cells.push(HijriMonthCell {
                hijri,
                civil_date: civil,
                special_day,
            });
        }
        cells
    }
}

fn local_naive_to_fixed(tz: Tz, local_dt: chrono::NaiveDateTime) -> DateTime<FixedOffset> {
    match tz.from_local_datetime(&local_dt) {
        LocalResult::Single(dt) => dt.fixed_offset(),
        LocalResult::Ambiguous(a, _) => a.fixed_offset(),
        LocalResult::None => {
            let shifted = local_dt + TimeDelta::hours(1);
            match tz.from_local_datetime(&shifted) {
                LocalResult::Single(dt) => dt.fixed_offset(),
                LocalResult::Ambiguous(a, _) => a.fixed_offset(),
                LocalResult::None => local_dt.and_utc().fixed_offset(),
            }
        }
    }
}

fn parse_clock_time(raw: &str) -> NaiveTime {
    let trimmed = raw.trim();
    for fmt in ["%H:%M:%S", "%H:%M", "%-H:%M", "%-H:%M:%S"] {
        if let Ok(t) = NaiveTime::parse_from_str(trimmed, fmt) {
            return t;
        }
    }
    NaiveTime::from_hms_opt(9, 0, 0).unwrap()
}

/// One toast-only special-day fire opportunity matching `Samt.Core.Calendar.PlannedSpecialDayReminder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedSpecialDayReminder {
    pub id: String,
    pub fire_at: DateTime<FixedOffset>,
    pub civil_date: NaiveDate,
    pub primary_display_key: &'static str,
    pub definition_ids: Vec<&'static str>,
    pub display_keys: Vec<&'static str>,
    pub sources: SpecialDaySources,
}

/// Sibling planner for special-day reminders (ADR 0002).
pub struct SpecialDayReminderPlanner;

impl SpecialDayReminderPlanner {
    pub fn plan(
        now: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
        country_code: Option<&str>,
    ) -> Vec<PlannedSpecialDayReminder> {
        let mut out: Vec<_> = Self::build_eligible(now, settings, location_tz, country_code)
            .into_iter()
            .filter(|r| r.fire_at > now)
            .collect();
        out.sort_by_key(|r| r.fire_at);
        out
    }

    pub fn plan_missed(
        now: DateTime<FixedOffset>,
        since: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
        late_grace: Option<TimeDelta>,
        country_code: Option<&str>,
    ) -> Vec<PlannedSpecialDayReminder> {
        let grace = late_grace.unwrap_or_else(|| TimeDelta::minutes(2));
        let upper = now - grace;
        if upper <= since {
            return Vec::new();
        }
        let mut out: Vec<_> = Self::build_eligible(now, settings, location_tz, country_code)
            .into_iter()
            .filter(|r| r.fire_at > since && r.fire_at <= upper)
            .collect();
        out.sort_by_key(|r| r.fire_at);
        out
    }

    fn build_eligible(
        now: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
        country_code: Option<&str>,
    ) -> Vec<PlannedSpecialDayReminder> {
        if !settings.special_day_reminders_enabled {
            return Vec::new();
        }
        if !settings.special_day_islamic_set_enabled && !settings.special_day_country_set_enabled {
            return Vec::new();
        }
        let local_now = now.with_timezone(&location_tz);
        let civil_today = local_now.date_naive();
        let offset = HijriConverter::clamp_day_offset(settings.hijri_day_offset);
        let effective_country = country_code.map(ToString::to_string).unwrap_or_else(|| {
            CalendarCountryResolver::resolve(
                settings.calendar_country_override.as_deref(),
                settings
                    .get_active_location()
                    .and_then(|l| l.country_code.as_deref()),
            )
        });

        let Some(day) =
            SpecialDayResolver::for_civil_date(civil_today, offset, Some(&effective_country))
        else {
            return Vec::new();
        };

        let muted: BTreeSet<String> = settings
            .special_day_muted_ids
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();

        let contributing: Vec<&'static SpecialDayDefinition> = day
            .definitions
            .into_iter()
            .filter(|d| !muted.contains(&d.id.to_ascii_lowercase()))
            .filter(|d| match d.source {
                SpecialDaySource::Islamic => settings.special_day_islamic_set_enabled,
                SpecialDaySource::Country => settings.special_day_country_set_enabled,
            })
            .collect();

        if contributing.is_empty() {
            return Vec::new();
        }

        let clock = parse_clock_time(&settings.special_day_reminder_time);
        let fire_at = local_naive_to_fixed(location_tz, civil_today.and_time(clock));

        let mut sources = SpecialDaySources::NONE;
        for def in &contributing {
            sources = sources.union(match def.source {
                SpecialDaySource::Islamic => SpecialDaySources::ISLAMIC,
                SpecialDaySource::Country => SpecialDaySources::COUNTRY,
            });
        }
        let primary = contributing[0];
        let civil_key = civil_today.format("%Y-%m-%d").to_string();

        vec![PlannedSpecialDayReminder {
            id: format!("special:{civil_key}:{}", primary.id),
            fire_at,
            civil_date: civil_today,
            primary_display_key: primary.display_key,
            definition_ids: contributing.iter().map(|d| d.id).collect(),
            display_keys: contributing.iter().map(|d| d.display_key).collect(),
            sources,
        }]
    }
}

/// One fire of a user calendar reminder matching `Samt.Core.Calendar.PlannedUserCalendarReminder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedUserCalendarReminder {
    pub id: String,
    pub reminder_id: Uuid,
    pub fire_at: DateTime<FixedOffset>,
    pub title: String,
    pub note: String,
    pub occurrence_index: i32,
    pub occurrence_count: i32,
}

/// Expands user calendar reminders into fire times for the civil day of `now`.
pub struct UserCalendarReminderPlanner;

impl UserCalendarReminderPlanner {
    pub fn plan(
        now: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
    ) -> Vec<PlannedUserCalendarReminder> {
        let mut out: Vec<_> = Self::build(now, settings, location_tz)
            .into_iter()
            .filter(|r| r.fire_at > now)
            .collect();
        out.sort_by_key(|r| r.fire_at);
        out
    }

    pub fn plan_missed(
        now: DateTime<FixedOffset>,
        since: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
        late_grace: Option<TimeDelta>,
    ) -> Vec<PlannedUserCalendarReminder> {
        let grace = late_grace.unwrap_or_else(|| TimeDelta::minutes(2));
        let upper = now - grace;
        if upper <= since {
            return Vec::new();
        }
        let mut out: Vec<_> = Self::build(now, settings, location_tz)
            .into_iter()
            .filter(|r| r.fire_at > since && r.fire_at <= upper)
            .collect();
        out.sort_by_key(|r| r.fire_at);
        out
    }

    fn build(
        now: DateTime<FixedOffset>,
        settings: &AppSettings,
        location_tz: Tz,
    ) -> Vec<PlannedUserCalendarReminder> {
        if settings.user_calendar_reminders.is_empty() {
            return Vec::new();
        }
        let local_now = now.with_timezone(&location_tz);
        let civil_today = local_now.date_naive();
        let mut results = Vec::new();

        for reminder in &settings.user_calendar_reminders {
            if !reminder.enabled || reminder.civil_date != civil_today {
                continue;
            }
            let title = reminder.title.trim();
            if title.is_empty() {
                continue;
            }
            let note = reminder.note.trim().to_string();
            let clock = parse_clock_time(&reminder.time);
            let count = reminder.repeat_count.clamp(1, 20);
            let mut interval = reminder.interval_minutes.clamp(0, 1440);
            if count > 1 && interval <= 0 {
                interval = 5;
            }
            let id_simple = reminder.id.simple().to_string();

            for i in 0..count {
                let offset_mins = if i == 0 {
                    0
                } else {
                    (interval as i64) * (i as i64)
                };
                let local_dt = civil_today.and_time(clock) + TimeDelta::minutes(offset_mins);
                let fire_at = local_naive_to_fixed(location_tz, local_dt);
                results.push(PlannedUserCalendarReminder {
                    id: format!("user:{id_simple}:{i}"),
                    reminder_id: reminder.id,
                    fire_at,
                    title: title.to_string(),
                    note: note.clone(),
                    occurrence_index: i + 1,
                    occurrence_count: count,
                });
            }
        }

        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::UserCalendarReminder;
    use crate::storage::SettingsJson;

    #[test]
    fn catalogs_have_expected_counts() {
        assert_eq!(IslamicObservanceCatalog::all().len(), 13);
        let dz = CountryCalendarCatalog::get_or_default(Some("xx"));
        assert_eq!(dz.country_code, "DZ");
        assert_eq!(dz.definitions.len(), 5);
        assert_eq!(
            CalendarCountryResolver::resolve(Some(" dz "), Some("FR")),
            "DZ"
        );
        assert_eq!(CalendarCountryResolver::resolve(None, Some("fr")), "FR");
        assert_eq!(CalendarCountryResolver::resolve(None, None), "DZ");
    }

    #[test]
    fn resolver_orders_islamic_before_country_and_builds_hijri_month() {
        // Test Hijri month cells across offset -1..=1
        let cells = SpecialDayResolver::for_hijri_month(1448, 9, 0, Some("DZ"));
        assert_eq!(cells.len(), 30);
        assert!(cells[0].is_ramadan());
        assert_eq!(
            cells[0]
                .special_day
                .as_ref()
                .map(|d| d.primary_definition_id()),
            Some("islamic.ramadan_start")
        );

        // Verify Algeria civil day (July 5 Independence Day)
        let july5 = NaiveDate::from_ymd_opt(2026, 7, 5).unwrap();
        let resolved = SpecialDayResolver::for_civil_date(july5, 0, Some("DZ")).unwrap();
        assert!(resolved.definition_ids.contains(&"dz.independence"));
    }

    #[test]
    fn special_day_planner_respects_sets_mutes_and_missed_window() {
        let mut settings = SettingsJson::create_default();
        settings.special_day_reminders_enabled = true;
        settings.special_day_islamic_set_enabled = true;
        settings.special_day_country_set_enabled = true;
        settings.special_day_reminder_time = "09:00".into();

        let tz = chrono_tz::Africa::Algiers;
        let july5_morning = tz
            .with_ymd_and_hms(2026, 7, 5, 8, 0, 0)
            .single()
            .unwrap()
            .fixed_offset();
        let planned = SpecialDayReminderPlanner::plan(july5_morning, &settings, tz, None);
        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].id, "special:2026-07-05:dz.independence");

        // Muting drops it.
        settings.special_day_muted_ids = vec!["DZ.INDEPENDENCE".into()];
        assert!(SpecialDayReminderPlanner::plan(july5_morning, &settings, tz, None).is_empty());

        // Missed window detects 09:00 when resuming at 10:00 from 08:00.
        settings.special_day_muted_ids.clear();
        let july5_late = tz
            .with_ymd_and_hms(2026, 7, 5, 10, 0, 0)
            .single()
            .unwrap()
            .fixed_offset();
        let missed = SpecialDayReminderPlanner::plan_missed(
            july5_late,
            july5_morning,
            &settings,
            tz,
            Some(TimeDelta::minutes(2)),
            None,
        );
        assert_eq!(missed.len(), 1);
    }

    #[test]
    fn user_calendar_reminder_expands_repeats_with_simple_uuid() {
        let mut settings = SettingsJson::create_default();
        let id = Uuid::parse_str("e1111111-1111-4111-8111-111111111111").unwrap();
        settings.user_calendar_reminders.push(UserCalendarReminder {
            id,
            title: "  Test  ".into(),
            note: " Note ".into(),
            civil_date: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
            time: "10:00".into(),
            repeat_count: 3,
            interval_minutes: 0, // becomes 5
            enabled: true,
            google_event_id: None,
            local_updated_utc: None,
            last_synced_utc: None,
            extra: Default::default(),
        });

        let tz = chrono_tz::Africa::Algiers;
        let now = tz
            .with_ymd_and_hms(2026, 12, 25, 9, 0, 0)
            .single()
            .unwrap()
            .fixed_offset();
        let planned = UserCalendarReminderPlanner::plan(now, &settings, tz);
        assert_eq!(planned.len(), 3);
        assert_eq!(planned[0].id, "user:e1111111111141118111111111111111:0");
        assert_eq!(
            planned[1].fire_at - planned[0].fire_at,
            TimeDelta::minutes(5)
        );
        assert_eq!(planned[2].occurrence_index, 3);
        assert_eq!(planned[2].occurrence_count, 3);
    }
}
