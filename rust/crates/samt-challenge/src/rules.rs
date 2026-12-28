//! What a day is worth: points, goal and excused days.

use chrono::NaiveDate;

use crate::{ChallengeState, Settings, TaskId};

/// A goal shrunk for an excused day does not go below this.
const MIN_EXCUSED_GOAL: u32 = 5;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Score {
    pub excused: bool,
    pub points: u32,
    pub available: u32,
    pub goal: u32,
}

impl Score {
    /// A goal of nothing (every task left is a hidden prayer) is never met.
    pub fn goal_met(self) -> bool {
        self.goal > 0 && self.points >= self.goal
    }
}

/// The tasks a day offers: those switched on, without prayers when excused.
pub(crate) fn shown_tasks(settings: &Settings, excused: bool) -> impl Iterator<Item = TaskId> {
    TaskId::ALL
        .into_iter()
        .filter(move |&t| settings.is_enabled(t) && !(excused && t.is_prayer()))
}

fn total(tasks: impl Iterator<Item = TaskId>) -> u32 {
    tasks.map(TaskId::points).sum()
}

impl ChallengeState {
    pub(crate) fn is_excused(&self, date: NaiveDate) -> bool {
        self.pauses
            .iter()
            .any(|p| p.from <= date && p.until.is_none_or(|until| date <= until))
    }

    pub(crate) fn score(&self, date: NaiveDate) -> Score {
        let excused = self.is_excused(date);
        let settings = self.settings_for(date);
        let points = self.days.get(&date).map_or(0, |record| {
            total(shown_tasks(settings, excused).filter(|&t| record.is_done(t)))
        });
        let all = total(shown_tasks(settings, false));
        let available = total(shown_tasks(settings, excused));
        let mut goal = settings.goal.points().min(all);
        if excused {
            // Shrunk in proportion to what is left without the prayers.
            goal = (goal * available)
                .checked_div(all)
                .unwrap_or(0)
                .max(MIN_EXCUSED_GOAL)
                .min(available);
        }
        Score {
            excused,
            points,
            available,
            goal,
        }
    }
}
