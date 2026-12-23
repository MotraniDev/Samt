//! The calculation presets, checked against published timetables.

use chrono::{NaiveDate, Timelike};
use samt_core::{
    AppSettings, CalculationMethods, KnownLocations, LocationProfile, PrayerEngine, PrayerEvent,
    TwilightKind,
};

fn minutes(hm: &str) -> i64 {
    let (h, m) = hm.split_once(':').unwrap();
    h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()
}

fn city(lat: f64, lon: f64) -> LocationProfile {
    let mut loc = KnownLocations::kennadsa();
    loc.latitude = lat;
    loc.longitude = lon;
    loc
}

#[test]
fn algeria_matches_the_ministry_timetable() {
    let raw = include_str!("../../../../testdata/algeria/marw-1448-samples.csv");
    let profile = CalculationMethods::algeria();
    let mut rows = 0;
    for line in raw
        .lines()
        .filter(|l| !l.starts_with(['#']) && !l.starts_with("city,"))
    {
        let c: Vec<&str> = line.split(',').collect();
        let loc = match c[0] {
            "alger" => city(36.7538, 3.0588),
            "adrar" => city(27.8743, -0.2939),
            other => panic!("unknown city {other}"),
        };
        let date = NaiveDate::parse_from_str(c[1], "%Y-%m-%d").unwrap();
        let s = PrayerEngine::calculate(date, &loc, &profile, None);
        let ours = [
            s.fajr(),
            s.sunrise(),
            s.dhuhr(),
            s.asr(),
            s.maghrib(),
            s.isha(),
        ];
        for (i, t) in ours.iter().enumerate() {
            let late = i64::from(t.hour() * 60 + t.minute()) - minutes(c[2 + i]);
            // Maghrib is when the fast ends: it must never be early.
            let allowed = if i == 4 { 0..=2 } else { -1..=1 };
            assert!(
                allowed.contains(&late),
                "{line}: column {i} is {late:+} min"
            );
        }
        rows += 1;
    }
    assert_eq!(rows, 22);
}

#[test]
fn every_method_is_offered_once_with_its_published_angles() {
    // id, Fajr angle, Isha: angle in degrees, or minutes after sunset.
    let angle = TwilightKind::Angle;
    let after = TwilightKind::MinutesAfter;
    let expected = [
        ("algeria", 18.0, angle, 17.0),
        ("mwl", 18.0, angle, 17.0),
        ("isna", 15.0, angle, 15.0),
        ("egypt", 19.5, angle, 17.5),
        ("umm_al_qura", 18.5, after, 90.0),
        ("karachi", 18.0, angle, 18.0),
        ("tunisia", 18.0, angle, 18.0),
        ("morocco", 19.0, angle, 17.0),
        ("jordan", 18.0, angle, 18.0),
        ("kuwait", 18.0, angle, 17.5),
        ("qatar", 18.0, after, 90.0),
        ("dubai", 18.2, angle, 18.2),
        ("gulf", 19.5, after, 90.0),
        ("turkey", 18.0, angle, 17.0),
        ("france", 12.0, angle, 12.0),
        ("russia", 16.0, angle, 15.0),
        ("portugal", 18.0, after, 80.0),
        ("singapore", 20.0, angle, 18.0),
        ("jakim", 20.0, angle, 18.0),
        ("kemenag", 20.0, angle, 18.0),
        ("tehran", 17.7, angle, 14.0),
        ("jafari", 16.0, angle, 14.0),
    ];
    let presets = CalculationMethods::all_presets();
    assert_eq!(presets.len(), expected.len());
    for (preset, (id, fajr, kind, isha)) in presets.iter().zip(expected) {
        assert_eq!(preset.id, id);
        assert_eq!(preset.fajr_angle_degrees, fajr, "{id} Fajr");
        assert_eq!(preset.isha.kind, kind, "{id} Isha kind");
        let value = if kind == after {
            f64::from(preset.isha.minutes_after)
        } else {
            preset.isha.angle_degrees
        };
        assert_eq!(value, isha, "{id} Isha");
        assert_eq!(CalculationMethods::get_by_id(id).id, id);
    }
}

#[test]
fn umm_al_qura_waits_two_hours_for_isha_in_ramadan() {
    let loc = city(21.4225, 39.8262);
    let gap = |date: &str, id: &str| {
        let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
        let s = PrayerEngine::calculate(date, &loc, &CalculationMethods::get_by_id(id), None);
        (s.isha() - s.maghrib()).num_minutes()
    };
    assert_eq!(gap("2027-02-19", "umm_al_qura"), 120);
    assert_eq!(gap("2027-01-19", "umm_al_qura"), 90);
    assert_eq!(gap("2027-02-19", "qatar"), 90);
}

#[test]
fn user_minute_adjustments_add_to_the_method_ones() {
    let mut settings = samt_core::SettingsJson::create_default();
    let preset = CalculationMethods::algeria().get_adjustment(PrayerEvent::Maghrib);
    settings.minute_adjustments.insert("Maghrib".into(), 2);
    let profile: samt_core::CalculationProfile = settings.get_active_calculation_profile();
    assert_eq!(profile.get_adjustment(PrayerEvent::Maghrib), preset + 2);
    let _: &AppSettings = &settings;
}
