mod common;
use common::*;
use samt_challenge::*;

#[test]
fn the_path_shows_what_happened_on_each_day_since_the_first() {
    let mut state = light();
    meet(&mut state, 0..7); // seven met days save a rest day
    add(&mut state, 7, TaskId::Fajr, 1); // short, covered by the rest day
    meet(&mut state, [8]);
    add(&mut state, 9, TaskId::Fajr, 1); // short, nothing left to cover it
    // Day 10 never opened.
    state
        .apply(&now(11), Action::StartPause { from: day(11) })
        .unwrap();
    state.apply(&now(12), Action::EndPause).unwrap();

    let path = state.path(day(12), 90);

    use DayStatus::*;
    let statuses: Vec<_> = path.iter().map(|d| d.status).collect();
    assert_eq!(
        statuses,
        [
            Met, Met, Met, Met, Met, Met, Met, Rested, Met, Partial, Missed, Excused, Today
        ]
    );
    assert_eq!(path[0].date, day(0));
    assert_eq!((path[7].points, path[7].goal), (10, Some(40)));
    assert_eq!((path[10].points, path[10].goal), (0, None));
}

#[test]
fn a_shorter_path_still_knows_the_rest_days_saved_before_it() {
    let mut state = light();
    meet(&mut state, 0..7);
    meet(&mut state, [8]);

    let path = state.path(day(8), 3);

    let seen: Vec<_> = path.iter().map(|d| (d.date, d.status)).collect();
    assert_eq!(
        seen,
        [
            (day(6), DayStatus::Met),
            (day(7), DayStatus::Rested),
            (day(8), DayStatus::Today)
        ]
    );
    assert!(path[2].goal_met);
}

#[test]
fn a_new_state_has_only_today_on_its_path() {
    let path = ChallengeState::new().path(day(3), 30);
    assert_eq!(path.len(), 1);
    assert_eq!((path[0].date, path[0].status), (day(3), DayStatus::Today));
}

#[test]
fn this_week_is_compared_with_last_week_and_the_best_one_from_saturday() {
    let mut state = light();
    meet(&mut state, [0, 1, 6]); // week of day 0 (Saturday to Friday): 150
    meet(&mut state, [7]); // next Saturday: 50
    meet(&mut state, [14]);
    add(&mut state, 15, TaskId::Fajr, 1); // this week: 60

    let weeks = state.weeks(day(15));

    assert_eq!(weeks.week_start, day(14));
    assert_eq!((weeks.this_week, weeks.previous_week), (60, 50));
    assert_eq!(
        (weeks.best_week, weeks.best_week_start),
        (150, Some(day(0)))
    );
}
