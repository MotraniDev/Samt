//! The path of past days, and this week against the user's own earlier weeks.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::ChallengeState;
use crate::streak::Outcome;

/// Longest path returned in one call.
const MAX_PATH_DAYS: u32 = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayStatus {
    Met,
    /// Some points, short of the goal.
    Partial,
    Missed,
    /// Short of the goal, covered by a saved rest day.
    Rested,
    /// Excused and short of the shrunk goal.
    Excused,
    Today,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathDay {
    pub date: NaiveDate,
    pub status: DayStatus,
    pub excused: bool,
    pub points: u32,
    /// `None` when nothing was ever recorded for the day.
    pub goal: Option<u32>,
    pub goal_met: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekComparison {
    /// The Saturday this week began.
    pub week_start: NaiveDate,
    pub this_week: u32,
    pub previous_week: u32,
    /// Best week before this one, zero when there is none.
    pub best_week: u32,
    pub best_week_start: Option<NaiveDate>,
}

/// Weeks start on Saturday.
fn week_start(date: NaiveDate) -> NaiveDate {
    let since_saturday = (date.weekday().num_days_from_monday() + 2) % 7;
    date.checked_sub_days(Days::new(since_saturday.into()))
        .unwrap_or(NaiveDate::MIN)
}

impl ChallengeState {
    /// Up to `days` days ending today, oldest first, none before the first
    /// recorded one.
    pub fn path(&self, today: NaiveDate, days: u32) -> Vec<PathDay> {
        let back = Days::new(days.clamp(1, MAX_PATH_DAYS).into());
        let oldest = today
            .checked_sub_days(back)
            .and_then(|d| d.succ_opt())
            .unwrap_or(NaiveDate::MIN);
        let first = self.days.keys().next().copied().unwrap_or(today);
        let start = first.max(oldest).min(today);
        // Replay what came before, then walk the shown days one by one.
        let mut streak = start
            .pred_opt()
            .map_or_else(Default::default, |before| self.replay(before, today));
        start
            .iter_days()
            .take_while(|&date| date <= today)
            .map(|date| {
                let score = self.score(date);
                let outcome = streak.step(score, date == today);
                let status = match outcome {
                    _ if date == today => DayStatus::Today,
                    Outcome::Met => DayStatus::Met,
                    _ if score.excused => DayStatus::Excused,
                    Outcome::Rested => DayStatus::Rested,
                    _ if score.points > 0 => DayStatus::Partial,
                    _ => DayStatus::Missed,
                };
                PathDay {
                    date,
                    status,
                    excused: score.excused,
                    points: score.points,
                    goal: (self.days.contains_key(&date) || date == today).then_some(score.goal),
                    goal_met: score.goal_met(),
                }
            })
            .collect()
    }

    pub fn weeks(&self, today: NaiveDate) -> WeekComparison {
        let mut totals: BTreeMap<NaiveDate, u32> = BTreeMap::new();
        for &date in self.days.range(..=today).map(|(date, _)| date) {
            let total = totals.entry(week_start(date)).or_default();
            *total = total.saturating_add(self.score(date).points);
        }
        let start = week_start(today);
        let previous = start.checked_sub_days(Days::new(7));
        let best = totals
            .range(..start)
            .filter(|&(_, &points)| points > 0)
            // The earliest week keeps the record when two are equal.
            .rev()
            .max_by_key(|&(_, &points)| points);
        WeekComparison {
            week_start: start,
            this_week: totals.get(&start).copied().unwrap_or(0),
            previous_week: previous.and_then(|p| totals.get(&p).copied()).unwrap_or(0),
            best_week: best.map_or(0, |(_, &points)| points),
            best_week_start: best.map(|(&week, _)| week),
        }
    }
}
