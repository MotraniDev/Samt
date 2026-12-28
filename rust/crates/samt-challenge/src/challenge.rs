//! Challenges: a number of days of one task inside a longer window, so that a
//! missed day costs room in the window and nothing else.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{ChallengeState, TaskId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ChallengeId {
    #[serde(rename = "fajr_7")]
    Fajr7,
    #[serde(rename = "wird_30")]
    Wird30,
    #[serde(rename = "istighfar_30")]
    Istighfar30,
}

impl ChallengeId {
    pub const ALL: [ChallengeId; 3] = [
        ChallengeId::Fajr7,
        ChallengeId::Wird30,
        ChallengeId::Istighfar30,
    ];

    pub fn task(self) -> TaskId {
        match self {
            ChallengeId::Fajr7 => TaskId::Fajr,
            ChallengeId::Wird30 => TaskId::Wird,
            ChallengeId::Istighfar30 => TaskId::Istighfar,
        }
    }

    pub fn days_needed(self) -> u32 {
        match self {
            ChallengeId::Fajr7 => 7,
            _ => 30,
        }
    }

    pub fn window_days(self) -> u32 {
        match self {
            ChallengeId::Fajr7 => 10,
            _ => 40,
        }
    }
}

/// The latest start of one challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Run {
    pub started_on: NaiveDate,
    pub rewarded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeStatus {
    NotStarted,
    Active,
    Completed,
    /// The window passed first. It can be started again.
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeView {
    pub challenge: ChallengeId,
    pub status: ChallengeStatus,
    pub started_on: Option<NaiveDate>,
    pub days_done: u32,
    pub days_needed: u32,
    pub window_days: u32,
    /// Days of the window still usable, today included.
    pub window_left: u32,
}

/// No window stretches further than this, however long a pause lasted.
const MAX_SPAN_DAYS: usize = 3660;

impl ChallengeState {
    /// All challenges, started or not.
    pub fn challenges(&self, today: NaiveDate) -> Vec<ChallengeView> {
        ChallengeId::ALL
            .into_iter()
            .map(|c| self.challenge(c, today))
            .collect()
    }

    pub(crate) fn challenge(&self, challenge: ChallengeId, today: NaiveDate) -> ChallengeView {
        let run = self.challenges.get(&challenge);
        let (done, used) = run.map_or((0, 0), |run| {
            self.progress(challenge, run.started_on, today)
        });
        let status = match run {
            None => ChallengeStatus::NotStarted,
            Some(_) if done >= challenge.days_needed() => ChallengeStatus::Completed,
            Some(_) if used >= challenge.window_days() => ChallengeStatus::Ended,
            Some(_) => ChallengeStatus::Active,
        };
        ChallengeView {
            challenge,
            status,
            started_on: run.map(|run| run.started_on),
            days_done: done,
            days_needed: challenge.days_needed(),
            window_days: challenge.window_days(),
            window_left: challenge.window_days() - used,
        }
    }

    /// (days done, window days used up). A day uses the window when the task
    /// was done on it, or when it is past and was not excused.
    fn progress(&self, challenge: ChallengeId, start: NaiveDate, today: NaiveDate) -> (u32, u32) {
        let task = challenge.task();
        let (mut done, mut used) = (0, 0);
        for date in start.iter_days().take(MAX_SPAN_DAYS) {
            // Over once the window is full or the days are all there.
            if date > today || used == challenge.window_days() || done == challenge.days_needed() {
                break;
            }
            let excused = self.is_excused(date);
            let did = !(excused && task.is_prayer())
                && self.days.get(&date).is_some_and(|r| r.is_done(task));
            if did {
                done += 1;
            }
            if did || (!excused && date < today) {
                used += 1;
            }
        }
        (done, used)
    }
}
