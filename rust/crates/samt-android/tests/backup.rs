//! `backup.*` through the bridge: one file out, and all or nothing back in.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{Home, call, data, error_of};
use serde_json::{Value, json};

const NOW: i64 = 1_798_448_400_000; // 2026-12-28 09:00 UTC
const FILES: [&str; 4] = [
    "settings.json",
    "challenge.json",
    "challenge-local.json",
    "adhkar.json",
];

fn folder(home: &Home) -> PathBuf {
    PathBuf::from(home.path()).parent().unwrap().to_path_buf()
}

/// What the app really writes: a setting, a ticked prayer, a counter and a reading.
fn filled() -> Home {
    let home = Home::new();
    let path = home.path();
    data(
        "settings.update",
        json!({ "path": path, "hijriDayOffset": 1, "setupCompleted": true }),
    );
    data(
        "challenge.add",
        json!({ "path": path, "nowMs": NOW, "task": "fajr", "amount": 1 }),
    );
    data(
        "challenge.count",
        json!({ "path": path, "nowMs": NOW, "mode": "free", "by": 7 }),
    );
    data("library.setTextStep", json!({ "path": path, "step": 4 }));
    home
}

fn contents(home: &Home) -> Vec<Option<String>> {
    FILES
        .iter()
        .map(|name| fs::read_to_string(folder(home).join(name)).ok())
        .collect()
}

fn export(home: &Home) -> String {
    data(
        "backup.export",
        json!({ "path": home.path(), "nowMs": NOW }),
    )["text"]
        .as_str()
        .unwrap()
        .to_string()
}

fn restore(home: &Home, text: &str) -> Value {
    call(
        "backup.restore",
        json!({ "path": home.path(), "nowMs": NOW, "text": text }),
    )
}

/// The backup with one file replaced, and its checksum made right again.
fn with_file(text: &str, name: &str, content: Value) -> String {
    let mut backup: Value = serde_json::from_str(text).unwrap();
    backup["files"][name] = content;
    backup["checksum"] = json!(samt_android::backup_checksum(&backup["files"]));
    backup.to_string()
}

#[test]
fn a_backup_brings_the_data_back_on_another_phone() {
    let old = filled();
    let new = Home::new();

    let answer = restore(&new, &export(&old));

    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(contents(&new), contents(&old));
    let settings = data("settings.get", json!({ "path": new.path() }));
    assert_eq!(settings["hijriDayOffset"], 1);
}

#[test]
fn inspecting_names_what_a_restore_does_and_changes_nothing() {
    let empty = Home::new();
    data(
        "settings.update",
        json!({ "path": empty.path(), "theme": "light" }),
    );
    let backup = export(&empty);
    let phone = filled();
    let before = contents(&phone);

    let summary = data(
        "backup.inspect",
        json!({ "path": phone.path(), "text": backup }),
    );

    assert_eq!(summary["createdAtMs"], NOW);
    assert_eq!(summary["replace"], json!(["settings.json"]));
    assert_eq!(
        summary["erase"],
        json!(["challenge.json", "challenge-local.json", "adhkar.json"])
    );
    assert_eq!(summary["keep"], json!([]));
    assert_eq!(contents(&phone), before);
}

#[test]
fn a_file_the_phone_did_not_have_is_erased_and_the_old_data_is_kept() {
    let empty = Home::new();
    data(
        "settings.update",
        json!({ "path": empty.path(), "theme": "light" }),
    );
    let phone = filled();
    let before = contents(&phone);

    let answer = restore(&phone, &export(&empty));

    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(contents(&phone)[1..], [None, None, None]);

    // And back again.
    let previous = data("backup.previous", json!({ "path": phone.path() }));
    assert_eq!(previous["savedAtMs"], NOW);
    let answer = restore(&phone, previous["text"].as_str().unwrap());
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(contents(&phone), before);
}

#[test]
fn there_is_no_earlier_data_before_the_first_restore() {
    let phone = filled();
    assert_eq!(
        data("backup.previous", json!({ "path": phone.path() })),
        Value::Null
    );
}

#[test]
fn a_damaged_file_changes_nothing_and_says_why() {
    let source = filled();
    let good = export(&source);
    let phone = filled();
    data(
        "settings.update",
        json!({ "path": phone.path(), "hijriDayOffset": -2 }),
    );
    let before = contents(&phone);
    let flipped = good.replace("fajr", "fajz");
    assert_ne!(flipped, good);

    let cases = [
        (good[..good.len() / 2].to_string(), "backup_damaged"),
        (String::new(), "backup_damaged"),
        (flipped, "backup_damaged"),
        (r#"{"hello":1}"#.to_string(), "backup_not_samt"),
        (
            with_file(&good, "challenge.json", json!("{\"version\":1}")),
            "backup_damaged:challenge.json",
        ),
        (
            with_file(&good, "settings.json", json!("{}")),
            "backup_damaged:settings.json",
        ),
        (
            with_file(&good, "adhkar.json", json!("[]")),
            "backup_damaged:adhkar.json",
        ),
        (
            with_file(&good, "challenge-local.json", json!(12)),
            "backup_damaged:challenge-local.json",
        ),
        (
            with_file(&good, "../escape.json", json!("{}")),
            "backup_damaged",
        ),
    ];
    for (text, code) in cases {
        let answer = restore(&phone, &text);
        assert_eq!(answer["error"], code, "{}", &text[..text.len().min(80)]);
    }
    assert_eq!(contents(&phone), before);
    assert!(
        !folder(&phone)
            .parent()
            .unwrap()
            .join("escape.json")
            .exists()
    );
}

#[test]
fn a_newer_backup_or_newer_data_in_it_is_refused() {
    let phone = filled();
    let good = export(&phone);
    let before = contents(&phone);
    let mut newer: Value = serde_json::from_str(&good).unwrap();
    newer["version"] = json!(2);
    let history = json!(r#"{"version":9}"#);
    let settings = json!(r#"{"schemaVersion":2}"#);

    for text in [
        newer.to_string(),
        with_file(&good, "challenge.json", history),
        with_file(&good, "settings.json", settings),
    ] {
        assert_eq!(restore(&phone, &text)["error"], "backup_newer");
    }
    assert_eq!(contents(&phone), before);
}

#[test]
fn a_file_that_is_too_large_is_refused() {
    let phone = filled();
    let good = export(&phone);
    let huge = " ".repeat(17 * 1024 * 1024);
    assert_eq!(restore(&phone, &huge)["error"], "backup_too_large");
    let long = json!(format!("{{\"textStep\":1}}{}", " ".repeat(2 * 1024 * 1024)));
    assert_eq!(
        restore(&phone, &with_file(&good, "adhkar.json", long))["error"],
        "backup_damaged:adhkar.json"
    );
}

#[test]
fn a_history_that_cannot_be_read_stays_out_of_the_backup_and_on_the_phone() {
    let phone = filled();
    fs::write(folder(&phone).join("challenge.json"), "broken").unwrap();

    let exported = data(
        "backup.export",
        json!({ "path": phone.path(), "nowMs": NOW }),
    );
    assert_eq!(exported["skipped"], json!(["challenge.json"]));

    let other = filled();
    let answer = restore(&other, exported["text"].as_str().unwrap());
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["data"]["keep"], json!(["challenge.json"]));
    assert!(contents(&other)[1].as_deref().unwrap().contains("fajr"));
}

#[test]
fn a_restore_that_fails_halfway_leaves_everything_as_it_was() {
    let source = filled();
    let backup = export(&source);
    let phone = filled();
    data(
        "settings.update",
        json!({ "path": phone.path(), "hijriDayOffset": -2 }),
    );
    // A folder where a file must go: the replacement stops after the first files.
    let blocked = folder(&phone).join("challenge-local.json");
    fs::remove_file(&blocked).unwrap();
    fs::create_dir_all(blocked.join("in the way")).unwrap();
    let before = contents(&phone);

    let answer = restore(&phone, &backup);

    assert_eq!(answer["error"], "backup_failed");
    assert_eq!(contents(&phone), before);
    assert!(!folder(&phone).join("restore.journal").exists());
}

#[test]
fn a_restore_cut_short_is_finished_by_the_next_request() {
    let phone = filled();
    let dir = folder(&phone);
    let other = Home::new();
    data(
        "settings.update",
        json!({ "path": other.path(), "hijriDayOffset": 2 }),
    );
    // As left when the process dies after the decision and before the renames.
    fs::copy(other.path(), dir.join("settings.json.restoring")).unwrap();
    fs::write(
        dir.join("restore.journal"),
        r#"{"write":["settings.json"],"remove":["adhkar.json"]}"#,
    )
    .unwrap();

    let settings = data("settings.get", json!({ "path": phone.path() }));

    assert_eq!(settings["hijriDayOffset"], 2);
    assert!(!dir.join("adhkar.json").exists());
    assert!(!dir.join("restore.journal").exists());
}

#[test]
fn only_a_few_earlier_copies_are_kept() {
    let phone = filled();
    let backup = export(&phone);
    for minute in 0..6 {
        data(
            "backup.restore",
            json!({ "path": phone.path(), "nowMs": NOW + minute * 60_000, "text": backup }),
        );
    }
    let kept = fs::read_dir(folder(&phone).join("before-restore"))
        .unwrap()
        .count();
    assert_eq!(kept, 3);
    let previous = data("backup.previous", json!({ "path": phone.path() }));
    assert_eq!(previous["savedAtMs"], NOW + 5 * 60_000);
    assert_eq!(
        error_of("backup.nothing", json!({ "path": phone.path() })),
        "unknown op: backup.nothing"
    );
}
