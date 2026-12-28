//! `backup.*`: the user's data in one file, and back.
//!
//! A backup holds the text of the files of [`FILES`], each a string, or `null` for one the
//! phone did not have (restoring erases it). One that could not be read is left out, and
//! restoring leaves that file as it is.
//!
//! A backup is untrusted: it is limited in size, checked in full before anything is
//! touched, and only the names of [`FILES`] are ever written. A restore is all or nothing:
//! the new files are written aside, a journal records the decision, and only then are they
//! put in place. A process that dies after the journal finishes at its next request.

use std::fs::{self, File};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use chrono::Utc;
use samt_core::{AppSettings, SettingsJson};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{challenge, library};
use crate::reply::{self, OpError, OpResult};

const FORMAT: &str = "samt.backup";
const VERSION: u64 = 1;
/// The whole backup, as text.
const MAX_BACKUP: usize = 16 * 1024 * 1024;
const SETTINGS_FILE: &str = "settings.json";

/// What a backup holds: the name, the largest size, and whether a text is good.
type Check = fn(&str) -> Result<(), Refusal>;
const FILES: [(&str, usize, Check); 4] = [
    (SETTINGS_FILE, 1024 * 1024, check_settings),
    (
        challenge::STATE_FILE,
        8 * 1024 * 1024,
        challenge::check_state,
    ),
    (challenge::LOCAL_FILE, 64 * 1024, challenge::check_local),
    (library::SHELF_FILE, 1024 * 1024, library::check_shelf),
];

const JOURNAL: &str = "restore.journal";
/// Where the data of before each restore is kept.
const COPIES: &str = "before-restore";
const KEPT_COPIES: usize = 3;

/// Why a file cannot be restored.
pub(super) enum Refusal {
    Damaged,
    Newer,
}

// ---- one restore at a time, and nobody writing meanwhile ----

static GATE: RwLock<()> = RwLock::new(());

/// Held for the time of one op.
pub(crate) enum Pass {
    Shared(#[expect(dead_code)] RwLockReadGuard<'static, ()>),
    Alone(#[expect(dead_code)] RwLockWriteGuard<'static, ()>),
}

fn alone() -> RwLockWriteGuard<'static, ()> {
    GATE.write().unwrap_or_else(PoisonError::into_inner)
}

/// Every op passes here first: it waits for a restore, and finishes one that was cut
/// short.
pub(crate) fn enter(op: &str, args: &Value) -> Pass {
    let folder = args["path"].as_str().and_then(|p| Path::new(p).parent());
    if op == "backup.restore" {
        let guard = alone();
        folder.map(recover);
        return Pass::Alone(guard);
    }
    if let Some(folder) = folder
        && folder.join(JOURNAL).exists()
    {
        let _alone = alone();
        recover(folder);
    }
    Pass::Shared(GATE.read().unwrap_or_else(PoisonError::into_inner))
}

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    Some(match name {
        "export" => reply::args(args).and_then(export),
        "inspect" => reply::args(args).and_then(inspect),
        "restore" => reply::args(args).and_then(restore),
        "previous" => reply::args(args).and_then(previous),
        _ => return None,
    })
}

// ---- the file ----

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    format: String,
    version: u64,
    created_at_ms: i64,
    checksum: String,
    files: Map<String, Value>,
}

/// Tells an accidentally changed file from a whole one (FNV-1a). Not a signature.
pub fn checksum(files: &Value) -> String {
    let hash = files
        .to_string()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

fn folder(settings_path: &str) -> Result<PathBuf, OpError> {
    Path::new(settings_path)
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| OpError::invalid_field("path"))
}

/// The backup of the files in `folder`, and the names left out because they cannot be read.
fn pack(folder: &Path, created_at_ms: i64) -> Result<(String, Vec<&'static str>), OpError> {
    let mut files = Map::new();
    let mut skipped = Vec::new();
    for (name, limit, check) in FILES {
        match fs::read(folder.join(name)) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) if text.len() <= limit && check(&text).is_ok() => {
                    files.insert(name.into(), Value::String(text));
                }
                _ => skipped.push(name),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => {
                files.insert(name.into(), Value::Null);
            }
            Err(_) => skipped.push(name),
        }
    }
    let files_value = Value::Object(files.clone());
    let text = serde_json::to_string(&Backup {
        format: FORMAT.into(),
        version: VERSION,
        created_at_ms,
        checksum: checksum(&files_value),
        files,
    })?;
    // Never a file that would be refused on the way back.
    if text.len() > MAX_BACKUP {
        return Err(OpError::new("backup_too_large"));
    }
    Ok((text, skipped))
}

/// A backup that passed every check: what to write per file, `None` to erase it.
struct Checked {
    created_at_ms: i64,
    changes: Vec<(&'static str, Option<String>)>,
}

fn unpack(text: &str) -> Result<Checked, OpError> {
    let damaged = || OpError::new("backup_damaged");
    if text.len() > MAX_BACKUP {
        return Err(OpError::new("backup_too_large"));
    }
    let value: Value = serde_json::from_str(text).map_err(|_| damaged())?;
    if value["format"] != FORMAT {
        return Err(OpError::new("backup_not_samt"));
    }
    if value["version"].as_u64().is_some_and(|v| v > VERSION) {
        return Err(OpError::new("backup_newer"));
    }
    let backup: Backup = serde_json::from_value(value).map_err(|_| damaged())?;
    if backup.version != VERSION
        || backup.checksum != checksum(&Value::Object(backup.files.clone()))
        || backup.files.is_empty()
        // A name of the file never becomes a path: only ours are looked at.
        || backup.files.keys().any(|k| FILES.iter().all(|(name, ..)| name != k))
    {
        return Err(damaged());
    }

    let mut changes = Vec::new();
    for (name, limit, check) in FILES {
        let refused = |why| {
            OpError::new(match why {
                Refusal::Damaged => format!("backup_damaged:{name}"),
                Refusal::Newer => "backup_newer".into(),
            })
        };
        match backup.files.get(name) {
            None => {}
            Some(Value::Null) => changes.push((name, None)),
            Some(Value::String(content)) if content.len() <= limit => {
                check(content).map_err(refused)?;
                changes.push((name, Some(content.clone())));
            }
            Some(_) => return Err(refused(Refusal::Damaged)),
        }
    }
    Ok(Checked {
        created_at_ms: backup.created_at_ms,
        changes,
    })
}

/// The most places and alert rules a real file has, many times over.
const MAX_PLACES: usize = 500;
const MAX_RULES: usize = 200;

fn check_settings(text: &str) -> Result<(), Refusal> {
    let value: Value = serde_json::from_str(text).map_err(|_| Refusal::Damaged)?;
    // Without it any object would pass as settings, all defaults.
    let schema = value["schemaVersion"].as_i64().ok_or(Refusal::Damaged)?;
    if schema > i64::from(AppSettings::CURRENT_SCHEMA_VERSION) {
        return Err(Refusal::Newer);
    }
    let settings: AppSettings = serde_json::from_value(value).map_err(|_| Refusal::Damaged)?;
    let placed = settings
        .locations
        .iter()
        .all(|l| (-90.0..=90.0).contains(&l.latitude) && (-180.0..=180.0).contains(&l.longitude));
    if !placed
        || settings.locations.len() > MAX_PLACES
        || settings.notification_rules.len() > MAX_RULES
    {
        return Err(Refusal::Damaged);
    }
    // What the app will read back.
    SettingsJson::deserialize(text)
        .map(drop)
        .map_err(|_| Refusal::Damaged)
}

// ---- the ops ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MomentArgs {
    path: String,
    now_ms: Option<i64>,
}

fn export(args: MomentArgs) -> OpResult {
    let now = args.now_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
    let (text, skipped) = pack(&folder(&args.path)?, now)?;
    Ok(json!({ "text": text, "skipped": skipped }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TextArgs {
    path: String,
    now_ms: Option<i64>,
    text: String,
}

/// What a restore would do, by file name.
fn summary(folder: &Path, checked: &Checked) -> Value {
    let present = |name: &str| folder.join(name).is_file();
    let replace: Vec<&str> = checked
        .changes
        .iter()
        .filter(|(_, content)| content.is_some())
        .map(|&(name, _)| name)
        .collect();
    let erase: Vec<&str> = checked
        .changes
        .iter()
        .filter(|(name, content)| content.is_none() && present(name))
        .map(|&(name, _)| name)
        .collect();
    let keep: Vec<&str> = FILES
        .iter()
        .map(|&(name, ..)| name)
        .filter(|name| present(name) && checked.changes.iter().all(|(n, _)| n != name))
        .collect();
    json!({
        "createdAtMs": checked.created_at_ms,
        "replace": replace,
        "erase": erase,
        "keep": keep,
    })
}

fn inspect(args: TextArgs) -> OpResult {
    let checked = unpack(&args.text)?;
    Ok(summary(&folder(&args.path)?, &checked))
}

fn restore(args: TextArgs) -> OpResult {
    let checked = unpack(&args.text)?;
    let folder = folder(&args.path)?;
    let done = summary(&folder, &checked);
    let now = args.now_ms.unwrap_or_else(|| Utc::now().timestamp_millis());
    replace(&folder, &checked.changes, now).map_err(|_| OpError::new("backup_failed"))?;
    Ok(done)
}

// ---- all or nothing ----

fn aside(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.restoring"))
}

fn write_flushed(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Journal {
    write: Vec<String>,
    remove: Vec<String>,
}

fn known(name: &str) -> bool {
    FILES.iter().any(|&(n, ..)| n == name)
}

/// Puts the prepared files in place. Safe to run again from the start.
fn apply(folder: &Path, journal: &Journal) -> std::io::Result<()> {
    for name in journal.write.iter().filter(|n| known(n)) {
        let prepared = aside(folder, name);
        if prepared.exists() {
            fs::rename(prepared, folder.join(name))?;
        }
    }
    for name in journal.remove.iter().filter(|n| known(n)) {
        remove_if_there(&folder.join(name))?;
    }
    fs::remove_file(folder.join(JOURNAL))
}

/// Finishes a restore the process did not live to finish.
fn recover(folder: &Path) {
    let Ok(bytes) = fs::read(folder.join(JOURNAL)) else {
        return;
    };
    match serde_json::from_slice::<Journal>(&bytes) {
        // A failure leaves the journal, and the next request tries again.
        Ok(journal) => drop(apply(folder, &journal)),
        // Written whole before it is named so: this is not ours to act on.
        Err(_) => drop(fs::remove_file(folder.join(JOURNAL))),
    }
}

fn clear_prepared(folder: &Path) {
    for (name, ..) in FILES {
        let _ = fs::remove_file(aside(folder, name));
    }
}

/// The copies of earlier data, oldest first.
fn copies(folder: &Path) -> Vec<(i64, PathBuf)> {
    let mut found: Vec<(i64, PathBuf)> = fs::read_dir(folder.join(COPIES))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let at = entry.file_name().to_str()?.parse().ok()?;
            Some((at, entry.path()))
        })
        .collect();
    found.sort();
    found
}

/// Copies the current files, byte for byte, under the moment of the restore.
fn keep_copy(folder: &Path, now: i64) -> std::io::Result<()> {
    let present: Vec<&str> = FILES
        .iter()
        .map(|&(name, ..)| name)
        .filter(|name| folder.join(name).is_file())
        .collect();
    if present.is_empty() {
        return Ok(());
    }
    let copy = folder.join(COPIES).join(now.to_string());
    fs::create_dir_all(&copy)?;
    for name in present {
        write_flushed(&copy.join(name), &fs::read(folder.join(name))?)?;
    }
    let all = copies(folder);
    for (_, old) in &all[..all.len().saturating_sub(KEPT_COPIES)] {
        let _ = fs::remove_dir_all(old);
    }
    Ok(())
}

fn replace(folder: &Path, changes: &[(&str, Option<String>)], now: i64) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    clear_prepared(folder);
    // What is there now, to put back if a step fails.
    let before: Vec<(&str, Option<Vec<u8>>)> = changes
        .iter()
        .map(|&(name, _)| (name, fs::read(folder.join(name)).ok()))
        .collect();
    keep_copy(folder, now)?;

    let mut journal = Journal::default();
    let prepared = (|| {
        for (name, content) in changes {
            match content {
                Some(text) => {
                    write_flushed(&aside(folder, name), text.as_bytes())?;
                    journal.write.push((*name).into());
                }
                None => journal.remove.push((*name).into()),
            }
        }
        let draft = folder.join(format!("{JOURNAL}.tmp"));
        write_flushed(&draft, &serde_json::to_vec(&journal)?)?;
        // The decision: from here the restore is finished even after a crash.
        fs::rename(draft, folder.join(JOURNAL))
    })();

    let done = prepared.and_then(|()| apply(folder, &journal));
    if done.is_err() {
        let _ = fs::remove_file(folder.join(JOURNAL));
        clear_prepared(folder);
        for (name, bytes) in before {
            let target = folder.join(name);
            let _ = match bytes {
                Some(bytes) => fs::write(target, bytes),
                None => remove_if_there(&target),
            };
        }
    }
    done
}

#[derive(Deserialize)]
struct PathArgs {
    path: String,
}

/// The data as it was before the last restore, as a backup of its own.
fn previous(args: PathArgs) -> OpResult {
    let Some((saved_at, copy)) = copies(&folder(&args.path)?).pop() else {
        return Ok(Value::Null);
    };
    let (text, _) = pack(&copy, saved_at)?;
    Ok(json!({ "savedAtMs": saved_at, "text": text }))
}
