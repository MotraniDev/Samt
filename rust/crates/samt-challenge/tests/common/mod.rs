#![allow(dead_code)]
use chrono::NaiveDate;
use samt_challenge::*;

/// Day `n` of the test calendar. Day 0 is Saturday 2026-01-03.
pub fn day(n: i64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, 3).unwrap() + chrono::TimeDelta::days(n)
}

/// A moment late in the day: every prayer time has started.
pub fn now(n: i64) -> Now {
    Now {
        today: day(n),
        started: TaskId::PRAYERS.into_iter().collect(),
    }
}

pub fn add(state: &mut ChallengeState, n: i64, task: TaskId, amount: u32) -> Vec<Event> {
    state
        .apply(
            &now(n),
            Action::Add {
                date: day(n),
                task,
                amount,
            },
        )
        .unwrap()
}

pub fn set(state: &mut ChallengeState, n: i64, settings: Settings) -> Vec<Event> {
    state
        .apply(&now(n), Action::SetSettings { settings })
        .unwrap()
}

pub fn with_goal(goal: GoalLevel) -> Settings {
    Settings {
        goal,
        ..Settings::default()
    }
}

/// 50 points: Fajr, Dhuhr, Asr, morning adhkar (40) and both counted 5s.
pub fn earn_fifty(state: &mut ChallengeState, n: i64) -> Vec<Event> {
    let mut events = Vec::new();
    for task in [
        TaskId::Fajr,
        TaskId::Dhuhr,
        TaskId::Asr,
        TaskId::AdhkarMorning,
    ] {
        events.extend(add(state, n, task, 1));
    }
    events.extend(add(state, n, TaskId::Tasbih, 100));
    events.extend(add(state, n, TaskId::Istighfar, 100));
    events
}

/// Everything that is not a prayer: 45 points.
pub fn earn_without_prayers(state: &mut ChallengeState, n: i64) {
    add(state, n, TaskId::AdhkarMorning, 1);
    add(state, n, TaskId::AdhkarEvening, 1);
    add(state, n, TaskId::Tasbih, 100);
    add(state, n, TaskId::Istighfar, 100);
    add(state, n, TaskId::Wird, 2);
}

/// A state with the light goal (40), so that `earn_fifty` meets it.
pub fn light() -> ChallengeState {
    let mut state = ChallengeState::new();
    set(&mut state, 0, with_goal(GoalLevel::Light));
    state
}

pub fn meet(state: &mut ChallengeState, days: impl IntoIterator<Item = i64>) -> Vec<Event> {
    days.into_iter()
        .flat_map(|n| earn_fifty(state, n))
        .collect()
}
