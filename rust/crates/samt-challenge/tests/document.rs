mod common;
use common::*;
use samt_challenge::*;
use serde_json::{Value, json};

/// A state that uses every part of the document.
fn busy_state() -> ChallengeState {
    let mut state = light();
    state
        .apply(
            &now(0),
            Action::StartChallenge {
                challenge: ChallengeId::Fajr7,
            },
        )
        .unwrap();
    meet(&mut state, 0..3);
    state
        .apply(&now(3), Action::StartPause { from: day(3) })
        .unwrap();
    state
}

#[test]
fn a_backup_restores_the_same_state() {
    let state = busy_state();
    let restored = ChallengeState::from_json(&state.to_json()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(restored.streak(day(3)), state.streak(day(3)));
}

#[test]
fn unknown_fields_are_ignored() {
    let state = busy_state();
    let mut document: Value = serde_json::from_str(&state.to_json()).unwrap();
    document["added_later"] = json!({"a": 1});
    document["settings"]["added_later"] = json!(true);
    document["days"]["2026-01-03"]["added_later"] = json!([]);

    assert_eq!(ChallengeState::from_json(&document.to_string()), Ok(state));
}

#[test]
fn a_damaged_document_is_an_error_not_an_empty_state() {
    let good = busy_state().to_json();
    let mut zero_target: Value = serde_json::from_str(&good).unwrap();
    zero_target["settings"]["tasbih_target"] = json!(0);
    let mut no_days: Value = serde_json::from_str(&good).unwrap();
    no_days.as_object_mut().unwrap().remove("days");

    let damaged = [
        "",
        "null",
        "{}",
        "[]",
        r#"{"version":1}"#,
        r#"{"version":0}"#,
        r#"{"version":"1"}"#,
        &good[..good.len() / 2],
        &zero_target.to_string(),
        &no_days.to_string(),
    ];
    for text in damaged {
        let result = ChallengeState::from_json(text);
        assert!(
            matches!(result, Err(Error::Corrupt { .. })),
            "{text}: {result:?}"
        );
    }
}

#[test]
fn a_document_from_a_newer_app_is_refused() {
    let mut document: Value = serde_json::from_str(&busy_state().to_json()).unwrap();
    document["version"] = json!(2);
    let text = document.to_string();

    assert_eq!(
        ChallengeState::from_json(&text),
        Err(Error::UnsupportedVersion { found: 2 })
    );
    assert!(serde_json::from_str::<ChallengeState>(&text).is_err());
}

#[test]
fn actions_events_and_errors_have_a_plain_json_shape() {
    let mut state = ChallengeState::new();
    let now: Now =
        serde_json::from_value(json!({"today": "2026-01-03", "started": ["fajr"]})).unwrap();
    let action = |value: Value| -> Action { serde_json::from_value(value).unwrap() };

    let events = state
        .apply(
            &now,
            action(json!({"type": "add", "date": "2026-01-03", "task": "fajr", "amount": 1})),
        )
        .unwrap();
    assert_eq!(
        serde_json::to_value(events).unwrap(),
        json!([{"type": "task_completed", "date": "2026-01-03", "task": "fajr"}])
    );

    let refused = state
        .apply(
            &now,
            action(json!({"type": "add", "date": "2026-01-03", "task": "isha", "amount": 1})),
        )
        .unwrap_err();
    assert_eq!(
        serde_json::to_value(refused).unwrap(),
        json!({"code": "prayer_not_started", "task": "isha"})
    );

    for value in [
        json!({"type": "end_pause"}),
        json!({"type": "start_pause", "from": "2026-01-02"}),
        json!({"type": "start_challenge", "challenge": "wird_30"}),
        json!({"type": "set_settings", "settings": {
            "goal": "strong", "disabled": ["wird"],
            "tasbih_target": 33, "istighfar_target": 100, "wird_pages": 2}}),
    ] {
        action(value);
    }
}

#[test]
fn the_example_in_the_readme_loads() {
    let readme = include_str!("../README.md");
    let (_, rest) = readme.split_once("```json\n").unwrap();
    let (example, _) = rest.split_once("```").unwrap();

    let state = ChallengeState::from_json(example).unwrap();

    assert_eq!(state.paused_since(), Some(day(1)));
    assert_eq!(state.day_view(&now(1), day(0)).points, 15);
}
