mod common;
use common::*;
use samt_challenge::*;

fn start(state: &mut ChallengeState, n: i64, challenge: ChallengeId) -> Result<Vec<Event>, Error> {
    state.apply(&now(n), Action::StartChallenge { challenge })
}

fn view(state: &ChallengeState, n: i64, challenge: ChallengeId) -> ChallengeView {
    state
        .challenges(day(n))
        .into_iter()
        .find(|c| c.challenge == challenge)
        .unwrap()
}

fn completed(events: &[Event]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::ChallengeCompleted { .. }))
}

#[test]
fn seven_days_of_fajr_within_ten_days_completes_the_challenge() {
    let mut state = ChallengeState::new();
    assert_eq!(
        view(&state, 0, ChallengeId::Fajr7).status,
        ChallengeStatus::NotStarted
    );
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();

    // Three days are missed; the seventh Fajr falls on the tenth day.
    for n in [0, 1, 3, 4, 6, 8] {
        assert!(!completed(&add(&mut state, n, TaskId::Fajr, 1)));
    }
    let seen = view(&state, 9, ChallengeId::Fajr7);
    assert_eq!(seen.status, ChallengeStatus::Active);
    assert_eq!(
        (seen.days_done, seen.days_needed, seen.window_left),
        (6, 7, 1)
    );

    let events = add(&mut state, 9, TaskId::Fajr, 1);

    let done = Event::ChallengeCompleted {
        date: day(9),
        challenge: ChallengeId::Fajr7,
    };
    assert!(events.contains(&done));
    assert_eq!(
        view(&state, 30, ChallengeId::Fajr7).status,
        ChallengeStatus::Completed
    );
}

#[test]
fn redoing_the_last_day_does_not_reward_the_challenge_twice() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();
    for n in 0..7 {
        add(&mut state, n, TaskId::Fajr, 1);
    }
    let fajr = TaskId::Fajr;
    state
        .apply(
            &now(6),
            Action::Remove {
                date: day(6),
                task: fajr,
                amount: 1,
            },
        )
        .unwrap();
    assert_eq!(
        view(&state, 6, ChallengeId::Fajr7).status,
        ChallengeStatus::Active
    );
    assert!(!completed(&add(&mut state, 6, fajr, 1)));
    assert_eq!(
        view(&state, 6, ChallengeId::Fajr7).status,
        ChallengeStatus::Completed
    );
}

#[test]
fn a_challenge_ends_when_its_window_is_over_and_can_be_restarted() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();
    for n in 0..5 {
        add(&mut state, n, TaskId::Fajr, 1);
    }
    assert_eq!(
        start(&mut state, 9, ChallengeId::Fajr7),
        Err(Error::ChallengeActive {
            challenge: ChallengeId::Fajr7
        })
    );
    let over = view(&state, 10, ChallengeId::Fajr7);
    assert_eq!(
        (over.status, over.days_done, over.window_left),
        (ChallengeStatus::Ended, 5, 0)
    );

    start(&mut state, 10, ChallengeId::Fajr7).unwrap();
    let fresh = view(&state, 10, ChallengeId::Fajr7);
    assert_eq!((fresh.started_on, fresh.days_done), (Some(day(10)), 0));
}

#[test]
fn the_last_day_of_the_window_can_still_be_corrected_the_next_day() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();
    for n in 0..6 {
        add(&mut state, n, TaskId::Fajr, 1);
    }
    let events = state
        .apply(
            &now(10),
            Action::Add {
                date: day(9),
                task: TaskId::Fajr,
                amount: 1,
            },
        )
        .unwrap();
    assert!(completed(&events));
}

#[test]
fn thirty_days_of_wird_have_a_window_of_forty() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Wird30).unwrap();
    start(&mut state, 0, ChallengeId::Istighfar30).unwrap();
    for n in 0..29 {
        add(&mut state, n, TaskId::Wird, 2);
    }
    assert_eq!(
        view(&state, 39, ChallengeId::Wird30).status,
        ChallengeStatus::Active
    );
    assert!(completed(&add(&mut state, 39, TaskId::Wird, 2)));
    let other = view(&state, 40, ChallengeId::Istighfar30);
    assert_eq!(
        (other.status, other.days_needed, other.window_days),
        (ChallengeStatus::Ended, 30, 40)
    );
}

#[test]
fn excused_days_do_not_use_up_the_window() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();
    add(&mut state, 0, TaskId::Fajr, 1);
    state
        .apply(&now(1), Action::StartPause { from: day(1) })
        .unwrap();
    let paused = view(&state, 20, ChallengeId::Fajr7);
    assert_eq!(
        (paused.status, paused.window_left),
        (ChallengeStatus::Active, 9)
    );

    state.apply(&now(21), Action::EndPause).unwrap();
    for n in 24..30 {
        add(&mut state, n, TaskId::Fajr, 1);
    }
    assert_eq!(
        view(&state, 29, ChallengeId::Fajr7).status,
        ChallengeStatus::Completed
    );
}

#[test]
fn a_challenge_cannot_be_started_for_a_switched_off_task() {
    let mut state = ChallengeState::new();
    let mut settings = Settings::default();
    settings.disabled.insert(TaskId::Wird);
    set(&mut state, 0, settings);
    assert_eq!(
        start(&mut state, 0, ChallengeId::Wird30),
        Err(Error::TaskDisabled { task: TaskId::Wird })
    );
}

#[test]
fn days_after_a_challenge_is_complete_are_not_counted() {
    let mut state = ChallengeState::new();
    start(&mut state, 0, ChallengeId::Fajr7).unwrap();
    for n in 0..10 {
        add(&mut state, n, TaskId::Fajr, 1);
    }

    let seen = view(&state, 9, ChallengeId::Fajr7);

    assert_eq!(seen.status, ChallengeStatus::Completed);
    assert_eq!((seen.days_done, seen.days_needed), (7, 7));
}
