//! Rules of Samt's "challenge mode": daily worship tasks, points, streak,
//! badges and challenges. Pure logic: no clock, no files, no user-visible text.

mod challenge;
mod path;
mod rules;
#[cfg(feature = "sample-data")]
mod sample;
mod state;
mod streak;
mod task;
mod view;

pub use challenge::{ChallengeId, ChallengeStatus, ChallengeView};
pub use path::{DayStatus, PathDay, WeekComparison};
pub use state::{Action, Badge, ChallengeState, Error, Event, Now};
pub use streak::Streak;
pub use task::{GoalLevel, Settings, TaskId};
pub use view::{DayView, TaskView};
