//! Streak and rest days, worked out by replaying the history each time, so
//! there is no stored counter that could drift.
//!
//! Every day from the first recorded one counts. A day that is absent from the
//! log (the app was not opened) is a missed day unless it was excused.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::ChallengeState;
use crate::rules::Score;

const MET_DAYS_PER_REST_DAY: u32 = 7;
const MAX_REST_DAYS: u32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Streak {
    /// Days that met the goal, in a row.
    pub current: u32,
    pub longest: u32,
    /// Saved rest days, each covering one missed day.
    pub rest_days: u32,
}

/// What one day did to the streak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Met,
    /// Excused or unfinished today: nothing happens.
    Neutral,
    Rested,
    Missed,
}

impl Streak {
    pub(crate) fn step(&mut self, score: Score, is_today: bool) -> Outcome {
        if score.goal_met() {
            self.current += 1;
            self.longest = self.longest.max(self.current);
            if self.current.is_multiple_of(MET_DAYS_PER_REST_DAY) {
                self.rest_days = (self.rest_days + 1).min(MAX_REST_DAYS);
            }
            Outcome::Met
        } else if score.excused || is_today {
            Outcome::Neutral
        } else if self.current > 0 && self.rest_days > 0 {
            self.miss(1);
            Outcome::Rested
        } else {
            self.miss(1);
            Outcome::Missed
        }
    }

    fn miss(&mut self, days: u64) {
        match u32::try_from(days) {
            Ok(days) if days <= self.rest_days => self.rest_days -= days,
            _ => {
                self.current = 0;
                self.rest_days = 0;
            }
        }
    }
}

impl ChallengeState {
    pub fn streak(&self, today: NaiveDate) -> Streak {
        self.replay(today, today)
    }

    /// The streak after `through`, which is not after `today`.
    pub(crate) fn replay(&self, through: NaiveDate, today: NaiveDate) -> Streak {
        let mut streak = Streak::default();
        // The first day not replayed yet.
        let mut next: Option<NaiveDate> = None;
        for &date in self.days.range(..=through).map(|(date, _)| date) {
            if let Some(from) = next {
                streak.miss(self.days_not_excused(from, date));
            }
            streak.step(self.score(date), date == today);
            next = date.succ_opt();
        }
        if let Some(from) = next {
            // Days after the last record; today is not over yet.
            let end = if through == today {
                today
            } else {
                through.succ_opt().unwrap_or(through)
            };
            streak.miss(self.days_not_excused(from, end));
        }
        streak
    }

    /// Days in `from..end` outside every pause.
    fn days_not_excused(&self, from: NaiveDate, end: NaiveDate) -> u64 {
        if from >= end {
            return 0;
        }
        let mut spans: Vec<(NaiveDate, NaiveDate)> = self
            .pauses
            .iter()
            .map(|p| {
                let until = p.until.and_then(|d| d.succ_opt()).unwrap_or(end);
                (p.from.max(from), until.min(end))
            })
            .collect();
        spans.sort();
        let mut days = (end - from).num_days();
        let mut covered_to = from;
        for (start, stop) in spans {
            let start = start.max(covered_to);
            if stop > start {
                days -= (stop - start).num_days();
                covered_to = stop;
            }
        }
        days.unsigned_abs()
    }
}
