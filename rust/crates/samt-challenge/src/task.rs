use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskId {
    Fajr,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
    AdhkarMorning,
    AdhkarEvening,
    Tasbih,
    Istighfar,
    Wird,
}

const MAX_PHRASES: u32 = 10_000;
/// Pages of the common printed mushaf.
const MAX_WIRD_PAGES: u32 = 604;

impl TaskId {
    pub const PRAYERS: [TaskId; 5] = [
        TaskId::Fajr,
        TaskId::Dhuhr,
        TaskId::Asr,
        TaskId::Maghrib,
        TaskId::Isha,
    ];

    pub const ALL: [TaskId; 10] = [
        TaskId::Fajr,
        TaskId::Dhuhr,
        TaskId::Asr,
        TaskId::Maghrib,
        TaskId::Isha,
        TaskId::AdhkarMorning,
        TaskId::AdhkarEvening,
        TaskId::Tasbih,
        TaskId::Istighfar,
        TaskId::Wird,
    ];

    pub fn is_prayer(self) -> bool {
        Self::PRAYERS.contains(&self)
    }

    pub fn points(self) -> u32 {
        match self {
            TaskId::Tasbih | TaskId::Istighfar => 5,
            TaskId::Wird => 15,
            _ => 10,
        }
    }

    /// Whether the user counts this task up and may change its target.
    pub fn is_counted(self) -> bool {
        matches!(self, TaskId::Tasbih | TaskId::Istighfar | TaskId::Wird)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalLevel {
    Light,
    #[default]
    Medium,
    Strong,
}

impl GoalLevel {
    pub fn points(self) -> u32 {
        match self {
            GoalLevel::Light => 40,
            GoalLevel::Medium => 70,
            GoalLevel::Strong => 100,
        }
    }
}

/// What the user can change. Each recorded day keeps the copy that applied to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub goal: GoalLevel,
    pub disabled: BTreeSet<TaskId>,
    pub tasbih_target: u32,
    pub istighfar_target: u32,
    pub wird_pages: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            goal: GoalLevel::default(),
            disabled: BTreeSet::new(),
            tasbih_target: 100,
            istighfar_target: 100,
            wird_pages: 2,
        }
    }
}

impl Settings {
    pub fn is_enabled(&self, task: TaskId) -> bool {
        !self.disabled.contains(&task)
    }

    pub fn target(&self, task: TaskId) -> u32 {
        match task {
            TaskId::Tasbih => self.tasbih_target,
            TaskId::Istighfar => self.istighfar_target,
            TaskId::Wird => self.wird_pages,
            _ => 1,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        for task in TaskId::ALL.into_iter().filter(|t| t.is_counted()) {
            let max = if task == TaskId::Wird {
                MAX_WIRD_PAGES
            } else {
                MAX_PHRASES
            };
            if !(1..=max).contains(&self.target(task)) {
                return Err(Error::InvalidTarget { task, min: 1, max });
            }
        }
        if TaskId::ALL.into_iter().all(|t| !self.is_enabled(t)) {
            return Err(Error::NoTaskEnabled);
        }
        Ok(())
    }
}
