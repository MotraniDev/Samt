//! Made-up history for debug builds (feature `sample-data`).

use chrono::{Days, NaiveDate};

use crate::{Action, ChallengeId, ChallengeState, Now, Settings, TaskId};

const MAX_SAMPLE_DAYS: u32 = 366;

impl ChallengeState {
    /// `days` days ending on `today`, built through the same actions a user
    /// takes: mostly good days, with short, missed and excused ones between.
    /// Today is left half done.
    pub fn sample(today: NaiveDate, days: u32) -> ChallengeState {
        let mut state = ChallengeState::new();
        let days = days.clamp(1, MAX_SAMPLE_DAYS);
        for ago in (0..days).rev() {
            let Some(date) = today.checked_sub_days(Days::new(ago.into())) else {
                continue;
            };
            let now = Now {
                today: date,
                started: TaskId::PRAYERS.into_iter().collect(),
            };
            let mut apply = |action| {
                // A sample action that does not fit the day is left out.
                let _ = state.apply(&now, action);
            };
            if ago + 1 == days {
                for challenge in ChallengeId::ALL {
                    apply(Action::StartChallenge { challenge });
                }
            }
            // The pattern counts back from today, so a long streak ends it.
            if ago == 17 {
                apply(Action::StartPause { from: date });
            } else if ago == 14 {
                apply(Action::EndPause);
            }
            let tasks: &[TaskId] = match ago {
                0 => &TaskId::ALL[..3],
                // Three absent days outlast the two rest days, then a short one.
                24..=26 => &[],
                23 => &TaskId::ALL[..2],
                // An excused day with little done.
                16 => &[TaskId::Tasbih],
                // A short day covered by a rest day.
                11 => &TaskId::ALL[..2],
                _ => &TaskId::ALL,
            };
            for &task in tasks {
                let amount = Settings::default().target(task);
                apply(Action::Add { date, task, amount });
            }
        }
        state
    }
}
