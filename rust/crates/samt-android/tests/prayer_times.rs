//! Prayer times asked through the bridge, against the published and parity tables.

mod common;

use common::{Home, data};
use serde_json::{Value, json};

/// Saves a typed location and method the way the app does, and returns the file.
fn home_at(latitude: f64, longitude: f64, time_zone: &str, method: &str) -> Home {
    let home = Home::new();
    data(
        "settings.saveLocation",
        json!({ "path": home.path(), "name": "test", "latitude": latitude.to_string(),
                "longitude": longitude.to_string(), "timeZoneId": time_zone }),
    );
    data(
        "settings.update",
        json!({ "path": home.path(), "method": method }),
    );
    home
}

fn times_on(home: &Home, date: &str) -> Value {
    data(
        "prayer.times",
        json!({ "path": home.path(), "date": date, "days": 1 }),
    )[0]["times"]
        .clone()
}

fn minutes(hm: &str) -> i64 {
    let (h, m) = hm.split_once(':').unwrap();
    h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()
}

#[test]
fn algeria_matches_the_ministry_timetable() {
    let raw = include_str!("../../../../testdata/algeria/marw-1448-samples.csv");
    let alger = home_at(36.7538, 3.0588, "Africa/Algiers", "algeria");
    let adrar = home_at(27.8743, -0.2939, "Africa/Algiers", "algeria");
    let mut rows = 0;
    for line in raw
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("city,"))
    {
        let cells: Vec<&str> = line.split(',').collect();
        let home = match cells[0] {
            "alger" => &alger,
            "adrar" => &adrar,
            other => panic!("unknown city {other}"),
        };
        let times = times_on(home, cells[1]);
        for (i, event) in ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"]
            .iter()
            .enumerate()
        {
            let late = minutes(times[event].as_str().unwrap()) - minutes(cells[2 + i]);
            // Maghrib is when the fast ends: it must never be early.
            let allowed = if *event == "Maghrib" { 0..=2 } else { -1..=1 };
            assert!(allowed.contains(&late), "{line}: {event} is {late:+} min");
        }
        rows += 1;
    }
    assert_eq!(rows, 22);
}

/// The parity cases a user can set up: a preset method exactly as shipped. The fixtures'
/// Algeria cases use the bare Windows angles, which the Algeria preset replaced.
#[test]
fn presets_match_the_desktop_parity_fixtures() {
    let file: Value = serde_json::from_str(include_str!(
        "../../../../testdata/parity/prayer-schedules.json"
    ))
    .unwrap();
    let mut checked = 0;
    for case in file["cases"].as_array().unwrap() {
        let (profile, location) = (&case["profile"], &case["location"]);
        let method = profile["id"].as_str().unwrap();
        let shipped = method != "algeria"
            && method != "custom"
            && profile["asrMadhab"] == "Standard"
            && profile["highLatitudeRule"] == "AngleBased"
            && profile["roundMode"] == "NearestMinute"
            && location["altitudeMeters"].is_null();
        if !shipped {
            continue;
        }
        let home = home_at(
            location["latitude"].as_f64().unwrap(),
            location["longitude"].as_f64().unwrap(),
            location["ianaTimeZoneId"].as_str().unwrap(),
            method,
        );
        let times = times_on(&home, case["date"].as_str().unwrap());
        for (event, expected) in case["times"].as_object().unwrap() {
            // "2025-01-15T06:44:00+01:00" → "06:44"
            let expected = &expected.as_str().unwrap()[11..16];
            assert_eq!(times[event], expected, "{} {event}", case["name"]);
        }
        checked += 1;
    }
    assert_eq!(checked, 23);
}

#[test]
fn asr_madhab_and_minute_offsets_change_the_times() {
    let home = home_at(36.7538, 3.0588, "Africa/Algiers", "algeria");
    let before = times_on(&home, "2027-01-08");
    data(
        "settings.update",
        json!({ "path": home.path(), "asrMadhab": "Hanafi", "adjustments": { "Fajr": 3 } }),
    );
    let after = times_on(&home, "2027-01-08");
    assert!(
        minutes(after["Asr"].as_str().unwrap()) > minutes(before["Asr"].as_str().unwrap()) + 20
    );
    assert_eq!(
        minutes(after["Fajr"].as_str().unwrap()),
        minutes(before["Fajr"].as_str().unwrap()) + 3
    );
}
