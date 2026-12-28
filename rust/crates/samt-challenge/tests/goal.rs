mod common;
use common::*;
use samt_challenge::*;

#[test]
fn the_goal_follows_the_level_but_never_exceeds_what_is_switched_on() {
    let mut state = ChallengeState::new();
    for (level, goal) in [
        (GoalLevel::Light, 40),
        (GoalLevel::Medium, 70),
        (GoalLevel::Strong, 95),
    ] {
        set(&mut state, 0, with_goal(level));
        assert_eq!(state.day_view(&now(0), day(0)).goal, goal);
    }
}

#[test]
fn reaching_the_goal_is_rewarded_once_a_day() {
    let mut state = ChallengeState::new();
    set(&mut state, 0, with_goal(GoalLevel::Light));

    let events = earn_fifty(&mut state, 0);
    let reached = Event::GoalReached { date: day(0) };
    assert_eq!(events.iter().filter(|e| **e == reached).count(), 1);
    assert!(state.day_view(&now(0), day(0)).goal_met);

    for task in [TaskId::Fajr, TaskId::Dhuhr] {
        state
            .apply(
                &now(0),
                Action::Remove {
                    date: day(0),
                    task,
                    amount: 1,
                },
            )
            .unwrap();
    }
    assert!(!state.day_view(&now(0), day(0)).goal_met);
    assert_eq!(add(&mut state, 0, TaskId::Fajr, 1), []);
}

#[test]
fn changing_settings_does_not_rewrite_past_days() {
    let mut state = ChallengeState::new();
    set(&mut state, 0, with_goal(GoalLevel::Light));
    earn_fifty(&mut state, 0);

    let mut stricter = with_goal(GoalLevel::Strong);
    stricter.disabled.insert(TaskId::Fajr);
    set(&mut state, 3, stricter);

    let past = state.day_view(&now(3), day(0));
    assert_eq!((past.points, past.goal, past.goal_met), (50, 40, true));
    assert_eq!(state.day_view(&now(3), day(3)).goal, 85);
}

#[test]
fn yesterday_keeps_its_settings_even_if_nothing_was_recorded_then() {
    let mut state = ChallengeState::new();
    add(&mut state, 0, TaskId::Fajr, 1);
    set(&mut state, 2, with_goal(GoalLevel::Light));

    assert_eq!(state.day_view(&now(2), day(1)).goal, 70);
    assert_eq!(state.day_view(&now(2), day(2)).goal, 40);
}

fn pause(state: &mut ChallengeState, n: i64, from: i64) -> Result<Vec<Event>, Error> {
    state.apply(&now(n), Action::StartPause { from: day(from) })
}

#[test]
fn an_excused_day_hides_the_prayers_and_shrinks_the_goal() {
    let mut state = ChallengeState::new();
    add(&mut state, 0, TaskId::Fajr, 1);
    pause(&mut state, 0, 0).unwrap();

    let view = state.day_view(&now(0), day(0));
    assert!(view.excused);
    assert!(view.tasks.iter().all(|t| !t.task.is_prayer()));
    assert_eq!((view.points, view.available, view.goal), (0, 45, 33));
    let tick = state.apply(
        &now(0),
        Action::Add {
            date: day(0),
            task: TaskId::Asr,
            amount: 1,
        },
    );
    assert_eq!(tick, Err(Error::PrayerExcused { task: TaskId::Asr }));

    for (level, goal) in [(GoalLevel::Light, 18), (GoalLevel::Strong, 45)] {
        set(&mut state, 0, with_goal(level));
        assert_eq!(state.day_view(&now(0), day(0)).goal, goal);
    }
}

#[test]
fn a_shrunk_goal_is_at_least_five_and_never_more_than_available() {
    let mut state = ChallengeState::new();
    let mut settings = with_goal(GoalLevel::Light);
    settings.disabled = [
        TaskId::AdhkarMorning,
        TaskId::AdhkarEvening,
        TaskId::Istighfar,
        TaskId::Wird,
    ]
    .into();
    set(&mut state, 0, settings.clone());
    pause(&mut state, 0, 0).unwrap();
    // 40 * 5 / 55 rounds down to 3.
    assert_eq!(state.day_view(&now(0), day(0)).goal, 5);

    settings.disabled.insert(TaskId::Tasbih);
    set(&mut state, 0, settings);
    let view = state.day_view(&now(0), day(0));
    assert_eq!((view.goal, view.available, view.goal_met), (0, 0, false));
}

#[test]
fn a_pause_can_start_yesterday_or_today_and_lasts_until_switched_off() {
    let mut state = ChallengeState::new();
    assert_eq!(pause(&mut state, 5, 3), Err(Error::PauseDateNotAllowed));
    assert_eq!(pause(&mut state, 5, 6), Err(Error::PauseDateNotAllowed));
    assert_eq!(
        state.apply(&now(5), Action::EndPause),
        Err(Error::PauseNotOn)
    );

    pause(&mut state, 5, 4).unwrap();
    assert_eq!(pause(&mut state, 5, 5), Err(Error::PauseAlreadyOn));
    assert_eq!(state.paused_since(), Some(day(4)));
    assert!(state.day_view(&now(9), day(9)).excused);

    state.apply(&now(9), Action::EndPause).unwrap();
    assert_eq!(state.paused_since(), None);
    assert!(state.day_view(&now(9), day(4)).excused);
    assert!(state.day_view(&now(9), day(8)).excused);
    assert!(!state.day_view(&now(9), day(9)).excused);
}

#[test]
fn a_pause_switched_off_the_day_it_started_leaves_nothing() {
    let mut state = ChallengeState::new();
    pause(&mut state, 0, 0).unwrap();
    state.apply(&now(0), Action::EndPause).unwrap();
    assert_eq!(state, ChallengeState::new());
}
