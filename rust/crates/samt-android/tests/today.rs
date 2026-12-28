//! `prayer.day`: what the Today screen shows at a given moment.

mod common;

use chrono::DateTime;
use common::{Home, data};
use serde_json::{Value, json};

fn at(rfc3339: &str) -> i64 {
    DateTime::parse_from_rfc3339(rfc3339)
        .unwrap()
        .timestamp_millis()
}

fn day(home: &Home, now: &str) -> Value {
    data(
        "prayer.day",
        json!({ "path": home.path(), "nowMs": at(now) }),
    )
}

fn events(day: &Value) -> Vec<&str> {
    day["times"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["event"].as_str().unwrap())
        .collect()
}

#[test]
fn a_new_install_shows_kennadsa_with_the_next_prayer() {
    let home = Home::new();
    // Monday 2026-12-28, 10:00 in Algeria.
    let day = day(&home, "2026-12-28T10:00:00+01:00");
    assert_eq!(day["location"]["name"], "القنادسة / Kennadsa");
    assert_eq!(day["method"], "algeria");
    assert_eq!(
        day["date"],
        json!({ "year": 2026, "month": 12, "day": 28, "weekday": 1 })
    );
    assert_eq!(
        events(&day),
        ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"]
    );
    assert_eq!(day["next"]["event"], "Dhuhr");
    assert_eq!(day["previous"]["event"], "Fajr");
    assert_eq!(day["times"][2]["isNext"], true);
    assert_eq!(day["times"][0]["passed"], true);
    assert_eq!(day["times"][3]["passed"], false);
    assert_eq!(day["isFriday"], false);
    assert_eq!(day["isRamadan"], false);
    assert_eq!(day["dayEndsAtMs"], at("2026-12-29T00:00:00+01:00"));
    assert!(day["imsak"].as_str().unwrap() < day["times"][0]["time"].as_str().unwrap());
}

#[test]
fn friday_shows_jumuah_in_place_of_dhuhr() {
    let home = Home::new();
    let day = day(&home, "2027-01-01T10:00:00+01:00");
    assert_eq!(day["isFriday"], true);
    assert_eq!(
        events(&day),
        ["Fajr", "Sunrise", "Jumuah", "Asr", "Maghrib", "Isha"]
    );
    assert_eq!(day["next"]["event"], "Jumuah");
}

#[test]
fn after_isha_the_next_prayer_is_tomorrows_fajr() {
    let home = Home::new();
    let day = day(&home, "2026-12-28T23:00:00+01:00");
    assert_eq!(day["next"]["event"], "Fajr");
    assert!(day["next"]["epochMs"].as_i64().unwrap() > at("2026-12-29T00:00:00+01:00"));
    assert!(
        day["times"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["isNext"] == false && t["passed"] == true)
    );
}

#[test]
fn ramadan_follows_the_users_hijri_offset() {
    let home = Home::new();
    // Ramadan 1448 begins on 2027-02-07 by the tabular calendar samt-core uses.
    let eve = "2027-02-07T12:00:00+01:00";
    let without = day(&home, eve);
    let offset = if without["isRamadan"] == true { -1 } else { 1 };
    data(
        "settings.update",
        json!({ "path": home.path(), "hijriDayOffset": offset }),
    );
    let with = day(&home, eve);
    assert_ne!(without["isRamadan"], with["isRamadan"]);
    let ramadan = if with["isRamadan"] == true {
        &with
    } else {
        &without
    };
    assert_eq!(ramadan["hijri"]["month"], 9);
    let maghrib = ramadan["times"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["event"] == "Maghrib")
        .unwrap();
    assert_eq!(maghrib["isIftar"], true);
}
