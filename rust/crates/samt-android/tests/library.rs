//! `library.*`: the Adhkar collections and reader, the Hijri month and the Qibla.

mod common;

use chrono::DateTime;
use common::{Home, data, error_of};
use serde_json::{Value, json};

fn at(rfc3339: &str) -> i64 {
    DateTime::parse_from_rfc3339(rfc3339)
        .unwrap()
        .timestamp_millis()
}

const MORNING: &str = "2026-12-28T06:30:00+01:00";

/// Calls `library.<op>` for this home at `now`, with more arguments.
fn library(home: &Home, op: &str, now: &str, mut args: Value) -> Value {
    args["path"] = json!(home.path());
    args["nowMs"] = json!(at(now));
    data(&format!("library.{op}"), args)
}

fn reader(home: &Home, slug: &str, now: &str) -> Value {
    library(home, "reader", now, json!({ "slug": slug }))
}

fn tap(home: &Home, slug: &str, item: &str, now: &str) -> Value {
    library(home, "count", now, json!({ "slug": slug, "itemId": item }))
}

fn finish(home: &Home, slug: &str, item: &str, now: &str) -> Value {
    library(
        home,
        "finishItem",
        now,
        json!({ "slug": slug, "itemId": item }),
    )
}

fn item<'a>(reader: &'a Value, id: &str) -> &'a Value {
    reader["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap()
}

#[test]
fn the_library_lists_every_collection_in_its_group() {
    let home = Home::new();
    let library = library(&home, "adhkar", MORNING, json!({}));
    let groups = library["groups"].as_array().unwrap();
    let keys: Vec<&str> = groups.iter().map(|g| g["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["daily", "prayer", "praise", "life"]);
    let count: usize = groups
        .iter()
        .map(|g| g["collections"].as_array().unwrap().len())
        .sum();
    assert_eq!(count, 21);
    let morning = &groups[0]["collections"][0];
    assert_eq!(
        *morning,
        json!({ "slug": "morning", "items": 30, "done": 0 })
    );
}

#[test]
fn the_reader_gives_the_text_of_samt_core_with_its_opening_lines_apart() {
    let home = Home::new();
    let morning = reader(&home, "morning", MORNING);
    assert_eq!(morning["index"], 0);
    assert_eq!(morning["complete"], false);
    assert_eq!(morning["items"].as_array().unwrap().len(), 30);

    let kursi = item(&morning, "m01");
    assert_eq!(kursi["istiadhah"], "أعوذ بالله من الشيطان الرجيم");
    assert_eq!(kursi["basmala"], "بسم الله الرحمن الرحيم");
    assert!(kursi["body"].as_str().unwrap().starts_with("اللَّهُ لَا إِلَٰهَ"));
    assert_eq!(kursi["quranic"], true);
    assert_eq!(kursi["target"], 1);
    assert_eq!(kursi["count"], 0);
    assert_eq!(kursi["reference"], "آية الكرسي — البقرة 255");

    let ikhlas = item(&morning, "m02");
    assert_eq!(ikhlas["istiadhah"], Value::Null);
    assert_eq!(ikhlas["target"], 3);
}

#[test]
fn no_collection_holds_arabic_indic_digits() {
    let home = Home::new();
    let library = library(&home, "adhkar", MORNING, json!({}));
    for group in library["groups"].as_array().unwrap() {
        for collection in group["collections"].as_array().unwrap() {
            let text = reader(&home, collection["slug"].as_str().unwrap(), MORNING).to_string();
            assert!(
                !text
                    .chars()
                    .any(|c| matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}')),
            );
        }
    }
}

#[test]
fn a_tap_counts_up_to_the_target_and_is_kept() {
    let home = Home::new();
    let first = tap(&home, "morning", "m02", MORNING);
    assert_eq!(first["count"], 1);
    assert_eq!(first["advanceTo"], Value::Null);
    tap(&home, "morning", "m02", MORNING);
    let third = tap(&home, "morning", "m02", MORNING);
    assert_eq!(third["count"], 3);
    // m02 is the second of 30: the reader moves on to the third.
    assert_eq!(third["advanceTo"], 2);
    let fourth = tap(&home, "morning", "m02", MORNING);
    assert_eq!(fourth["count"], 3);
    assert_eq!(fourth["advanceTo"], Value::Null);

    let morning = reader(&home, "morning", MORNING);
    assert_eq!(item(&morning, "m02")["count"], 3);
    let library = library(&home, "adhkar", MORNING, json!({}));
    assert_eq!(library["groups"][0]["collections"][0]["done"], 1);
}

#[test]
fn auto_advance_follows_the_setting() {
    let home = Home::new();
    library(
        &home,
        "setAutoAdvance",
        MORNING,
        json!({ "enabled": false }),
    );
    assert_eq!(reader(&home, "morning", MORNING)["autoAdvance"], false);
    assert_eq!(
        tap(&home, "morning", "m01", MORNING)["advanceTo"],
        Value::Null
    );
}

#[test]
fn the_whole_collection_is_completed_only_once() {
    let home = Home::new();
    // Three items: h1, h2, h3, one repetition each.
    let items: Vec<String> = reader(&home, "home", MORNING)["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(items.len(), 3);
    assert_eq!(
        tap(&home, "home", &items[0], MORNING)["completedNow"],
        false
    );
    assert_eq!(
        finish(&home, "home", &items[2], MORNING)["completedNow"],
        false
    );
    let last = tap(&home, "home", &items[1], MORNING);
    assert_eq!(last["completedNow"], true);
    assert_eq!(last["complete"], true);
    assert_eq!(
        tap(&home, "home", &items[1], MORNING)["completedNow"],
        false
    );
}

#[test]
fn reset_starts_the_collection_over() {
    let home = Home::new();
    tap(&home, "morning", "m01", MORNING);
    library(
        &home,
        "seek",
        MORNING,
        json!({ "slug": "morning", "index": 4 }),
    );
    assert_eq!(reader(&home, "morning", MORNING)["index"], 4);
    library(&home, "reset", MORNING, json!({ "slug": "morning" }));
    let morning = reader(&home, "morning", MORNING);
    assert_eq!(morning["index"], 0);
    assert_eq!(item(&morning, "m01")["count"], 0);
}

#[test]
fn progress_belongs_to_its_day_and_survives_a_reading_over_midnight() {
    let home = Home::new();
    tap(&home, "sleep", "s01", "2026-12-28T23:50:00+01:00");
    let after_midnight = reader(&home, "sleep", "2026-12-29T00:20:00+01:00");
    assert_eq!(item(&after_midnight, "s01")["count"], 1);
    let next_evening = reader(&home, "sleep", "2026-12-29T23:00:00+01:00");
    assert_eq!(item(&next_evening, "s01")["count"], 0);
}

#[test]
fn the_text_size_is_kept() {
    let home = Home::new();
    assert_eq!(reader(&home, "morning", MORNING)["textStep"], 2);
    library(&home, "setTextStep", MORNING, json!({ "step": 4 }));
    assert_eq!(reader(&home, "morning", MORNING)["textStep"], 4);
    let answer = library(&home, "setTextStep", MORNING, json!({ "step": 99 }));
    assert_eq!(answer["textStep"], 5);
}

#[test]
fn a_damaged_progress_file_starts_over() {
    let home = Home::new();
    tap(&home, "morning", "m01", MORNING);
    let file = std::path::Path::new(&home.path()).with_file_name("adhkar.json");
    std::fs::write(file, "{not json").unwrap();
    let morning = reader(&home, "morning", MORNING);
    assert_eq!(item(&morning, "m01")["count"], 0);
}

#[test]
fn unknown_names_are_refused() {
    let home = Home::new();
    let path = home.path();
    assert_eq!(
        error_of("library.reader", json!({ "path": path, "slug": "nope" })),
        "unknown_collection"
    );
    assert_eq!(
        error_of(
            "library.count",
            json!({ "path": path, "slug": "morning", "itemId": "nope" })
        ),
        "unknown_item"
    );
}

// Expected dates come from testdata/parity/timeline-and-extras.json (the Windows engine):
// 2024-01-11 is 1 Rajab 1445 with no offset, in a month of 30 days.
#[test]
fn a_hijri_month_maps_its_days_to_civil_dates_and_marks_special_days() {
    let home = Home::new();
    let month = library(
        &home,
        "month",
        "2024-02-06T12:00:00+01:00",
        json!({ "year": 1445, "month": 7 }),
    );
    assert_eq!(month["year"], 1445);
    assert_eq!(month["month"], 7);
    assert_eq!(month["previous"], json!({ "year": 1445, "month": 6 }));
    assert_eq!(month["next"], json!({ "year": 1445, "month": 8 }));
    let cells = month["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 30);
    assert_eq!(
        cells[0]["date"],
        json!({ "year": 2024, "month": 1, "day": 11, "weekday": 4 })
    );
    let isra = &cells[26];
    assert_eq!(isra["day"], 27);
    assert_eq!(isra["today"], true);
    assert_eq!(
        isra["special"],
        json!([{ "id": "islamic.isra_miraj", "source": "islamic", "commonlyObserved": true }])
    );
    assert_eq!(cells[0]["special"], json!([]));
}

#[test]
fn the_month_of_today_and_the_users_offset_are_used() {
    let home = Home::new();
    let month = library(&home, "month", "2024-01-11T12:00:00+01:00", json!({}));
    assert_eq!((&month["year"], &month["month"]), (&json!(1445), &json!(7)));
    assert_eq!(month["offset"], 0);
    data(
        "settings.update",
        json!({ "path": home.path(), "hijriDayOffset": 1 }),
    );
    let month = library(&home, "month", "2024-01-11T12:00:00+01:00", json!({}));
    assert_eq!(month["offset"], 1);
    assert_eq!(month["cells"][0]["date"]["day"], 10);
    assert_eq!(month["cells"][1]["today"], true);
}

#[test]
fn algerian_holidays_are_on_the_civil_date() {
    let home = Home::new();
    // The month that holds 1 November 2026.
    let month = library(&home, "month", "2026-11-01T12:00:00+01:00", json!({}));
    let day = month["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["date"]["month"] == 11 && c["date"]["day"] == 1)
        .unwrap();
    assert_eq!(
        day["special"],
        json!([{ "id": "dz.revolution", "source": "country", "commonlyObserved": false }])
    );
}

#[test]
fn a_year_turns_at_the_ends() {
    let home = Home::new();
    let first = library(&home, "month", MORNING, json!({ "year": 1447, "month": 1 }));
    assert_eq!(first["previous"], json!({ "year": 1446, "month": 12 }));
    let last = library(
        &home,
        "month",
        MORNING,
        json!({ "year": 1447, "month": 12 }),
    );
    assert_eq!(last["next"], json!({ "year": 1448, "month": 1 }));
    assert_eq!(
        error_of(
            "library.month",
            json!({ "path": home.path(), "year": 1447, "month": 13 })
        ),
        "invalid_field:month"
    );
}

// Algiers from testdata/parity/timeline-and-extras.json: 105.41°, 3926.25 km, east.
#[test]
fn the_qibla_of_the_active_location() {
    let home = Home::new();
    data(
        "settings.saveLocation",
        json!({ "path": home.path(), "name": "Algiers", "latitude": "36.7538", "longitude": "3.0588" }),
    );
    let added = data("settings.get", json!({ "path": home.path() }))["locations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "Algiers")
        .unwrap()["id"]
        .clone();
    data(
        "settings.selectLocation",
        json!({ "path": home.path(), "id": added }),
    );
    let qibla = data("library.qibla", json!({ "path": home.path() }));
    assert_eq!(qibla["location"], "Algiers");
    assert!((qibla["bearing"].as_f64().unwrap() - 105.410_264_8).abs() < 1e-6);
    assert!((qibla["distanceKm"].as_f64().unwrap() - 3_926.250_37).abs() < 1e-3);
    assert_eq!(qibla["octant"], "E");
    assert_eq!(qibla["atKaaba"], false);
    assert_eq!(qibla["latitude"], 36.7538);
    assert_eq!(qibla["longitude"], 3.0588);
}
