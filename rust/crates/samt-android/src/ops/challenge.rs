//! `challenge.*`: challenge mode. The rules live in `samt-challenge`; this file stores the
//! state next to the settings and tells the rules which prayers have started today.
//!
//! Two files, both replaced whole:
//! - `challenge.json`, the history. One that cannot be read is never written over:
//!   every op fails with `challenge_unreadable` or `challenge_newer` until
//!   `challenge.startOver` puts it aside under another name.
//! - `challenge-local.json`, the counter rounds and the choices that are not rules
//!   (sounds, first visit).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, FixedOffset, NaiveDate, TimeDelta, TimeZone as _, Utc};
use samt_challenge::{
    Action, Badge, ChallengeId, ChallengeState, ChallengeView, DayView, Error, Event, GoalLevel,
    Now, PathDay, Settings, Streak, TaskId, WeekComparison,
};
use samt_core::{KnownLocations, LatinDigits, PrayerEngine, PrayerEvent};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::backup::Refusal;
use crate::reply::{self, OpError, OpResult};
use crate::store;

pub(super) const STATE_FILE: &str = "challenge.json";
pub(super) const LOCAL_FILE: &str = "challenge-local.json";
/// Days of the path the screen draws.
const PATH_DAYS: u32 = 30;
const UNREADABLE: &str = "challenge_unreadable";
const NEWER: &str = "challenge_newer";

/// The UI and the Adhkar reader share the process: one op at a time.
static WRITING: Mutex<()> = Mutex::new(());

type Op = fn(&Context, Value) -> OpResult;

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    let op: Op = match name {
        "view" => view,
        "add" => add,
        "remove" => remove,
        "setSettings" => set_settings,
        "startPause" => start_pause,
        "endPause" => end_pause,
        "startChallenge" => start_challenge,
        "adhkarDone" => adhkar_done,
        "startOver" => start_over,
        "local" => local,
        "count" => count,
        "resetCounter" => reset_counter,
        "setPrefs" => set_prefs,
        #[cfg(feature = "sample-data")]
        "clearSample" => sample::clear,
        _ => return None,
    };
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    Some(Context::new(args.clone()).and_then(|context| op(&context, args)))
}

/// What every op needs: where the files are, and the moment.
struct Context {
    directory: PathBuf,
    now: Now,
    now_ms: i64,
    /// Today's five prayers, at the active location.
    prayers: Vec<(TaskId, DateTime<FixedOffset>)>,
    /// When the next prayer starts, or the next day.
    next_change_ms: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContextArgs {
    path: String,
    now_ms: Option<i64>,
}

impl Context {
    fn new(args: Value) -> Result<Self, OpError> {
        let args: ContextArgs = reply::args(args)?;
        let now = match args.now_ms {
            Some(ms) => DateTime::from_timestamp_millis(ms)
                .ok_or_else(|| OpError::invalid_field("nowMs"))?,
            None => Utc::now(),
        };

        let settings = store::load(&args.path);
        let location = settings
            .get_active_location()
            .cloned()
            .unwrap_or_else(KnownLocations::kennadsa);
        let zone = KnownLocations::resolve_timezone(
            &location.time_zone_id,
            location.country_code.as_deref(),
        );
        let local = now.with_timezone(&zone).fixed_offset();
        let today = local.date_naive();
        let schedule = PrayerEngine::calculate(
            today,
            &location,
            &settings.get_active_calculation_profile(),
            Some(zone),
        );
        let prayers: Vec<_> = [
            (TaskId::Fajr, PrayerEvent::Fajr),
            (TaskId::Dhuhr, PrayerEvent::Dhuhr),
            (TaskId::Asr, PrayerEvent::Asr),
            (TaskId::Maghrib, PrayerEvent::Maghrib),
            (TaskId::Isha, PrayerEvent::Isha),
        ]
        .into_iter()
        .filter_map(|(task, event)| schedule.get(event).map(|time| (task, time)))
        .collect();

        // A zone that skips midnight for daylight saving starts its day an hour later.
        let tomorrow = today + TimeDelta::days(1);
        let midnight = [0, 1]
            .into_iter()
            .find_map(|hour| {
                zone.from_local_datetime(&tomorrow.and_hms_opt(hour, 0, 0)?)
                    .earliest()
            })
            .ok_or_else(|| OpError::new("no start of the next day"))?
            .timestamp_millis();
        let next_change_ms = prayers
            .iter()
            .map(|&(_, time)| time.timestamp_millis())
            .filter(|&ms| ms > local.timestamp_millis())
            .fold(midnight, i64::min);

        let directory = Path::new(&args.path)
            .parent()
            .ok_or_else(|| OpError::invalid_field("path"))?
            .to_path_buf();
        Ok(Context {
            directory,
            now: Now {
                today,
                started: prayers
                    .iter()
                    .filter(|&&(_, time)| time <= local)
                    .map(|&(task, _)| task)
                    .collect(),
            },
            now_ms: local.timestamp_millis(),
            prayers,
            next_change_ms,
        })
    }

    fn state_file(&self) -> PathBuf {
        self.directory.join(STATE_FILE)
    }

    /// The stored history, or `None` on a phone that has none yet.
    fn load(&self) -> Result<Option<Stored>, OpError> {
        let text = match fs::read_to_string(self.state_file()) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(OpError::new(UNREADABLE)),
        };
        Ok(Some(Stored {
            state: ChallengeState::from_json(&text).map_err(refusal)?,
            #[cfg(feature = "sample-data")]
            sample: sample::is_marked(&text),
        }))
    }

    fn load_or_new(&self) -> Result<Stored, OpError> {
        Ok(self.load()?.unwrap_or_default())
    }

    fn save(&self, stored: &Stored) -> Result<(), OpError> {
        #[cfg_attr(not(feature = "sample-data"), allow(unused_mut))]
        let mut text = stored.state.to_json();
        #[cfg(feature = "sample-data")]
        if stored.sample {
            sample::mark(&mut text);
        }
        write_whole(&self.state_file(), &text)
    }

    /// Everything the screens draw.
    fn view(&self, stored: &Stored) -> OpResult {
        let state = &stored.state;
        let today = self.now.today;
        let mut view = camel(serde_json::to_value(ViewData {
            today,
            day: state.day_view(&self.now, today),
            yesterday: today.pred_opt().map(|date| state.day_view(&self.now, date)),
            streak: state.streak(today),
            path: state.path(today, PATH_DAYS),
            week: state.weeks(today),
            badges: state.badges(),
            challenges: state.challenges(today),
            settings: state.settings().clone(),
            paused_since: state.paused_since(),
            sample: stored.is_sample(),
        })?);
        let mut times = Map::new();
        for &(task, time) in &self.prayers {
            if let Value::String(id) = serde_json::to_value(task)? {
                times.insert(id, json!(LatinDigits::time_hm(time)));
            }
        }
        view["times"] = Value::Object(times);
        view["nextChangeMs"] = json!(self.next_change_ms);
        view["local"] = serde_json::to_value(self.load_local()?)?;
        Ok(view)
    }

    /// Applies one action and saves.
    fn change(&self, mut stored: Stored, action: Action) -> OpResult {
        let events = stored.state.apply(&self.now, action).map_err(refusal)?;
        self.save(&stored)?;
        self.answer(&stored, &events)
    }

    /// The rewards of a change and the view after it.
    fn answer(&self, stored: &Stored, events: &[Event]) -> OpResult {
        Ok(json!({
            "events": camel(serde_json::to_value(events)?),
            "view": self.view(stored)?,
        }))
    }

    fn load_local(&self) -> Result<Local, OpError> {
        let mut local: Local = match fs::read(self.directory.join(LOCAL_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(error) if error.kind() == ErrorKind::NotFound => Local::default(),
            Err(error) => return Err(error.into()),
        };
        // The rounds that feed a daily task belong to their day.
        if local.counters.date != Some(self.now.today) {
            local.counters.date = Some(self.now.today);
            local.counters.tasbih = 0;
            local.counters.istighfar = 0;
        }
        Ok(local)
    }

    fn save_local(&self, local: &Local) -> Result<(), OpError> {
        let path = self.directory.join(LOCAL_FILE);
        // Bytes that could not be read are kept before new ones take their place.
        if fs::read(&path).is_ok_and(|bytes| serde_json::from_slice::<Local>(&bytes).is_err()) {
            fs::rename(&path, self.free_name("challenge-local.unreadable"))?;
        }
        write_whole(&path, &serde_json::to_string(local)?)
    }

    /// `<stem>.json`, or with a number when that one is taken.
    fn free_name(&self, stem: &str) -> PathBuf {
        let mut path = self.directory.join(format!("{stem}.json"));
        let mut number = self.now_ms;
        while path.exists() {
            path = self.directory.join(format!("{stem}-{number}.json"));
            number += 1;
        }
        path
    }
}

/// The file is written aside, flushed, and renamed over the old one.
fn write_whole(path: &Path, text: &str) -> Result<(), OpError> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let mut aside = path.as_os_str().to_owned();
    aside.push(".tmp");
    let mut file = File::create(&aside)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&aside, path)?;
    Ok(())
}

#[derive(Default)]
struct Stored {
    state: ChallengeState,
    /// Made up by a debug build.
    #[cfg(feature = "sample-data")]
    sample: bool,
}

impl Stored {
    fn is_sample(&self) -> bool {
        #[cfg(feature = "sample-data")]
        return self.sample;
        #[cfg(not(feature = "sample-data"))]
        false
    }
}

#[derive(Serialize)]
struct ViewData {
    today: NaiveDate,
    day: DayView,
    yesterday: Option<DayView>,
    streak: Streak,
    path: Vec<PathDay>,
    week: WeekComparison,
    badges: Vec<Badge>,
    challenges: Vec<ChallengeView>,
    settings: Settings,
    paused_since: Option<NaiveDate>,
    sample: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Local {
    sounds: bool,
    intro_seen: bool,
    counters: Counters,
}

impl Default for Local {
    fn default() -> Self {
        Local {
            sounds: true,
            intro_seen: false,
            counters: Counters::default(),
        }
    }
}

/// What the Tasbih screen shows in large. A reset starts a round again and takes
/// nothing from the day's task.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Counters {
    date: Option<NaiveDate>,
    tasbih: u32,
    istighfar: u32,
    /// Feeds no task, and lasts until reset.
    free: u32,
}

impl Counters {
    fn of(&mut self, mode: Mode) -> &mut u32 {
        match mode {
            Mode::Tasbih => &mut self.tasbih,
            Mode::Istighfar => &mut self.istighfar,
            Mode::Free => &mut self.free,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Tasbih,
    Istighfar,
    Free,
}

impl Mode {
    fn task(self) -> Option<TaskId> {
        match self {
            Mode::Tasbih => Some(TaskId::Tasbih),
            Mode::Istighfar => Some(TaskId::Istighfar),
            Mode::Free => None,
        }
    }
}

/// The most days and pauses a real history holds, many times over.
const MAX_HISTORY_DAYS: usize = 40_000;
const MAX_PAUSES: usize = 1_000;

/// Whether a text of a backup can become the history. Every streak is replayed over all
/// days and pauses, so their number is limited.
pub(super) fn check_state(text: &str) -> Result<(), Refusal> {
    match ChallengeState::from_json(text) {
        Ok(_) => {}
        Err(Error::UnsupportedVersion { .. }) => return Err(Refusal::Newer),
        Err(_) => return Err(Refusal::Damaged),
    }
    let document: Value = serde_json::from_str(text).map_err(|_| Refusal::Damaged)?;
    let days = document["days"].as_object().map_or(0, Map::len);
    let pauses = document["pauses"].as_array().map_or(0, Vec::len);
    if days > MAX_HISTORY_DAYS || pauses > MAX_PAUSES {
        return Err(Refusal::Damaged);
    }
    Ok(())
}

/// Whether a text of a backup can become `challenge-local.json`.
pub(super) fn check_local(text: &str) -> Result<(), Refusal> {
    // An object: serde would also read a struct from a list.
    let object: Map<String, Value> = serde_json::from_str(text).map_err(|_| Refusal::Damaged)?;
    serde_json::from_value::<Local>(Value::Object(object))
        .map(drop)
        .map_err(|_| Refusal::Damaged)
}

/// The codes the screens react to.
fn refusal(error: Error) -> OpError {
    match error {
        Error::Corrupt { .. } => OpError::new(UNREADABLE),
        Error::UnsupportedVersion { .. } => OpError::new(NEWER),
        Error::InvalidTarget { task, .. } => OpError::invalid_field(match task {
            TaskId::Tasbih => "tasbihTarget",
            TaskId::Istighfar => "istighfarTarget",
            _ => "wirdPages",
        }),
        other => OpError::new(other.to_string()),
    }
}

/// The bridge speaks camelCase. Only keys change: ids stay as the rules spell them.
fn camel(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    let mut words = key.split('_');
                    let mut name = words.next().unwrap_or_default().to_owned();
                    for word in words {
                        let mut letters = word.chars();
                        name.extend(letters.next().map(|c| c.to_ascii_uppercase()));
                        name.push_str(letters.as_str());
                    }
                    (name, camel(value))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(camel).collect()),
        other => other,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewArgs {
    /// Asked by debug builds. A build without sample data ignores it.
    #[serde(default)]
    #[cfg_attr(not(feature = "sample-data"), allow(dead_code))]
    seed_sample: bool,
}

fn view(context: &Context, args: Value) -> OpResult {
    #[cfg_attr(not(feature = "sample-data"), allow(unused_variables))]
    let args: ViewArgs = reply::args(args)?;
    let stored = match context.load()? {
        Some(stored) => stored,
        #[cfg(feature = "sample-data")]
        None if args.seed_sample => sample::seed(context)?,
        None => Stored::default(),
    };
    context.view(&stored)
}

#[derive(Deserialize)]
struct AmountArgs {
    /// Today when absent.
    date: Option<NaiveDate>,
    task: TaskId,
    amount: u32,
}

fn add(context: &Context, args: Value) -> OpResult {
    let AmountArgs { date, task, amount } = reply::args(args)?;
    let date = date.unwrap_or(context.now.today);
    context.change(context.load_or_new()?, Action::Add { date, task, amount })
}

fn remove(context: &Context, args: Value) -> OpResult {
    let AmountArgs { date, task, amount } = reply::args(args)?;
    let date = date.unwrap_or(context.now.today);
    context.change(
        context.load_or_new()?,
        Action::Remove { date, task, amount },
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsArgs {
    goal: GoalLevel,
    disabled: BTreeSet<TaskId>,
    tasbih_target: u32,
    istighfar_target: u32,
    wird_pages: u32,
}

fn set_settings(context: &Context, args: Value) -> OpResult {
    let args: SettingsArgs = reply::args(args)?;
    let settings = Settings {
        goal: args.goal,
        disabled: args.disabled,
        tasbih_target: args.tasbih_target,
        istighfar_target: args.istighfar_target,
        wird_pages: args.wird_pages,
    };
    context.change(context.load_or_new()?, Action::SetSettings { settings })
}

#[derive(Deserialize)]
struct PauseArgs {
    from: NaiveDate,
}

fn start_pause(context: &Context, args: Value) -> OpResult {
    let PauseArgs { from } = reply::args(args)?;
    context.change(context.load_or_new()?, Action::StartPause { from })
}

fn end_pause(context: &Context, _args: Value) -> OpResult {
    context.change(context.load_or_new()?, Action::EndPause)
}

#[derive(Deserialize)]
struct ChallengeArgs {
    challenge: ChallengeId,
}

fn start_challenge(context: &Context, args: Value) -> OpResult {
    let ChallengeArgs { challenge } = reply::args(args)?;
    context.change(context.load_or_new()?, Action::StartChallenge { challenge })
}

#[derive(Deserialize)]
struct AdhkarArgs {
    which: Which,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Which {
    Morning,
    Evening,
}

/// The Adhkar reader finished a set. Safe to call again, and quiet when the task is off.
fn adhkar_done(context: &Context, args: Value) -> OpResult {
    let AdhkarArgs { which } = reply::args(args)?;
    let today = context.now.today;
    let (task, date) = match which {
        Which::Morning => (TaskId::AdhkarMorning, today),
        // Read after midnight and before Fajr, it is still last evening's.
        Which::Evening if !context.now.started.contains(&TaskId::Fajr) => {
            (TaskId::AdhkarEvening, today.pred_opt().unwrap_or(today))
        }
        Which::Evening => (TaskId::AdhkarEvening, today),
    };
    let mut stored = context.load_or_new()?;
    let action = Action::Add {
        date,
        task,
        amount: 1,
    };
    match stored.state.apply(&context.now, action) {
        Ok(events) => {
            context.save(&stored)?;
            context.answer(&stored, &events)
        }
        Err(Error::TaskDisabled { .. }) => context.answer(&stored, &[]),
        Err(error) => Err(refusal(error)),
    }
}

/// The way out of a file that cannot be read: it is kept under another name.
fn start_over(context: &Context, _args: Value) -> OpResult {
    if context.load().is_ok() {
        return Err(OpError::new("challenge_readable"));
    }
    let kept = context.free_name(&format!("challenge-unreadable-{}", context.now.today));
    fs::rename(context.state_file(), kept)?;
    let stored = Stored::default();
    context.save(&stored)?;
    context.answer(&stored, &[])
}

fn local(context: &Context, _args: Value) -> OpResult {
    Ok(serde_json::to_value(context.load_local()?)?)
}

#[derive(Deserialize)]
struct TapArgs {
    mode: Mode,
    /// Negative to undo.
    by: i32,
}

/// A tap on the counter, or an undo: the round on screen and the day's task move together.
fn count(context: &Context, args: Value) -> OpResult {
    let TapArgs { mode, by } = reply::args(args)?;
    let mut local = context.load_local()?;
    let round = *local.counters.of(mode);
    // Undo reaches back to the last reset and no further.
    let next = if by < 0 {
        round.saturating_sub(by.unsigned_abs())
    } else {
        round.saturating_add(by.unsigned_abs())
    };

    let mut events = Vec::new();
    let mut stored = None;
    if let Some(task) = mode.task() {
        let mut history = context.load_or_new()?;
        let date = context.now.today;
        let amount = next.abs_diff(round);
        if amount > 0 {
            let action = if by < 0 {
                Action::Remove { date, task, amount }
            } else {
                Action::Add { date, task, amount }
            };
            events = history.state.apply(&context.now, action).map_err(refusal)?;
            context.save(&history)?;
        }
        stored = Some(history);
    }

    *local.counters.of(mode) = next;
    context.save_local(&local)?;
    Ok(json!({
        "events": camel(serde_json::to_value(events)?),
        // Null for the free counter, which changes nothing but itself.
        "view": stored.map(|history| context.view(&history)).transpose()?,
        "local": serde_json::to_value(local)?,
    }))
}

#[derive(Deserialize)]
struct ResetArgs {
    mode: Mode,
}

fn reset_counter(context: &Context, args: Value) -> OpResult {
    let ResetArgs { mode } = reply::args(args)?;
    let mut local = context.load_local()?;
    *local.counters.of(mode) = 0;
    context.save_local(&local)?;
    Ok(serde_json::to_value(local)?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrefsArgs {
    sounds: Option<bool>,
    intro_seen: Option<bool>,
}

fn set_prefs(context: &Context, args: Value) -> OpResult {
    let args: PrefsArgs = reply::args(args)?;
    let mut local = context.load_local()?;
    local.sounds = args.sounds.unwrap_or(local.sounds);
    local.intro_seen = args.intro_seen.unwrap_or(local.intro_seen);
    context.save_local(&local)?;
    Ok(serde_json::to_value(local)?)
}

#[cfg(feature = "sample-data")]
mod sample {
    //! Made-up history for debug builds. Nothing here is compiled into a release.

    use super::*;

    /// Marks a made-up file, so that only such a file can be cleared.
    const MARK: &str = "samtSampleData";
    const DAYS: u32 = 45;

    pub(super) fn is_marked(text: &str) -> bool {
        serde_json::from_str::<Value>(text).is_ok_and(|v| v[MARK] == true)
    }

    /// `text` is a JSON object with at least one field.
    pub(super) fn mark(text: &mut String) {
        text.insert_str(1, &format!("\"{MARK}\":true,"));
    }

    pub(super) fn seed(context: &Context) -> Result<Stored, OpError> {
        let today = context.now.today;
        let mut state = ChallengeState::sample(today, DAYS);
        // The sample ticks some of today's prayers whether or not their time came.
        for task in TaskId::PRAYERS {
            if !context.now.started.contains(&task) {
                let undo = Action::Remove {
                    date: today,
                    task,
                    amount: 1,
                };
                state.apply(&context.now, undo).map_err(refusal)?;
            }
        }
        let stored = Stored {
            state,
            sample: true,
        };
        context.save(&stored)?;
        Ok(stored)
    }

    pub(super) fn clear(context: &Context, _args: Value) -> OpResult {
        if !context.load()?.is_some_and(|stored| stored.sample) {
            return Err(OpError::new("not_sample"));
        }
        // An empty history, not a missing file: the sample must not come back.
        let stored = Stored::default();
        context.save(&stored)?;
        context.answer(&stored, &[])
    }
}
