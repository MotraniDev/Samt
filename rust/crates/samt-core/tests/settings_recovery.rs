//! A `settings.json` that cannot be read in full is never lost to a save.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use samt_core::{SettingsJson, SettingsStore};

/// An empty folder of this test's own, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("samt-recovery-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    fn store(&self) -> SettingsStore {
        SettingsStore::new(self.file())
    }

    /// The contents of the copies kept beside the file, sorted.
    fn copies(&self) -> Vec<Vec<u8>> {
        let mut found: Vec<Vec<u8>> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.starts_with("settings.unreadable-") && name.ends_with(".json")
            })
            .map(|e| fs::read(e.path()).unwrap())
            .collect();
        found.sort();
        found
    }

    /// Loads and saves, as the app does when a setting changes.
    fn load_and_save(&self) {
        let store = self.store();
        store.save(&store.load_or_default()).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// French settings holding `reminders`, written as JSON.
fn french_with(reminders: &str) -> String {
    let mut settings = SettingsJson::create_default();
    settings.language = "fr".into();
    SettingsJson::serialize(&settings).unwrap().replace(
        "\"userCalendarReminders\": []",
        &format!("\"userCalendarReminders\": [{reminders}]"),
    )
}

const GOOD: &str =
    r#"{"id": "11111111-1111-4111-8111-111111111111", "title": "Good", "civilDate": "2027-01-05"}"#;
const NO_DATE: &str = r#"{"id": "22222222-2222-4222-8222-222222222222", "title": "No date"}"#;

#[test]
fn a_file_that_does_not_parse_is_copied_before_it_is_replaced() {
    for (name, broken) in [
        ("syntax", &b"{ broken"[..]),
        ("empty", &b""[..]),
        ("bytes", &[0xff, 0xfe, 0x00][..]),
    ] {
        let folder = Folder::new(name);
        fs::write(folder.file(), broken).unwrap();

        folder.load_and_save();

        assert_eq!(folder.copies(), [broken.to_vec()], "{name}");
        let saved = fs::read_to_string(folder.file()).unwrap();
        assert!(SettingsJson::deserialize(&saved).is_ok(), "{name}");
    }
}

#[test]
fn an_earlier_copy_is_never_replaced() {
    let folder = Folder::new("twice");
    for broken in ["{ one", "{ two"] {
        fs::write(folder.file(), broken).unwrap();
        folder.load_and_save();
    }
    assert_eq!(folder.copies(), [b"{ one".to_vec(), b"{ two".to_vec()]);
}

#[test]
fn a_file_that_reads_in_full_is_replaced_without_a_copy() {
    let folder = Folder::new("good");
    folder.load_and_save(); // no file yet
    fs::write(folder.file(), french_with(GOOD)).unwrap();
    folder.load_and_save();
    folder.load_and_save();
    assert!(folder.copies().is_empty());
}

#[test]
fn one_bad_reminder_does_not_lose_the_rest() {
    let folder = Folder::new("reminder");
    let original = french_with(&format!("{GOOD}, {NO_DATE}"));
    fs::write(folder.file(), &original).unwrap();

    let loaded = folder.store().load_or_default();
    assert_eq!(loaded.language, "fr");
    let titles: Vec<&str> = loaded
        .user_calendar_reminders
        .iter()
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(titles, ["Good"]);

    // The one left out is still in the copy.
    folder.load_and_save();
    assert_eq!(folder.copies(), [original.into_bytes()]);
}

#[test]
fn a_reminder_without_an_id_is_kept() {
    let folder = Folder::new("id");
    let original = french_with(r#"{"title": "No id", "civilDate": "2027-01-05"}"#);
    fs::write(folder.file(), original).unwrap();

    folder.load_and_save();

    let saved = folder.store().load_or_default();
    assert_eq!(saved.user_calendar_reminders.len(), 1);
    assert!(!saved.user_calendar_reminders[0].id.is_nil());
    assert!(folder.copies().is_empty());
}

#[test]
fn a_file_that_cannot_be_copied_is_left_alone() {
    let folder = Folder::new("locked");
    fs::write(folder.file(), "{ broken").unwrap();
    fs::set_permissions(folder.file(), fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads it anyway; there is nothing to show then.
    if fs::read(folder.file()).is_ok() {
        return;
    }

    let result = folder.store().save(&SettingsJson::create_default());

    assert!(result.is_err());
    fs::set_permissions(folder.file(), fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), "{ broken");
}
