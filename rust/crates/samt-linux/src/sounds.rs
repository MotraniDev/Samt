//! The user's own Adhan files: copied into SAMT's data folder so moving or
//! deleting the original never silences an alert.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use rodio::Decoder;
use samt_core::{AppSettings, BuiltInSoundIds, UserSoundEntry};

pub const EXTENSIONS: [&str; 2] = ["mp3", "wav"];

const MAX_NAME_CHARS: usize = 48;

#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not an MP3 or WAV that can actually be decoded.
    Unsupported,
    Io(String),
}

/// `$XDG_DATA_HOME/samt/sounds`, falling back to `~/.local/share/samt/sounds`.
pub fn user_sounds_dir() -> PathBuf {
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        });
    data.join("samt").join("sounds")
}

/// Check that `source` plays, copy it into `dir`, and describe the copy.
pub fn import(source: &Path, dir: &Path) -> Result<UserSoundEntry, ImportError> {
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| EXTENSIONS.contains(&e.as_str()))
        .ok_or(ImportError::Unsupported)?;

    let io = |err: std::io::Error| ImportError::Io(err.to_string());
    let file = File::open(source).map_err(io)?;
    let decodes =
        Decoder::new(BufReader::new(file)).is_ok_and(|mut samples| samples.next().is_some());
    if !decodes {
        return Err(ImportError::Unsupported);
    }

    let id = format!("user-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    fs::create_dir_all(dir).map_err(io)?;
    let copy = dir.join(format!("{id}.{extension}"));
    fs::copy(source, &copy).map_err(io)?;

    let name: String = source
        .file_stem()
        .map(|s| s.to_string_lossy().chars().take(MAX_NAME_CHARS).collect())
        .unwrap_or_else(|| id.clone());
    Ok(UserSoundEntry {
        id,
        display_name: name,
        file_path: copy.to_string_lossy().into_owned(),
        extra: Default::default(),
    })
}

/// Add `entry` to the library and make it the Adhan.
pub fn add(settings: &mut AppSettings, entry: UserSoundEntry) {
    settings.adhan_sound_id = entry.id.clone();
    settings.user_sounds.push(entry);
}

/// Forget a user sound, delete SAMT's copy, and fall back to the built-in choices.
/// Files outside `dir` are never touched.
pub fn remove(settings: &mut AppSettings, id: &str, dir: &Path) {
    let Some(index) = settings.user_sounds.iter().position(|s| s.id == id) else {
        return;
    };
    let entry = settings.user_sounds.remove(index);
    let path = PathBuf::from(entry.file_path);
    if path.parent() == Some(dir)
        && let Err(err) = fs::remove_file(&path)
    {
        eprintln!("samt-linux: could not delete {} ({err})", path.display());
    }
    if settings.adhan_sound_id == id {
        settings.adhan_sound_id = BuiltInSoundIds::ADHAN_ALAQSA.into();
    }
    if settings.pre_alert_sound_id == id {
        settings.pre_alert_sound_id = BuiltInSoundIds::TAKBIR.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use samt_core::SettingsJson;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("samt-sounds-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A short silent 16-bit mono WAV.
    fn write_wav(path: &Path) {
        let data_len = 1600u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.resize(bytes.len() + data_len as usize, 0);
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn imported_sound_is_copied_selected_and_removable() {
        let root = scratch("roundtrip");
        let library = root.join("library");
        let original = root.join("My Adhan.WAV");
        write_wav(&original);
        let mut settings = SettingsJson::create_default();

        let entry = import(&original, &library).unwrap();
        let (id, copy) = (entry.id.clone(), PathBuf::from(&entry.file_path));
        add(&mut settings, entry);
        fs::remove_file(&original).unwrap();

        assert!(copy.exists(), "the copy survives losing the original");
        assert_eq!(settings.adhan_sound_id, id);
        assert_eq!(settings.user_sounds[0].display_name, "My Adhan");

        settings.pre_alert_sound_id = id.clone();
        remove(&mut settings, &id, &library);

        assert!(!copy.exists());
        assert!(settings.user_sounds.is_empty());
        assert_eq!(settings.adhan_sound_id, BuiltInSoundIds::ADHAN_ALAQSA);
        assert_eq!(settings.pre_alert_sound_id, BuiltInSoundIds::TAKBIR);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn files_that_do_not_play_are_rejected() {
        let root = scratch("reject");
        let library = root.join("library");
        let fake = root.join("notes.mp3");
        fs::write(&fake, "this is not audio").unwrap();
        let wrong_type = root.join("song.ogg");
        write_wav(&wrong_type);

        assert_eq!(
            import(&fake, &library).unwrap_err(),
            ImportError::Unsupported
        );
        assert_eq!(
            import(&wrong_type, &library).unwrap_err(),
            ImportError::Unsupported
        );
        assert!(!library.exists(), "nothing was copied");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn removing_never_deletes_a_file_outside_the_library() {
        let root = scratch("outside");
        let outside = root.join("keep.wav");
        write_wav(&outside);
        let mut settings = SettingsJson::create_default();
        add(
            &mut settings,
            UserSoundEntry {
                id: "user-external".into(),
                display_name: "External".into(),
                file_path: outside.to_string_lossy().into_owned(),
                extra: Default::default(),
            },
        );

        remove(&mut settings, "user-external", &root.join("library"));

        assert!(outside.exists());
        assert!(settings.user_sounds.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
