use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::challenge::Run;
use crate::{ChallengeId, ChallengeStatus, Settings, TaskId};

/// What the caller knows about the present moment. The crate reads no clock
/// and computes no prayer times.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Now {
    pub today: NaiveDate,
    /// Today's prayers whose time has started.
    pub started: BTreeSet<TaskId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Tick a task, or count it up.
    Add {
        date: NaiveDate,
        task: TaskId,
        amount: u32,
    },
    /// Undo, or count down.
    Remove {
        date: NaiveDate,
        task: TaskId,
        amount: u32,
    },
    SetSettings {
        settings: Settings,
    },
    /// Excused days from `from` (today or yesterday) until switched off.
    StartPause {
        from: NaiveDate,
    },
    /// Today is a normal day again.
    EndPause,
    /// Starts it today, or starts it again once it is completed or ended.
    StartChallenge {
        challenge: ChallengeId,
    },
}

/// Something the UI turns into a reward.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    TaskCompleted {
        date: NaiveDate,
        task: TaskId,
    },
    GoalReached {
        date: NaiveDate,
    },
    BadgeEarned {
        date: NaiveDate,
        streak: u32,
    },
    ChallengeCompleted {
        date: NaiveDate,
        challenge: ChallengeId,
    },
}

/// Version of the stored document.
const VERSION: u64 = 1;

/// The streak lengths that earn a badge.
const BADGES: [u32; 4] = [3, 7, 30, 100];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Badge {
    pub streak: u32,
    /// The day it was earned.
    pub date: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Error {
    #[error("future_day")]
    FutureDay,
    #[error("day_read_only")]
    DayReadOnly,
    #[error("task_disabled")]
    TaskDisabled { task: TaskId },
    #[error("prayer_not_started")]
    PrayerNotStarted { task: TaskId },
    #[error("invalid_target")]
    InvalidTarget { task: TaskId, min: u32, max: u32 },
    #[error("no_task_enabled")]
    NoTaskEnabled,
    #[error("prayer_excused")]
    PrayerExcused { task: TaskId },
    #[error("pause_already_on")]
    PauseAlreadyOn,
    #[error("pause_not_on")]
    PauseNotOn,
    #[error("pause_date_not_allowed")]
    PauseDateNotAllowed,
    #[error("challenge_active")]
    ChallengeActive { challenge: ChallengeId },
    /// The stored document cannot be read. Keep the file.
    #[error("corrupt: {detail}")]
    Corrupt { detail: String },
    /// Written by a newer app. Keep the file.
    #[error("unsupported_version")]
    UnsupportedVersion { found: u64 },
}

/// Excused days, both ends included. `until` is `None` while switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pause {
    pub from: NaiveDate,
    pub until: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DayRecord {
    #[serde(deserialize_with = "valid_settings")]
    pub settings: Settings,
    pub counts: BTreeMap<TaskId, u32>,
    /// Tasks already rewarded on this day, so that redo stays quiet.
    pub rewarded: BTreeSet<TaskId>,
    pub goal_rewarded: bool,
}

impl DayRecord {
    pub fn new(settings: Settings) -> Self {
        DayRecord {
            settings,
            counts: BTreeMap::new(),
            rewarded: BTreeSet::new(),
            goal_rewarded: false,
        }
    }

    pub fn count(&self, task: TaskId) -> u32 {
        self.counts.get(&task).copied().unwrap_or(0)
    }

    pub fn is_done(&self, task: TaskId) -> bool {
        self.settings.is_enabled(task) && self.count(task) >= self.settings.target(task)
    }
}

/// Everything challenge mode remembers. One JSON document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeState {
    #[serde(deserialize_with = "current_version")]
    version: u64,
    #[serde(deserialize_with = "valid_settings")]
    pub(crate) settings: Settings,
    pub(crate) days: BTreeMap<NaiveDate, DayRecord>,
    pub(crate) pauses: Vec<Pause>,
    /// Streak length to the day its badge was earned.
    pub(crate) badges: BTreeMap<u32, NaiveDate>,
    pub(crate) challenges: BTreeMap<ChallengeId, Run>,
}

impl ChallengeState {
    pub fn new() -> Self {
        ChallengeState {
            version: VERSION,
            settings: Settings::default(),
            days: BTreeMap::new(),
            pauses: Vec::new(),
            badges: BTreeMap::new(),
            challenges: BTreeMap::new(),
        }
    }

    /// Reads a stored or restored document. Anything that cannot be read is an
    /// error: it is never replaced by an empty state.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let corrupt = |e: serde_json::Error| Error::Corrupt {
            detail: e.to_string(),
        };
        let document: serde_json::Value = serde_json::from_str(json).map_err(corrupt)?;
        match document.get("version").and_then(serde_json::Value::as_u64) {
            Some(found) if found > VERSION => Err(Error::UnsupportedVersion { found }),
            _ => serde_json::from_str(json).map_err(corrupt),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("the state has only string-like map keys")
    }

    /// Applies one action and returns the rewards it earned. On error the
    /// state is unchanged.
    pub fn apply(&mut self, now: &Now, action: Action) -> Result<Vec<Event>, Error> {
        match action {
            Action::Add { date, task, amount } => {
                self.check_recordable(now, date, task)?;
                if date == now.today && task.is_prayer() && !now.started.contains(&task) {
                    return Err(Error::PrayerNotStarted { task });
                }
                if task.is_prayer() && self.is_excused(date) {
                    return Err(Error::PrayerExcused { task });
                }
                let settings = self.settings_for(date).clone();
                let record = self
                    .days
                    .entry(date)
                    .or_insert_with(|| DayRecord::new(settings));
                // A tick is done or not; only counted tasks go past their target.
                let cap = if task.is_counted() { u32::MAX } else { 1 };
                let count = record.count(task).saturating_add(amount).min(cap);
                record.counts.insert(task, count);
            }
            Action::Remove { date, task, amount } => {
                self.check_recordable(now, date, task)?;
                if let Some(record) = self.days.get_mut(&date) {
                    let count = record.count(task).saturating_sub(amount);
                    record.counts.insert(task, count);
                }
            }
            Action::SetSettings { settings } => {
                settings.validate()?;
                if settings != self.settings {
                    self.keep_yesterday(now.today);
                }
                if let Some(record) = self.days.get_mut(&now.today) {
                    record.settings = settings.clone();
                }
                self.settings = settings;
            }
            Action::StartPause { from } => {
                if self.paused_since().is_some() {
                    return Err(Error::PauseAlreadyOn);
                }
                if from > now.today || !is_editable(from, now.today) {
                    return Err(Error::PauseDateNotAllowed);
                }
                self.pauses.push(Pause { from, until: None });
            }
            Action::EndPause => self.end_pause(now.today)?,
            Action::StartChallenge { challenge } => {
                if self.challenge(challenge, now.today).status == ChallengeStatus::Active {
                    return Err(Error::ChallengeActive { challenge });
                }
                let task = challenge.task();
                if !self.settings.is_enabled(task) {
                    return Err(Error::TaskDisabled { task });
                }
                let run = Run {
                    started_on: now.today,
                    rewarded: false,
                };
                self.challenges.insert(challenge, run);
            }
        }
        Ok(self.collect_rewards(now.today))
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Badges earned so far, smallest first. They are never taken back.
    pub fn badges(&self) -> Vec<Badge> {
        self.badges
            .iter()
            .map(|(&streak, &date)| Badge { streak, date })
            .collect()
    }

    /// When the pause now switched on began.
    pub fn paused_since(&self) -> Option<NaiveDate> {
        self.pauses
            .iter()
            .find(|p| p.until.is_none())
            .map(|p| p.from)
    }

    fn end_pause(&mut self, today: NaiveDate) -> Result<(), Error> {
        let index = self
            .pauses
            .iter()
            .position(|p| p.until.is_none())
            .ok_or(Error::PauseNotOn)?;
        let from = self.pauses[index].from;
        match today.pred_opt().filter(|&until| until >= from) {
            Some(until) => self.pauses[index].until = Some(until),
            // Switched off the day it started: it never happened.
            None if from == today => {
                self.pauses.remove(index);
            }
            // The device date went back before the pause began.
            None => return Err(Error::PauseDateNotAllowed),
        }
        Ok(())
    }

    /// Before the settings change, pins the old ones to yesterday, the only
    /// past day that can still be written to.
    fn keep_yesterday(&mut self, today: NaiveDate) {
        let Some(yesterday) = today.pred_opt() else {
            return;
        };
        let in_use = self
            .days
            .keys()
            .next()
            .is_some_and(|&first| first <= yesterday);
        if in_use {
            let old = &self.settings;
            self.days
                .entry(yesterday)
                .or_insert_with(|| DayRecord::new(old.clone()));
        }
    }

    pub(crate) fn settings_for(&self, date: NaiveDate) -> &Settings {
        self.days.get(&date).map_or(&self.settings, |r| &r.settings)
    }

    fn check_recordable(&self, now: &Now, date: NaiveDate, task: TaskId) -> Result<(), Error> {
        if date > now.today {
            return Err(Error::FutureDay);
        }
        if !is_editable(date, now.today) {
            return Err(Error::DayReadOnly);
        }
        if !self.settings_for(date).is_enabled(task) {
            return Err(Error::TaskDisabled { task });
        }
        Ok(())
    }

    /// Rewards not yet given for today and yesterday, the only days an action
    /// can change.
    fn collect_rewards(&mut self, today: NaiveDate) -> Vec<Event> {
        let mut events = Vec::new();
        for date in [today.pred_opt(), Some(today)].into_iter().flatten() {
            let score = self.score(date);
            let Some(record) = self.days.get_mut(&date) else {
                continue;
            };
            for task in TaskId::ALL {
                let hidden = score.excused && task.is_prayer();
                if !hidden && record.is_done(task) && record.rewarded.insert(task) {
                    events.push(Event::TaskCompleted { date, task });
                }
            }
            if score.goal_met() && !record.goal_rewarded {
                record.goal_rewarded = true;
                events.push(Event::GoalReached { date });
            }
        }
        let longest = self.streak(today).longest;
        for streak in BADGES.into_iter().filter(|&n| n <= longest) {
            if let Entry::Vacant(badge) = self.badges.entry(streak) {
                badge.insert(today);
                events.push(Event::BadgeEarned {
                    date: today,
                    streak,
                });
            }
        }
        for challenge in ChallengeId::ALL {
            let status = self.challenge(challenge, today).status;
            let Some(run) = self.challenges.get_mut(&challenge) else {
                continue;
            };
            if status == ChallengeStatus::Completed && !run.rewarded {
                run.rewarded = true;
                events.push(Event::ChallengeCompleted {
                    date: today,
                    challenge,
                });
            }
        }
        events
    }
}

fn current_version<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    match u64::deserialize(deserializer)? {
        VERSION => Ok(VERSION),
        other => Err(D::Error::custom(format!("version {other}"))),
    }
}

fn valid_settings<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Settings, D::Error> {
    let settings = Settings::deserialize(deserializer)?;
    settings.validate().map_err(D::Error::custom)?;
    Ok(settings)
}

impl Default for ChallengeState {
    fn default() -> Self {
        Self::new()
    }
}

/// Today and yesterday can be changed; older days are history.
pub(crate) fn is_editable(date: NaiveDate, today: NaiveDate) -> bool {
    date == today || Some(date) == today.pred_opt()
}
