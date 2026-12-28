//! `challenge.*`, through `dispatch` as Kotlin calls it.

mod common;

use std::path::PathBuf;

use common::{Home, call, data, error_of};
use serde_json::{Value, json};

/// 10:00 in Algeria on 2026-12-28, a Monday: Fajr has started, Dhuhr has not.
const MORNING: i64 = 1_798_448_400_000;
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// A file next to the settings.
fn file(home: &Home, name: &str) -> PathBuf {
    PathBuf::from(home.path()).with_file_name(name)
}

fn view_at(home: &Home, now: i64) -> Value {
    data(
        "challenge.view",
        json!({ "path": home.path(), "nowMs": now }),
    )
}

fn op(home: &Home, name: &str, mut args: Value) -> Value {
    args["path"] = json!(home.path());
    if args.get("nowMs").is_none() {
        args["nowMs"] = json!(MORNING);
    }
    data(name, args)
}

fn refused(home: &Home, name: &str, mut args: Value) -> String {
    args["path"] = json!(home.path());
    if args.get("nowMs").is_none() {
        args["nowMs"] = json!(MORNING);
    }
    error_of(name, args)
}

fn task<'a>(day: &'a Value, id: &str) -> &'a Value {
    day["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .find(|t| t["task"] == id)
        .unwrap_or_else(|| panic!("no task {id} in {day}"))
}

#[test]
fn a_new_phone_has_an_empty_day_and_no_file_yet() {
    let home = Home::new();
    let view = view_at(&home, MORNING);

    assert_eq!(view["today"], "2026-12-28");
    assert_eq!(view["day"]["points"], 0);
    assert_eq!(view["day"]["goal"], 70);
    assert_eq!(view["day"]["goalMet"], false);
    assert_eq!(view["day"]["tasks"].as_array().unwrap().len(), 10);
    assert_eq!(
        view["streak"],
        json!({ "current": 0, "longest": 0, "restDays": 0 })
    );
    assert_eq!(view["settings"]["tasbihTarget"], 100);
    assert_eq!(view["sample"], false);
    assert_eq!(view["local"]["sounds"], true);
    assert_eq!(view["local"]["introSeen"], false);
    assert!(!file(&home, "challenge.json").exists());
}

#[test]
fn only_prayers_whose_time_has_started_can_be_ticked() {
    let home = Home::new();
    let view = view_at(&home, MORNING);
    assert_eq!(task(&view["day"], "fajr")["locked"], false);
    assert_eq!(task(&view["day"], "dhuhr")["locked"], true);
    assert_eq!(view["times"]["dhuhr"].as_str().unwrap().len(), 5);

    let answer = op(
        &home,
        "challenge.add",
        json!({ "task": "fajr", "amount": 1 }),
    );
    assert_eq!(answer["events"][0]["type"], "task_completed");
    assert_eq!(answer["events"][0]["task"], "fajr");
    assert_eq!(answer["view"]["day"]["points"], 10);
    assert_eq!(view_at(&home, MORNING)["day"]["points"], 10);

    let error = refused(
        &home,
        "challenge.add",
        json!({ "task": "dhuhr", "amount": 1 }),
    );
    assert_eq!(error, "prayer_not_started");
}

#[test]
fn the_view_says_when_the_next_prayer_unlocks() {
    let home = Home::new();
    let view = view_at(&home, MORNING);
    let next = view["nextChangeMs"].as_i64().unwrap();
    assert!(next > MORNING && next < MORNING + 5 * HOUR, "{next}");
    assert_eq!(task(&view_at(&home, next)["day"], "dhuhr")["locked"], false);

    // After Isha the next change is midnight.
    let late = view_at(&home, MORNING + 13 * HOUR);
    assert_eq!(late["nextChangeMs"].as_i64().unwrap(), MORNING + 14 * HOUR);
}

#[test]
fn yesterday_can_be_ticked_and_older_days_cannot() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.add",
        json!({ "date": "2026-12-27", "task": "isha", "amount": 1 }),
    );
    assert_eq!(answer["view"]["yesterday"]["points"], 10);
    assert_eq!(answer["view"]["day"]["points"], 0);

    let error = refused(
        &home,
        "challenge.add",
        json!({ "date": "2026-12-26", "task": "isha", "amount": 1 }),
    );
    assert_eq!(error, "day_read_only");
}

#[test]
fn undo_takes_the_points_back() {
    let home = Home::new();
    op(
        &home,
        "challenge.add",
        json!({ "task": "wird", "amount": 2 }),
    );
    let answer = op(
        &home,
        "challenge.remove",
        json!({ "task": "wird", "amount": 1 }),
    );
    assert_eq!(task(&answer["view"]["day"], "wird")["count"], 1);
    assert_eq!(answer["view"]["day"]["points"], 0);
}

#[test]
fn settings_are_changed_in_camel_case_and_a_bad_target_names_its_field() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.setSettings",
        json!({ "goal": "light", "disabled": ["wird"], "tasbihTarget": 33,
                "istighfarTarget": 100, "wirdPages": 2 }),
    );
    assert_eq!(answer["view"]["settings"]["goal"], "light");
    assert_eq!(answer["view"]["day"]["goal"], 40);
    assert_eq!(task(&answer["view"]["day"], "tasbih")["target"], 33);

    let error = refused(
        &home,
        "challenge.setSettings",
        json!({ "goal": "light", "disabled": [], "tasbihTarget": 0,
                "istighfarTarget": 100, "wirdPages": 2 }),
    );
    assert_eq!(error, "invalid_field:tasbihTarget");
}

#[test]
fn excused_days_hide_the_prayers_until_switched_off() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.startPause",
        json!({ "from": "2026-12-28" }),
    );
    assert_eq!(answer["view"]["pausedSince"], "2026-12-28");
    assert_eq!(answer["view"]["day"]["excused"], true);
    assert_eq!(answer["view"]["day"]["tasks"].as_array().unwrap().len(), 5);

    let answer = op(&home, "challenge.endPause", json!({}));
    assert_eq!(answer["view"]["pausedSince"], Value::Null);
    assert_eq!(answer["view"]["day"]["excused"], false);
}

#[test]
fn a_challenge_is_started_and_followed() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.startChallenge",
        json!({ "challenge": "fajr_7" }),
    );
    let fajr = &answer["view"]["challenges"][0];
    assert_eq!(fajr["challenge"], "fajr_7");
    assert_eq!(fajr["status"], "active");
    assert_eq!(fajr["daysNeeded"], 7);
    assert_eq!(fajr["windowLeft"], 10);
}

#[test]
fn the_path_runs_from_the_first_recorded_day() {
    let home = Home::new();
    op(
        &home,
        "challenge.add",
        json!({ "task": "fajr", "amount": 1, "nowMs": MORNING - 2 * DAY }),
    );
    let path = view_at(&home, MORNING)["path"].clone();
    let path = path.as_array().unwrap();
    assert_eq!(path.len(), 3);
    assert_eq!(path[0]["date"], "2026-12-26");
    assert_eq!(path[0]["status"], "partial");
    assert_eq!(path[1]["status"], "missed");
    assert_eq!(path[2]["status"], "today");
    assert_eq!(path[1]["goalMet"], false);
}

#[test]
fn a_finished_adhkar_set_is_recorded_once() {
    let home = Home::new();
    let first = op(&home, "challenge.adhkarDone", json!({ "which": "morning" }));
    assert_eq!(first["events"][0]["task"], "adhkar_morning");
    let second = op(&home, "challenge.adhkarDone", json!({ "which": "morning" }));
    assert_eq!(second["events"], json!([]));
    assert_eq!(second["view"]["day"]["points"], 10);
}

#[test]
fn evening_adhkar_read_before_fajr_belong_to_the_evening_before() {
    let home = Home::new();
    // 01:00 on the 28th.
    let answer = op(
        &home,
        "challenge.adhkarDone",
        json!({ "which": "evening", "nowMs": MORNING - 9 * HOUR }),
    );
    assert_eq!(answer["events"][0]["date"], "2026-12-27");
}

#[test]
fn a_switched_off_adhkar_task_is_not_an_error_for_the_reader() {
    let home = Home::new();
    op(
        &home,
        "challenge.setSettings",
        json!({ "goal": "medium", "disabled": ["adhkar_morning"], "tasbihTarget": 100,
                "istighfarTarget": 100, "wirdPages": 2 }),
    );
    let answer = op(&home, "challenge.adhkarDone", json!({ "which": "morning" }));
    assert_eq!(answer["events"], json!([]));
}

#[test]
fn a_file_that_cannot_be_read_is_never_overwritten() {
    let home = Home::new();
    let file = file(&home, "challenge.json");
    for (content, code) in [
        ("not json", "challenge_unreadable"),
        ("", "challenge_unreadable"),
        (r#"{"version":99}"#, "challenge_newer"),
    ] {
        std::fs::write(&file, content).unwrap();
        for name in ["challenge.view", "challenge.add", "challenge.adhkarDone"] {
            let error = refused(
                &home,
                name,
                json!({ "task": "fajr", "amount": 1, "which": "morning" }),
            );
            assert_eq!(error, code, "{name}");
        }
        let error = refused(
            &home,
            "challenge.count",
            json!({ "mode": "tasbih", "by": 1 }),
        );
        assert_eq!(error, code);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), content);
    }
}

#[test]
fn starting_over_keeps_a_copy_of_the_unreadable_file() {
    let home = Home::new();
    std::fs::write(file(&home, "challenge.json"), "broken").unwrap();

    let view = op(&home, "challenge.startOver", json!({}));
    assert_eq!(view["view"]["day"]["points"], 0);
    let kept: Vec<String> = std::fs::read_dir(PathBuf::from(home.path()).parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("challenge-unreadable"))
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(
        std::fs::read_to_string(file(&home, &kept[0])).unwrap(),
        "broken"
    );

    // A readable file is never put aside.
    let error = refused(&home, "challenge.startOver", json!({}));
    assert_eq!(error, "challenge_readable");
}

#[test]
fn the_counter_feeds_its_task_and_keeps_its_count() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.count",
        json!({ "mode": "tasbih", "by": 3 }),
    );
    assert_eq!(answer["local"]["counters"]["tasbih"], 3);
    assert_eq!(task(&answer["view"]["day"], "tasbih")["count"], 3);

    let local = op(&home, "challenge.local", json!({}));
    assert_eq!(local["counters"]["tasbih"], 3);

    let answer = op(
        &home,
        "challenge.count",
        json!({ "mode": "tasbih", "by": -1 }),
    );
    assert_eq!(answer["local"]["counters"]["tasbih"], 2);
    assert_eq!(task(&answer["view"]["day"], "tasbih")["count"], 2);
}

#[test]
fn reaching_the_target_on_the_counter_rewards_once() {
    let home = Home::new();
    let answer = op(
        &home,
        "challenge.count",
        json!({ "mode": "istighfar", "by": 100 }),
    );
    assert_eq!(answer["events"][0]["task"], "istighfar");
    let answer = op(
        &home,
        "challenge.count",
        json!({ "mode": "istighfar", "by": 1 }),
    );
    assert_eq!(answer["events"], json!([]));
    assert_eq!(answer["local"]["counters"]["istighfar"], 101);
}

#[test]
fn a_reset_starts_the_round_again_and_keeps_what_was_counted() {
    let home = Home::new();
    op(
        &home,
        "challenge.count",
        json!({ "mode": "tasbih", "by": 40 }),
    );
    let local = op(&home, "challenge.resetCounter", json!({ "mode": "tasbih" }));
    assert_eq!(local["counters"]["tasbih"], 0);
    assert_eq!(task(&view_at(&home, MORNING)["day"], "tasbih")["count"], 40);

    // Undo does not reach past the reset.
    let answer = op(
        &home,
        "challenge.count",
        json!({ "mode": "tasbih", "by": -1 }),
    );
    assert_eq!(task(&answer["view"]["day"], "tasbih")["count"], 40);
}

#[test]
fn a_new_day_starts_the_task_rounds_again_but_not_the_free_counter() {
    let home = Home::new();
    op(
        &home,
        "challenge.count",
        json!({ "mode": "tasbih", "by": 5 }),
    );
    op(&home, "challenge.count", json!({ "mode": "free", "by": 7 }));
    let local = op(&home, "challenge.local", json!({ "nowMs": MORNING + DAY }));
    assert_eq!(local["counters"]["tasbih"], 0);
    assert_eq!(local["counters"]["free"], 7);
}

#[test]
fn the_free_counter_needs_no_challenge_file() {
    let home = Home::new();
    std::fs::write(file(&home, "challenge.json"), "broken").unwrap();
    let answer = op(&home, "challenge.count", json!({ "mode": "free", "by": 2 }));
    assert_eq!(answer["local"]["counters"]["free"], 2);
    assert_eq!(answer["view"], Value::Null);
}

#[test]
fn sounds_and_the_first_visit_are_remembered() {
    let home = Home::new();
    op(&home, "challenge.setPrefs", json!({ "sounds": false }));
    op(&home, "challenge.setPrefs", json!({ "introSeen": true }));
    let local = op(&home, "challenge.local", json!({}));
    assert_eq!(local["sounds"], false);
    assert_eq!(local["introSeen"], true);
}

#[test]
fn a_damaged_counter_file_is_kept_aside_before_it_is_replaced() {
    let home = Home::new();
    std::fs::write(file(&home, "challenge-local.json"), "half").unwrap();
    assert_eq!(op(&home, "challenge.local", json!({}))["sounds"], true);
    op(&home, "challenge.setPrefs", json!({ "sounds": false }));
    assert_eq!(
        std::fs::read_to_string(file(&home, "challenge-local.unreadable.json")).unwrap(),
        "half"
    );
}

#[cfg(not(feature = "sample-data"))]
#[test]
fn a_build_without_sample_data_never_seeds_it() {
    let home = Home::new();
    let view = data(
        "challenge.view",
        json!({ "path": home.path(), "nowMs": MORNING, "seedSample": true }),
    );
    assert_eq!(view["sample"], false);
    assert_eq!(view["path"].as_array().unwrap().len(), 1);
    assert!(!file(&home, "challenge.json").exists());

    let answer = call("challenge.clearSample", json!({ "path": home.path() }));
    assert_eq!(answer["error"], "unknown op: challenge.clearSample");
}

#[cfg(feature = "sample-data")]
mod sample {
    use super::*;

    fn seeded(home: &Home) -> Value {
        op(home, "challenge.view", json!({ "seedSample": true }))
    }

    #[test]
    fn a_phone_without_history_gets_a_labelled_sample() {
        let home = Home::new();
        let view = seeded(&home);
        assert_eq!(view["sample"], true);
        assert!(view["path"].as_array().unwrap().len() > 20);
        assert!(file(&home, "challenge.json").exists());
        // It stays labelled after the user ticks something.
        let answer = op(
            &home,
            "challenge.add",
            json!({ "task": "tasbih", "amount": 1 }),
        );
        assert_eq!(answer["view"]["sample"], true);
    }

    #[test]
    fn history_of_the_user_is_left_alone() {
        let home = Home::new();
        op(
            &home,
            "challenge.add",
            json!({ "task": "fajr", "amount": 1 }),
        );
        let view = seeded(&home);
        assert_eq!(view["sample"], false);
        assert_eq!(view["path"].as_array().unwrap().len(), 1);
        let error = refused(&home, "challenge.clearSample", json!({}));
        assert_eq!(error, "not_sample");
    }

    #[test]
    fn a_cleared_sample_does_not_come_back() {
        let home = Home::new();
        seeded(&home);
        let answer = op(&home, "challenge.clearSample", json!({}));
        assert_eq!(answer["view"]["sample"], false);
        assert_eq!(seeded(&home)["path"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn an_unknown_challenge_op_is_refused() {
    let answer = call("challenge.nothing", json!({}));
    assert_eq!(answer["error"], "unknown op: challenge.nothing");
}
