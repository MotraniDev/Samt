//! `alerts.plan`: what the phone's alarms are set from. 2026-12-28 is a Monday, 2027-01-01
//! a Friday; the default place is Kennadsa (UTC+1).

mod common;

use chrono::DateTime;
use common::{Home, data};
use serde_json::{Value, json};

const MINUTE: i64 = 60_000;

fn at(rfc3339: &str) -> i64 {
    DateTime::parse_from_rfc3339(rfc3339)
        .unwrap()
        .timestamp_millis()
}

/// A settings file whose first run is over.
fn ready() -> Home {
    let home = Home::new();
    data(
        "settings.update",
        json!({ "path": home.path(), "setupCompleted": true }),
    );
    home
}

fn update(home: &Home, mut change: Value) {
    change["path"] = json!(home.path());
    data("alerts.update", change);
}

fn plan(home: &Home, now: &str, days: u32) -> Value {
    data(
        "alerts.plan",
        json!({ "path": home.path(), "nowMs": at(now), "days": days }),
    )
}

fn alerts(plan: &Value) -> Vec<Value> {
    plan["alerts"].as_array().unwrap().clone()
}

fn keys(plan: &Value) -> Vec<String> {
    alerts(plan)
        .iter()
        .map(|a| a["key"].as_str().unwrap().to_string())
        .collect()
}

fn one(plan: &Value, key: &str) -> Value {
    alerts(plan)
        .into_iter()
        .find(|a| a["key"] == key)
        .unwrap_or_else(|| panic!("no {key} in {:?}", keys(plan)))
}

/// The time the Today screen shows for a prayer.
fn shown(home: &Home, now: &str, event: &str) -> (i64, String) {
    let day = data(
        "prayer.day",
        json!({ "path": home.path(), "nowMs": at(now) }),
    );
    let row = day["times"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["event"] == event)
        .unwrap()
        .clone();
    (
        row["epochMs"].as_i64().unwrap(),
        row["time"].as_str().unwrap().to_string(),
    )
}

#[test]
fn a_day_has_each_prayer_and_the_reminder_before_it() {
    let home = ready();
    let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
    assert_eq!(
        keys(&plan),
        [
            "20261228-Fajr-BeforePrayer-30",
            "20261228-Fajr-PrayerStart-0",
            "20261228-Dhuhr-BeforePrayer-15",
            "20261228-Dhuhr-PrayerStart-0",
            "20261228-Asr-BeforePrayer-15",
            "20261228-Asr-PrayerStart-0",
            "20261228-Maghrib-BeforePrayer-15",
            "20261228-Maghrib-PrayerStart-0",
            "20261228-Isha-BeforePrayer-15",
            "20261228-Isha-PrayerStart-0",
        ]
    );
    assert_eq!(plan["location"], "القنادسة / Kennadsa");
    assert_eq!(plan["language"], "ar");
    assert_eq!(plan["volume"], 100);
    assert_eq!(plan["showMissed"], true);

    let (fajr_ms, fajr) = shown(&home, "2026-12-28T00:00:00+01:00", "Fajr");
    assert_eq!(
        one(&plan, "20261228-Fajr-PrayerStart-0"),
        json!({
            "key": "20261228-Fajr-PrayerStart-0",
            "kind": "prayer",
            "prayer": "Fajr",
            "collection": null,
            "atMs": fajr_ms,
            "prayerAtMs": fajr_ms,
            "prayerTime": fajr,
            "minutes": null,
            "sound": "adhan-alaqsa",
            "banner": true,
            "quiet": false,
            "isIftar": false,
        })
    );
    let before = one(&plan, "20261228-Fajr-BeforePrayer-30");
    assert_eq!(before["kind"], "before");
    assert_eq!(before["atMs"], json!(fajr_ms - 30 * MINUTE));
    assert_eq!(before["prayerAtMs"], json!(fajr_ms));
    assert_eq!(before["prayerTime"], fajr);
    assert_eq!(before["minutes"], 30);
    // The default reminder has no sound on the desktop either.
    assert_eq!(before["sound"], json!(null));
}

#[test]
fn the_plan_starts_after_the_given_moment_and_covers_the_next_days() {
    let home = ready();
    let now = "2026-12-28T23:00:00+01:00";
    // Today and the two days after it.
    let ahead = plan(&home, now, 3);
    let listed = keys(&ahead);
    assert_eq!(listed[0], "20261229-Fajr-BeforePrayer-30");
    assert_eq!(listed.len(), 20);
    assert!(listed[19].starts_with("20261230-Isha"));

    // What is already past is given only when asked since an earlier moment.
    let since = data(
        "alerts.plan",
        json!({
            "path": home.path(), "nowMs": at(now),
            "sinceMs": at("2026-12-28T17:00:00+01:00"), "days": 1,
        }),
    );
    let listed = keys(&since);
    assert!(listed.contains(&"20261228-Isha-PrayerStart-0".to_string()));
    assert!(!listed.contains(&"20261228-Asr-PrayerStart-0".to_string()));
}

#[test]
fn a_very_old_since_is_cut_to_two_days() {
    let home = ready();
    let answer = data(
        "alerts.plan",
        json!({
            "path": home.path(), "nowMs": at("2026-12-28T12:00:00+01:00"),
            "sinceMs": 0, "days": 1,
        }),
    );
    assert!(
        keys(&answer)[0].starts_with("20261226-"),
        "{:?}",
        keys(&answer)[0]
    );
}

#[test]
fn nothing_is_planned_before_the_first_run_is_over() {
    let home = Home::new();
    let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
    assert_eq!(plan["alerts"], json!([]));
}

#[test]
fn choices_change_what_is_planned() {
    let home = ready();
    update(
        &home,
        json!({
            "atPrayer": { "prayers": { "Asr": false } },
            "before": { "enabled": false },
            "adhanSound": "adhan-egypt",
        }),
    );
    let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
    assert_eq!(
        keys(&plan),
        [
            "20261228-Fajr-PrayerStart-0",
            "20261228-Dhuhr-PrayerStart-0",
            "20261228-Maghrib-PrayerStart-0",
            "20261228-Isha-PrayerStart-0",
        ]
    );
    assert!(alerts(&plan).iter().all(|a| a["sound"] == "adhan-egypt"));
}

#[test]
fn a_reminder_with_sound_plays_the_chosen_cue() {
    let home = ready();
    update(
        &home,
        json!({ "before": { "sound": true }, "preAlertSound": "phrase-hayya-alas-salah" }),
    );
    let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
    assert_eq!(
        one(&plan, "20261228-Asr-BeforePrayer-15")["sound"],
        "phrase-hayya-alas-salah"
    );
}

#[test]
fn a_silent_choice_keeps_the_notification() {
    let home = ready();
    for change in [
        json!({ "adhanSound": "silent" }),
        json!({ "adhanSound": "adhan-egypt", "volume": 0 }),
        json!({ "volume": 100, "atPrayer": { "sound": false } }),
    ] {
        update(&home, change);
        let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
        let fajr = one(&plan, "20261228-Fajr-PrayerStart-0");
        assert_eq!(fajr["sound"], json!(null));
        assert_eq!(fajr["banner"], true);
        assert_eq!(fajr["quiet"], false);
    }
}

#[test]
fn mute_leaves_only_quiet_notifications() {
    let home = ready();
    update(&home, json!({ "muted": true }));
    let plan = plan(&home, "2026-12-28T00:00:00+01:00", 1);
    assert_eq!(plan["muted"], true);
    assert_eq!(alerts(&plan).len(), 10);
    assert!(
        alerts(&plan)
            .iter()
            .all(|a| a["sound"] == json!(null) && a["banner"] == false && a["quiet"] == true)
    );
}

#[test]
fn on_friday_dhuhr_is_the_friday_prayer_and_a_moved_time_is_a_new_alert() {
    let home = ready();
    let midnight = "2027-01-01T00:00:00+01:00";
    let planned = plan(&home, midnight, 1);
    let jumuah = alerts(&planned)
        .into_iter()
        .find(|a| a["kind"] == "prayer" && a["prayer"] == "Jumuah")
        .expect("a Friday prayer");
    assert!(!keys(&planned).iter().any(|k| k.contains("Dhuhr")));
    let followed = jumuah["key"].as_str().unwrap().to_string();

    update(&home, json!({ "friday": { "fixedTime": "13:45" } }));
    let planned = plan(&home, midnight, 1);
    let moved = one(&planned, "20270101-Jumuah-PrayerStart-0-1345");
    assert_eq!(moved["atMs"], json!(at("2027-01-01T13:45:00+01:00")));
    assert_ne!(moved["key"], followed.as_str());

    update(&home, json!({ "friday": { "suppressDhuhr": false } }));
    let planned = plan(&home, midnight, 1);
    assert!(keys(&planned).contains(&"20270101-Dhuhr-PrayerStart-0".to_string()));
}

#[test]
fn adhkar_reminders_come_at_their_clock_times() {
    let home = ready();
    let midnight = "2026-12-28T00:00:00+01:00";
    let has_adhkar = |p: &Value| keys(p).iter().any(|k| k.contains("adhkar"));
    assert!(!has_adhkar(&plan(&home, midnight, 1)), "off by default");

    update(
        &home,
        json!({ "adhkar": { "enabled": true, "eveningTime": "17:30" } }),
    );
    let planned = plan(&home, midnight, 1);
    assert_eq!(
        one(&planned, "20261228-adhkar-morning"),
        json!({
            "key": "20261228-adhkar-morning",
            "kind": "adhkar",
            "prayer": null,
            "collection": "morning",
            "atMs": at("2026-12-28T06:00:00+01:00"),
            "prayerAtMs": null,
            "prayerTime": null,
            "minutes": null,
            "sound": null,
            "banner": false,
            "quiet": false,
            "isIftar": false,
        })
    );
    assert_eq!(
        one(&planned, "20261228-adhkar-evening")["atMs"],
        json!(at("2026-12-28T17:30:00+01:00"))
    );
    let times: Vec<i64> = alerts(&planned)
        .iter()
        .map(|a| a["atMs"].as_i64().unwrap())
        .collect();
    assert!(times.is_sorted(), "in the order they come");

    update(
        &home,
        json!({ "adhkar": { "morning": false }, "muted": true }),
    );
    let planned = plan(&home, midnight, 1);
    assert!(!keys(&planned).contains(&"20261228-adhkar-morning".to_string()));
    assert_eq!(one(&planned, "20261228-adhkar-evening")["quiet"], true);
}

#[test]
fn maghrib_of_ramadan_is_iftar() {
    let home = ready();
    let plan = plan(&home, "2027-02-10T00:00:00+01:00", 1);
    assert_eq!(
        one(&plan, "20270210-Maghrib-PrayerStart-0")["isIftar"],
        true
    );
}
