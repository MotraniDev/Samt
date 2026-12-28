mod common;
use common::*;
use samt_challenge::*;

#[test]
fn ticking_a_prayer_earns_ten_points_and_completes_the_task() {
    let mut state = ChallengeState::new();

    let events = add(&mut state, 0, TaskId::Fajr, 1);

    assert_eq!(
        events,
        [Event::TaskCompleted {
            date: day(0),
            task: TaskId::Fajr
        }]
    );
    let view = state.day_view(&now(0), day(0));
    assert_eq!(view.points, 10);
    let fajr = view.tasks.iter().find(|t| t.task == TaskId::Fajr).unwrap();
    assert!(fajr.done);
}

#[test]
fn a_prayer_cannot_be_ticked_before_its_time() {
    let mut state = ChallengeState::new();
    let morning = Now {
        today: day(0),
        started: [TaskId::Fajr].into(),
    };

    let result = state.apply(
        &morning,
        Action::Add {
            date: day(0),
            task: TaskId::Dhuhr,
            amount: 1,
        },
    );

    assert_eq!(
        result,
        Err(Error::PrayerNotStarted {
            task: TaskId::Dhuhr
        })
    );
    assert_eq!(state, ChallengeState::new());
}

#[test]
fn yesterday_can_be_corrected_but_older_and_future_days_cannot() {
    let mut state = ChallengeState::new();
    // Just after midnight: nothing has started today.
    let night = Now {
        today: day(5),
        started: Default::default(),
    };
    let isha = |date| Action::Add {
        date,
        task: TaskId::Isha,
        amount: 1,
    };

    assert!(state.apply(&night, isha(day(4))).is_ok());
    assert_eq!(state.apply(&night, isha(day(3))), Err(Error::DayReadOnly));
    assert_eq!(state.apply(&night, isha(day(6))), Err(Error::FutureDay));
    assert_eq!(state.day_view(&night, day(4)).points, 10);
}

#[test]
fn counted_tasks_earn_points_once_when_the_target_is_reached() {
    let mut state = ChallengeState::new();

    assert_eq!(add(&mut state, 0, TaskId::Tasbih, 99), []);
    assert_eq!(state.day_view(&now(0), day(0)).points, 0);
    assert_eq!(add(&mut state, 0, TaskId::Tasbih, 1).len(), 1);
    assert_eq!(add(&mut state, 0, TaskId::Tasbih, 50), []);
    assert_eq!(state.day_view(&now(0), day(0)).points, 5);

    assert_eq!(add(&mut state, 0, TaskId::Wird, 1), []);
    add(&mut state, 0, TaskId::Wird, 1);
    add(&mut state, 0, TaskId::AdhkarMorning, 1);
    add(&mut state, 0, TaskId::Istighfar, 100);
    // tasbih 5 + wird 15 + adhkar 10 + istighfar 5
    assert_eq!(state.day_view(&now(0), day(0)).points, 35);
}

#[test]
fn undo_removes_the_points_and_redo_does_not_reward_twice() {
    let mut state = ChallengeState::new();
    add(&mut state, 0, TaskId::Fajr, 1);
    add(&mut state, 0, TaskId::Fajr, 1); // a second tap changes nothing

    let undo = state
        .apply(
            &now(0),
            Action::Remove {
                date: day(0),
                task: TaskId::Fajr,
                amount: 1,
            },
        )
        .unwrap();

    assert_eq!(undo, []);
    assert_eq!(state.day_view(&now(0), day(0)).points, 0);
    assert_eq!(add(&mut state, 0, TaskId::Fajr, 1), []);
    assert_eq!(state.day_view(&now(0), day(0)).points, 10);
}

#[test]
fn a_disabled_task_is_not_listed_and_cannot_be_recorded() {
    let mut state = ChallengeState::new();
    let mut settings = Settings::default();
    settings.disabled.insert(TaskId::Wird);
    state
        .apply(&now(0), Action::SetSettings { settings })
        .unwrap();

    let view = state.day_view(&now(0), day(0));
    assert_eq!(view.tasks.len(), 9);
    assert_eq!(view.available, 80);
    let result = state.apply(
        &now(0),
        Action::Add {
            date: day(0),
            task: TaskId::Wird,
            amount: 2,
        },
    );
    assert_eq!(result, Err(Error::TaskDisabled { task: TaskId::Wird }));
}

#[test]
fn counted_targets_can_be_changed_within_limits() {
    let mut state = ChallengeState::new();
    let settings = Settings {
        tasbih_target: 33,
        ..Settings::default()
    };
    state
        .apply(&now(0), Action::SetSettings { settings })
        .unwrap();
    assert_eq!(add(&mut state, 0, TaskId::Tasbih, 33).len(), 1);

    for settings in [
        Settings {
            tasbih_target: 0,
            ..Settings::default()
        },
        Settings {
            istighfar_target: 10_001,
            ..Settings::default()
        },
        Settings {
            wird_pages: 605,
            ..Settings::default()
        },
    ] {
        let result = state.apply(&now(0), Action::SetSettings { settings });
        assert!(matches!(result, Err(Error::InvalidTarget { .. })));
    }

    let nothing = Settings {
        disabled: TaskId::ALL.into_iter().collect(),
        ..Settings::default()
    };
    let result = state.apply(&now(0), Action::SetSettings { settings: nothing });
    assert_eq!(result, Err(Error::NoTaskEnabled));
}
