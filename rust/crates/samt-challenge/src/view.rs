use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::rules::shown_tasks;
use crate::state::{DayRecord, is_editable};
use crate::{ChallengeState, Now, TaskId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskView {
    pub task: TaskId,
    pub count: u32,
    pub target: u32,
    /// What the task is worth.
    pub points: u32,
    pub done: bool,
    /// A prayer of today whose time has not started.
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayView {
    pub date: NaiveDate,
    pub editable: bool,
    pub excused: bool,
    /// Points earned.
    pub points: u32,
    /// Points that could be earned.
    pub available: u32,
    pub goal: u32,
    pub goal_met: bool,
    pub tasks: Vec<TaskView>,
}

impl ChallengeState {
    pub fn day_view(&self, now: &Now, date: NaiveDate) -> DayView {
        let record = self
            .days
            .get(&date)
            .cloned()
            .unwrap_or_else(|| DayRecord::new(self.settings.clone()));
        let score = self.score(date);
        let tasks = shown_tasks(&record.settings, score.excused)
            .map(|task| TaskView {
                task,
                count: record.count(task),
                target: record.settings.target(task),
                points: task.points(),
                done: record.is_done(task),
                locked: date == now.today && task.is_prayer() && !now.started.contains(&task),
            })
            .collect();
        DayView {
            date,
            editable: is_editable(date, now.today),
            excused: score.excused,
            points: score.points,
            available: score.available,
            goal: score.goal,
            goal_met: score.goal_met(),
            tasks,
        }
    }
}
