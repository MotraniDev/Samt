//! The settings file, shared by every op. Its schema is the desktop one (`samt-core`).

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use samt_core::{AppSettings, SettingsStore};

use crate::reply::OpError;

/// One writer at a time: the UI, alarms and receivers share the process.
static WRITING: Mutex<()> = Mutex::new(());

/// The settings at `path`, or the defaults when there is no file yet.
pub fn load(path: &str) -> AppSettings {
    SettingsStore::new(PathBuf::from(path)).load_or_default()
}

/// Loads, lets `change` edit, saves, and returns what was saved. Nothing is written when
/// `change` refuses.
pub fn update<T>(
    path: &str,
    change: impl FnOnce(&mut AppSettings) -> Result<T, OpError>,
) -> Result<(AppSettings, T), OpError> {
    // A panic elsewhere leaves no half-written state behind: the file is replaced whole.
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let store = SettingsStore::new(PathBuf::from(path));
    let mut settings = store.load_or_default();
    let result = change(&mut settings)?;
    store.save(&settings)?;
    Ok((load(path), result))
}
