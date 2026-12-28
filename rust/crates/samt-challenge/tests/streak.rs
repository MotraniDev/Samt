mod common;
use common::*;
use samt_challenge::*;

/// (current streak, rest days saved) seen on day `n`.
fn streak(state: &ChallengeState, n: i64) -> (u32, u32) {
    let s = state.streak(day(n));
    (s.current, s.rest_days)
}

#[test]
fn the_streak_counts_days_in_a_row_and_an_unfinished_today_does_not_break_it() {
    let mut state = light();
    assert_eq!(streak(&state, 0), (0, 0));
    meet(&mut state, 0..3);
    assert_eq!(streak(&state, 2), (3, 0));
    assert_eq!(streak(&state, 3), (3, 0));
    add(&mut state, 3, TaskId::Fajr, 1);
    assert_eq!(streak(&state, 3), (3, 0));
}

#[test]
fn an_unmet_or_absent_day_ends_the_streak_when_no_rest_day_is_saved() {
    let mut state = light();
    meet(&mut state, 0..3);
    add(&mut state, 3, TaskId::Fajr, 1);
    assert_eq!(streak(&state, 4), (0, 0));

    let mut state = light();
    meet(&mut state, 0..3);
    // Day 3 was never opened.
    meet(&mut state, [4]);
    assert_eq!(streak(&state, 4), (1, 0));
    assert_eq!(state.streak(day(4)).longest, 3);
}

#[test]
fn a_rest_day_is_saved_every_seven_met_days_up_to_two() {
    let mut state = light();
    meet(&mut state, 0..6);
    assert_eq!(streak(&state, 5), (6, 0));
    meet(&mut state, 6..7);
    assert_eq!(streak(&state, 6), (7, 1));
    meet(&mut state, 7..14);
    assert_eq!(streak(&state, 13), (14, 2));
    meet(&mut state, 14..21);
    assert_eq!(streak(&state, 20), (21, 2));
}

#[test]
fn a_missed_day_spends_a_rest_day_which_keeps_but_does_not_grow_the_streak() {
    let mut state = light();
    meet(&mut state, 0..14);
    // Day 14 missed.
    meet(&mut state, [15]);
    assert_eq!(streak(&state, 15), (15, 1));
    // Days 16 and 17 missed: the last rest day covers only the first.
    assert_eq!(streak(&state, 17), (15, 0));
    assert_eq!(streak(&state, 18), (0, 0));
}

#[test]
fn an_excused_day_never_breaks_the_streak_and_counts_when_met() {
    let mut state = light();
    meet(&mut state, 0..3);
    state
        .apply(&now(3), Action::StartPause { from: day(3) })
        .unwrap();
    // Days 3 to 5 left empty, day 6 meets the shrunk goal of 18.
    earn_without_prayers(&mut state, 6);
    assert_eq!(streak(&state, 6), (4, 0));
    assert_eq!(streak(&state, 40), (4, 0));
}

#[test]
fn ticking_yesterday_brings_the_streak_back() {
    let mut state = light();
    meet(&mut state, 0..2);
    for task in [TaskId::Fajr, TaskId::Dhuhr, TaskId::Asr] {
        add(&mut state, 2, task, 1);
    }
    assert_eq!(streak(&state, 3), (0, 0));

    let events = state
        .apply(
            &now(3),
            Action::Add {
                date: day(2),
                task: TaskId::Maghrib,
                amount: 1,
            },
        )
        .unwrap();

    assert_eq!(streak(&state, 3), (3, 0));
    assert!(events.contains(&Event::BadgeEarned {
        date: day(3),
        streak: 3
    }));
}

#[test]
fn a_device_date_moved_back_or_forward_destroys_nothing() {
    let mut state = light();
    meet(&mut state, 0..5);
    assert_eq!(streak(&state, 2), (3, 0));
    assert_eq!(streak(&state, -100), (0, 0));
    assert_eq!(streak(&state, 5000), (0, 0));
    add(&mut state, -100, TaskId::Fajr, 1);
    add(&mut state, 5000, TaskId::Fajr, 1);
    assert_eq!(streak(&state, 5), (5, 0));
}

#[test]
fn a_badge_is_earned_once_and_kept() {
    let mut state = light();
    let badges = |events: Vec<Event>| -> Vec<u32> {
        events
            .into_iter()
            .filter_map(|e| match e {
                Event::BadgeEarned { streak, .. } => Some(streak),
                _ => None,
            })
            .collect()
    };
    assert_eq!(badges(meet(&mut state, 0..7)), [3, 7]);
    // A break, then three more days.
    assert!(badges(meet(&mut state, 10..13)).is_empty());
    let earned: Vec<_> = state.badges().iter().map(|b| (b.streak, b.date)).collect();
    assert_eq!(earned, [(3, day(2)), (7, day(6))]);
}
