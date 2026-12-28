#![cfg(feature = "sample-data")]
use chrono::NaiveDate;
use samt_challenge::*;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()
}

#[test]
fn sample_history_shows_every_kind_of_day_and_can_be_stored() {
    let state = ChallengeState::sample(today(), 60);

    let path = state.path(today(), 60);
    assert_eq!(path.len(), 60);
    for status in [
        DayStatus::Met,
        DayStatus::Partial,
        DayStatus::Missed,
        DayStatus::Rested,
        DayStatus::Excused,
        DayStatus::Today,
    ] {
        assert!(path.iter().any(|d| d.status == status), "{status:?}");
    }
    assert!(state.streak(today()).current >= 3);
    assert!(!state.badges().is_empty());
    assert!(state.weeks(today()).best_week > 0);
    assert_eq!(ChallengeState::from_json(&state.to_json()), Ok(state));
}

#[test]
fn sample_history_is_the_same_every_time() {
    assert_eq!(
        ChallengeState::sample(today(), 30),
        ChallengeState::sample(today(), 30)
    );
}
