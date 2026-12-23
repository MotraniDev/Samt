use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta};
use samt_core::{
    AsrMadhab, CalculationProfile, FridayTimeMode, HighLatitudeRule, HijriConverter, HijriDate,
    KnownLocations, LocationProfile, LocationSource, NotificationChannel, NotificationPlanner,
    NotificationRule, NotificationRulesComposer, PrayerEngine, PrayerEvent, PrayerTimeline,
    QiblaCalculator, RoundMode, SettingsJson, TwilightKind, TwilightRule,
};
use serde::Deserialize;
use uuid::Uuid;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

fn load_json<T: for<'de> Deserialize<'de>>(rel_path: &str) -> T {
    let path = repo_root().join(rel_path);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

fn parse_dt(s: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(s).unwrap_or_else(|e| panic!("invalid RFC3339 '{s}': {e}"))
}

fn parse_date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|e| panic!("invalid date '{s}': {e}"))
}

// --- Kennadsa 31-day baseline CSV ---

#[test]
fn matches_kennadsa_baseline_csv() {
    let path = repo_root().join("testdata/kennadsa/kennadsa-baseline-2025-01.csv");
    let raw = fs::read_to_string(&path).expect("read csv");
    let loc = KnownLocations::kennadsa();
    // The baseline was generated from the bare astronomy (the Windows preset),
    // without the Ministry precautions the Linux Algeria preset now adds.
    let mut profile = samt_core::CalculationMethods::algeria();
    profile.minute_adjustments.clear();
    profile.round_mode = samt_core::RoundMode::NearestMinute;
    let mut rows = 0usize;

    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("date,") {
            continue;
        }
        let cols: Vec<&str> = line.split(',').collect();
        assert_eq!(cols.len(), 7, "unexpected row: {line}");
        let date = parse_date(cols[0]);
        let sched = PrayerEngine::calculate(date, &loc, &profile, None);
        let fmt = |dt: DateTime<FixedOffset>| dt.format("%H:%M").to_string();

        assert_eq!(fmt(sched.fajr()), cols[1], "{date} Fajr");
        assert_eq!(fmt(sched.sunrise()), cols[2], "{date} Sunrise");
        assert_eq!(fmt(sched.dhuhr()), cols[3], "{date} Dhuhr");
        assert_eq!(fmt(sched.asr()), cols[4], "{date} Asr");
        assert_eq!(fmt(sched.maghrib()), cols[5], "{date} Maghrib");
        assert_eq!(fmt(sched.isha()), cols[6], "{date} Isha");
        rows += 1;
    }
    assert_eq!(rows, 31, "expected 31 baseline rows");
}

// --- Expanded PrayerSchedule golden fixtures ---

#[derive(Deserialize)]
struct SchedulesFile {
    cases: Vec<ScheduleCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleCase {
    name: String,
    date: String,
    location: FixtureLocation,
    profile: FixtureProfile,
    raw_times: BTreeMap<String, String>,
    times: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureLocation {
    id: Uuid,
    display_name: String,
    latitude: f64,
    longitude: f64,
    time_zone_id: String,
    iana_time_zone_id: String,
    country_code: Option<String>,
    friday_time_mode: FridayTimeMode,
    fixed_friday_local_time: Option<String>,
    suppress_dhuhr_notifications_on_friday: bool,
    altitude_meters: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureTwilight {
    kind: TwilightKind,
    angle_degrees: f64,
    minutes_after: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureProfile {
    id: String,
    display_name: String,
    fajr_angle_degrees: f64,
    maghrib: FixtureTwilight,
    isha: FixtureTwilight,
    asr_madhab: AsrMadhab,
    high_latitude_rule: HighLatitudeRule,
    round_mode: RoundMode,
    altitude_meters: Option<f64>,
    imsak_offset_minutes: i32,
    minute_adjustments: BTreeMap<String, i32>,
}

#[test]
fn matches_prayer_schedule_golden_fixtures() {
    let file: SchedulesFile = load_json("testdata/parity/prayer-schedules.json");
    assert!(file.cases.len() >= 30, "expected expanded schedule cases");

    for case in file.cases {
        let iana = KnownLocations::to_iana_timezone_id(
            &case.location.time_zone_id,
            case.location.country_code.as_deref(),
        );
        assert_eq!(
            iana, case.location.iana_time_zone_id,
            "{}: IANA TZ",
            case.name
        );

        let fixed_friday = case
            .location
            .fixed_friday_local_time
            .as_deref()
            .map(|s| NaiveTime::parse_from_str(s, "%H:%M:%S").unwrap());
        let loc = LocationProfile {
            id: case.location.id,
            display_name: case.location.display_name,
            latitude: case.location.latitude,
            longitude: case.location.longitude,
            time_zone_id: case.location.time_zone_id,
            source: LocationSource::Manual,
            country_code: case.location.country_code,
            friday_time_mode: case.location.friday_time_mode,
            fixed_friday_local_time: fixed_friday,
            suppress_dhuhr_notifications_on_friday: case
                .location
                .suppress_dhuhr_notifications_on_friday,
            altitude_meters: case.location.altitude_meters,
            extra: BTreeMap::new(),
        };
        let mut adjustments = BTreeMap::new();
        for (k, v) in case.profile.minute_adjustments {
            let ev = PrayerEvent::parse_ignore_case(&k).unwrap();
            adjustments.insert(ev, v);
        }
        let prof = CalculationProfile {
            id: case.profile.id,
            display_name: case.profile.display_name,
            fajr_angle_degrees: case.profile.fajr_angle_degrees,
            maghrib: TwilightRule {
                kind: case.profile.maghrib.kind,
                angle_degrees: case.profile.maghrib.angle_degrees,
                minutes_after: case.profile.maghrib.minutes_after,
            },
            isha: TwilightRule {
                kind: case.profile.isha.kind,
                angle_degrees: case.profile.isha.angle_degrees,
                minutes_after: case.profile.isha.minutes_after,
            },
            asr_madhab: case.profile.asr_madhab,
            high_latitude_rule: case.profile.high_latitude_rule,
            round_mode: case.profile.round_mode,
            altitude_meters: case.profile.altitude_meters,
            imsak_offset_minutes: case.profile.imsak_offset_minutes,
            minute_adjustments: adjustments,
        };

        let date = parse_date(&case.date);
        let sched = PrayerEngine::calculate(date, &loc, &prof, None);

        assert_eq!(
            sched.raw_times.len(),
            case.raw_times.len(),
            "{}: raw count",
            case.name
        );
        for (k, exp) in &case.raw_times {
            let ev = PrayerEvent::parse_ignore_case(k).unwrap();
            let got = sched.raw_times[&ev];
            let exp_dt = parse_dt(exp);
            assert_eq!(
                got, exp_dt,
                "{}: raw {k} mismatch (got {got}, exp {exp_dt})",
                case.name
            );
        }

        assert_eq!(
            sched.times.len(),
            case.times.len(),
            "{}: times count",
            case.name
        );
        for (k, exp) in &case.times {
            let ev = PrayerEvent::parse_ignore_case(k).unwrap();
            let got = sched.times[&ev];
            let exp_dt = parse_dt(exp);
            assert_eq!(
                got, exp_dt,
                "{}: final {k} mismatch (got {got}, exp {exp_dt})",
                case.name
            );
        }
    }
}

// --- NotificationPlanner & Composer golden fixtures ---

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlannerFile {
    plan_cases: Vec<PlanCase>,
    missed_cases: Vec<MissedCase>,
    composer_parse: Vec<ComposerParseCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedPlanned {
    id: String,
    fire_at: String,
    kind: String,
    prayer: String,
    channels: String,
    offset_minutes: Option<i32>,
    fire_at_display_time: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanCase {
    name: String,
    date: String,
    now: String,
    suppress_dhuhr_on_friday: bool,
    schedule_times: BTreeMap<String, String>,
    rules_json: Vec<NotificationRule>,
    expected: Vec<ExpectedPlanned>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MissedCase {
    name: String,
    date: String,
    since: String,
    now: String,
    late_grace_seconds: i64,
    suppress_dhuhr_on_friday: bool,
    schedule_times: BTreeMap<String, String>,
    rules_json: Vec<NotificationRule>,
    expected: Vec<ExpectedPlanned>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComposerParseCase {
    name: String,
    rules_json: Vec<NotificationRule>,
    general_before_minutes: i32,
    before_alerts_enabled: bool,
    start_alerts_enabled: bool,
    before_channels: String,
    start_channels: String,
    before_enabled_prayers: Vec<String>,
    start_enabled_prayers: Vec<String>,
    before_exceptions: BTreeMap<String, Option<i32>>,
}

fn schedule_from_map(date: NaiveDate, map: &BTreeMap<String, String>) -> samt_core::PrayerSchedule {
    let mut times = BTreeMap::new();
    for (k, v) in map {
        times.insert(PrayerEvent::parse_ignore_case(k).unwrap(), parse_dt(v));
    }
    samt_core::PrayerSchedule {
        date,
        location_id: KnownLocations::kennadsa().id,
        calculation_profile_id: "algeria".into(),
        time_zone_id: KnownLocations::ALGERIA_TIMEZONE_ID.into(),
        raw_times: times.clone(),
        times,
    }
}

fn assert_planned_eq(
    case_name: &str,
    got: &[samt_core::PlannedNotification],
    exp: &[ExpectedPlanned],
) {
    assert_eq!(got.len(), exp.len(), "{case_name}: count mismatch");
    for (g, e) in got.iter().zip(exp.iter()) {
        assert_eq!(g.id, e.id, "{case_name}: id");
        assert_eq!(g.fire_at, parse_dt(&e.fire_at), "{case_name}: fire_at");
        assert_eq!(format!("{:?}", g.kind), e.kind, "{case_name}: kind");
        assert_eq!(g.prayer.as_str(), e.prayer, "{case_name}: prayer");
        let exp_ch = NotificationChannel::parse_dotnet_string(&e.channels).unwrap();
        assert_eq!(g.channels, exp_ch, "{case_name}: channels");
        assert_eq!(g.offset_minutes, e.offset_minutes, "{case_name}: offset");
        assert_eq!(
            g.fire_at_display_time(),
            e.fire_at_display_time,
            "{case_name}: display time"
        );
    }
}

#[test]
fn matches_notification_planner_golden_fixtures() {
    let file: PlannerFile = load_json("testdata/parity/notification-planner.json");

    for c in &file.plan_cases {
        let sched = schedule_from_map(parse_date(&c.date), &c.schedule_times);
        let got = NotificationPlanner::plan(
            &sched,
            &c.rules_json,
            parse_dt(&c.now),
            c.suppress_dhuhr_on_friday,
        );
        assert_planned_eq(&c.name, &got, &c.expected);
    }

    for c in &file.missed_cases {
        let sched = schedule_from_map(parse_date(&c.date), &c.schedule_times);
        let got = NotificationPlanner::plan_missed(
            &sched,
            &c.rules_json,
            parse_dt(&c.now),
            parse_dt(&c.since),
            Some(TimeDelta::seconds(c.late_grace_seconds)),
            c.suppress_dhuhr_on_friday,
        );
        assert_planned_eq(&c.name, &got, &c.expected);
    }

    for c in &file.composer_parse {
        let model = NotificationRulesComposer::parse(&c.rules_json);
        assert_eq!(
            model.general_before_minutes, c.general_before_minutes,
            "{}: general min",
            c.name
        );
        assert_eq!(
            model.before_alerts_enabled, c.before_alerts_enabled,
            "{}: before enabled",
            c.name
        );
        assert_eq!(
            model.start_alerts_enabled, c.start_alerts_enabled,
            "{}: start enabled",
            c.name
        );
        assert_eq!(
            model.before_channels,
            NotificationChannel::parse_dotnet_string(&c.before_channels).unwrap(),
            "{}: before channels",
            c.name
        );
        assert_eq!(
            model.start_channels,
            NotificationChannel::parse_dotnet_string(&c.start_channels).unwrap(),
            "{}: start channels",
            c.name
        );
        let got_before: Vec<String> = model
            .before_enabled_prayers
            .iter()
            .map(|p| p.as_str().to_string())
            .collect();
        let got_start: Vec<String> = model
            .start_enabled_prayers
            .iter()
            .map(|p| p.as_str().to_string())
            .collect();
        assert_eq!(
            got_before, c.before_enabled_prayers,
            "{}: before prayers",
            c.name
        );
        assert_eq!(
            got_start, c.start_enabled_prayers,
            "{}: start prayers",
            c.name
        );
        let got_ex: BTreeMap<String, Option<i32>> = model
            .before_exceptions
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), *v))
            .collect();
        assert_eq!(got_ex, c.before_exceptions, "{}: exceptions", c.name);
    }
}

// --- Timeline, HijriConverter, QiblaCalculator golden fixtures ---

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExtrasFile {
    timeline_cases: Vec<TimelineCase>,
    hijri_cases: Vec<HijriCase>,
    qibla_cases: Vec<QiblaCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimelineCase {
    name: String,
    date: String,
    now: String,
    schedule_times: BTreeMap<String, String>,
    expected_event: Option<String>,
    expected_time: Option<String>,
    expected_remaining_seconds: Option<i64>,
    expected_countdown: Option<String>,
    expected_countdown_hms: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HijriCase {
    gregorian: String,
    day_offset: i32,
    hijri_year: i32,
    hijri_month: i32,
    hijri_day: i32,
    is_ramadan: bool,
    round_trip_gregorian: String,
    days_in_month: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QiblaCase {
    name: String,
    latitude: f64,
    longitude: f64,
    bearing_degrees: f64,
    distance_km: f64,
    is_at_kaaba: bool,
    compass_octant_key: String,
}

#[test]
fn matches_timeline_hijri_qibla_golden_fixtures() {
    let file: ExtrasFile = load_json("testdata/parity/timeline-and-extras.json");

    for c in &file.timeline_cases {
        let sched = schedule_from_map(parse_date(&c.date), &c.schedule_times);
        let got = PrayerTimeline::get_next(&sched, parse_dt(&c.now));
        match (got, &c.expected_event) {
            (None, None) => {}
            (Some(n), Some(exp_ev)) => {
                assert_eq!(n.event.as_str(), exp_ev.as_str(), "{}: event", c.name);
                assert_eq!(
                    n.time,
                    parse_dt(c.expected_time.as_ref().unwrap()),
                    "{}: time",
                    c.name
                );
                assert_eq!(
                    Some(n.remaining.num_seconds()),
                    c.expected_remaining_seconds,
                    "{}: secs",
                    c.name
                );
                assert_eq!(
                    Some(PrayerTimeline::format_countdown(n.remaining)),
                    c.expected_countdown,
                    "{}: countdown",
                    c.name
                );
                assert_eq!(
                    Some(PrayerTimeline::format_countdown_hms(n.remaining)),
                    c.expected_countdown_hms,
                    "{}: countdown hms",
                    c.name
                );
            }
            (g, e) => panic!("{}: mismatch got={g:?} exp={e:?}", c.name),
        }
    }

    for c in &file.hijri_cases {
        let d = parse_date(&c.gregorian);
        let h = HijriConverter::from_gregorian(d, c.day_offset);
        assert_eq!(
            h,
            HijriDate {
                year: c.hijri_year,
                month: c.hijri_month,
                day: c.hijri_day
            },
            "from_gregorian({d}, {})",
            c.day_offset
        );
        assert_eq!(
            h.is_ramadan(),
            c.is_ramadan,
            "is_ramadan({d}, {})",
            c.day_offset
        );
        assert_eq!(
            HijriConverter::to_gregorian(h, c.day_offset),
            parse_date(&c.round_trip_gregorian),
            "to_gregorian({h:?}, {})",
            c.day_offset
        );
        assert_eq!(
            HijriConverter::get_days_in_month(c.hijri_year, c.hijri_month),
            c.days_in_month,
            "days_in_month({}, {})",
            c.hijri_year,
            c.hijri_month
        );
    }

    for c in &file.qibla_cases {
        let info = QiblaCalculator::calculate(c.latitude, c.longitude);
        assert_eq!(info.is_at_kaaba, c.is_at_kaaba, "{}: is_at_kaaba", c.name);
        assert!(
            (info.bearing_degrees - c.bearing_degrees).abs() < 1e-6,
            "{}: bearing {} vs {}",
            c.name,
            info.bearing_degrees,
            c.bearing_degrees
        );
        assert!(
            (info.distance_km - c.distance_km).abs() < 1e-6,
            "{}: distance {} vs {}",
            c.name,
            info.distance_km,
            c.distance_km
        );
        assert_eq!(
            QiblaCalculator::compass_octant_key(info.bearing_degrees),
            c.compass_octant_key.as_str(),
            "{}: octant",
            c.name
        );
    }
}

// --- Lossless Windows settings.json round-trip ---

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsRoundtripFile {
    default_settings: serde_json::Value,
    rich_input: serde_json::Value,
    rich_normalized: serde_json::Value,
}

#[test]
fn settings_json_normalizes_and_preserves_windows_fields_losslessly() {
    let file: SettingsRoundtripFile = load_json("testdata/parity/settings-roundtrip.json");

    // 1. Default Windows JSON loads cleanly in Rust.
    let def_raw = serde_json::to_string(&file.default_settings).unwrap();
    let def_parsed = SettingsJson::deserialize(&def_raw).expect("deserialize Windows defaults");
    assert_eq!(def_parsed.locations.len(), 4);
    assert_eq!(def_parsed.language, "ar");

    // 2. Rich Phase 8/9 Windows JSON normalizes identically to Windows and preserves extra fields.
    let rich_raw = serde_json::to_string(&file.rich_input).unwrap();
    let mut rich = SettingsJson::deserialize(&rich_raw).expect("deserialize rich Windows settings");

    assert_eq!(rich.active_calculation_profile_id, "algeria");
    assert_eq!(rich.window_opacity, 0.30);
    assert_eq!(rich.hijri_day_offset, 3);
    assert_eq!(rich.adhan_sound_id, "adhan-alaqsa");
    assert_eq!(rich.default_audio.source, samt_core::AudioSource::Library);
    assert_eq!(rich.locations[0].country_code.as_deref(), Some("DZ"));
    assert_eq!(
        rich.locations[0].time_zone_id,
        KnownLocations::ALGERIA_TIMEZONE_ID
    );

    // Minute adjustments: clamped -500 -> -180, unknown dropped, 0 dropped, fajr canonicalized.
    assert_eq!(rich.minute_adjustments.get("Fajr").copied(), Some(2));
    assert_eq!(rich.minute_adjustments.get("Maghrib").copied(), Some(-180));
    assert!(!rich.minute_adjustments.contains_key("Asr"));
    assert!(!rich.minute_adjustments.contains_key("unknownPrayer"));

    // Legacy Phase 3 toast-only default rules upgraded.
    let start_rule = rich
        .notification_rules
        .iter()
        .find(|r| r.id == NotificationRulesComposer::prayer_start_rule_id())
        .unwrap();
    let before_rule = rich
        .notification_rules
        .iter()
        .find(|r| r.id == NotificationRulesComposer::before_general_rule_id())
        .unwrap();
    assert_eq!(start_rule.channels, NotificationChannel::ALL);
    assert_eq!(
        before_rule.channels,
        NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY)
    );

    // Check promoted typed Phase 8/9 fields match rich_normalized.
    assert_eq!(
        Some(rich.adhkar_morning_time.as_str()),
        file.rich_normalized
            .get("adhkarMorningTime")
            .and_then(|v| v.as_str())
    );
    assert_eq!(
        Some(rich.adhkar_evening_time.as_str()),
        file.rich_normalized
            .get("adhkarEveningTime")
            .and_then(|v| v.as_str())
    );
    assert_eq!(
        Some(rich.adhkar_after_prayer_delay_minutes as i64),
        file.rich_normalized
            .get("adhkarAfterPrayerDelayMinutes")
            .and_then(|v| v.as_i64())
    );
    assert_eq!(
        rich.calendar_country_override.as_deref(),
        file.rich_normalized
            .get("calendarCountryOverride")
            .and_then(|v| v.as_str())
    );
    assert_eq!(
        rich.special_day_muted_ids,
        vec!["islamic.eid_fitr".to_string()]
    );
    assert_eq!(
        rich.calendar_primary_mode,
        samt_core::CalendarPrimaryMode::Gregorian
    );
    assert_eq!(
        rich.calendar_reminder_delivery,
        samt_core::CalendarReminderDelivery::WINDOWS_NOTIFICATION
            .union(samt_core::CalendarReminderDelivery::SILENT_WINDOW)
    );
    assert_eq!(rich.user_calendar_reminders.len(), 1);
    assert_eq!(rich.user_calendar_reminders[0].interval_minutes, 5);
    assert_eq!(
        rich.user_calendar_reminders[0].google_event_id.as_deref(),
        Some("evt_123")
    );

    // Simulate editing a Linux setting and saving back — Phase 8/9 Windows data MUST survive.
    rich.language = "fr".into();
    rich.theme = "night_mosque".into();
    let resaved = SettingsJson::serialize(&rich).unwrap();
    let val: serde_json::Value = serde_json::from_str(&resaved).unwrap();
    assert_eq!(val["userCalendarReminders"][0]["googleEventId"], "evt_123");
    assert_eq!(
        val["googleCalendarLink"]["accountEmail"],
        "user@example.com"
    );
    assert_eq!(
        val["calendarSyncTombstones"][0]["googleEventId"],
        "evt_deleted"
    );
    assert_eq!(val["specialDayRemindersEnabled"], true);
    assert_eq!(val["adhkarSleepTime"], "23:15");
    assert_eq!(
        val["locations"][0]["timeZoneId"],
        KnownLocations::ALGERIA_TIMEZONE_ID
    );
}
