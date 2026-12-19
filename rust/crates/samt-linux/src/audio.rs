use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rodio::source::{SineWave, Source};
use rodio::{Decoder, OutputStream, Sink};
use samt_core::{AppSettings, BuiltInSoundIds, SoundCatalogItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneKind {
    Soft,
    Takbir,
    Hayya,
}

enum AudioCmd {
    PlayFile { path: PathBuf, done: Option<Arc<dyn Fn() + Send + Sync>> },
    PlayTone { kind: ToneKind, done: Option<Arc<dyn Fn() + Send + Sync>> },
    Stop,
}

/// Resolve runtime audio asset directories without embedding large MP3s into the binary.
/// Priority: `$SAMT_ASSETS_DIR/audio` -> `/usr/share/samt/audio` -> `<exe_dir>/assets/audio` -> repo dev fallback.
pub fn find_audio_file(relative_name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(env_dir) = std::env::var("SAMT_ASSETS_DIR")
        && !env_dir.trim().is_empty()
    {
        dirs.push(PathBuf::from(&env_dir).join("audio"));
        dirs.push(PathBuf::from(&env_dir));
    }
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.trim().is_empty()
    {
        dirs.push(PathBuf::from(xdg_data).join("samt").join("audio"));
    } else if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        dirs.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("samt")
                .join("audio"),
        );
    }
    dirs.push(PathBuf::from("/usr/share/samt/audio"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.join("assets").join("audio"));
        dirs.push(parent.join("Assets").join("Audio"));
    }
    dirs.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../src/Samt.App/Assets/Audio"
    )));

    for dir in dirs {
        for candidate in [
            dir.join("library").join(relative_name),
            dir.join(relative_name),
        ] {
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

pub enum ResolvedAudio {
    Silent,
    File(PathBuf),
    Tone(ToneKind),
}

pub fn resolve_sound_id(sound_id: &str, settings: &AppSettings) -> ResolvedAudio {
    let id = sound_id.trim();
    if id.is_empty() || id == BuiltInSoundIds::SILENT {
        return ResolvedAudio::Silent;
    }
    if id == BuiltInSoundIds::SOFT_TONE {
        return ResolvedAudio::Tone(ToneKind::Soft);
    }

    if let Some(item) = SoundCatalogItem::built_in_catalog()
        .iter()
        .find(|i| i.id == id)
    {
        if let Some(rel) = item.relative_file_name {
            if let Some(path) = find_audio_file(rel) {
                return ResolvedAudio::File(path);
            }
            if id == BuiltInSoundIds::HAYYA_ALA_SALAH {
                if let Some(path) = find_audio_file("phrase-hayya-alas-salah.wav") {
                    return ResolvedAudio::File(path);
                }
                return ResolvedAudio::Tone(ToneKind::Hayya);
            }
            if id == BuiltInSoundIds::TAKBIR {
                return ResolvedAudio::Tone(ToneKind::Takbir);
            }
        }
        return ResolvedAudio::Tone(ToneKind::Soft);
    }

    if let Some(user) = settings.user_sounds.iter().find(|u| u.id == id) {
        let p = PathBuf::from(&user.file_path);
        if p.exists() {
            return ResolvedAudio::File(p);
        }
    }

    ResolvedAudio::Tone(ToneKind::Soft)
}

/// Dedicated audio thread owning `rodio::OutputStream` so playback can be stopped instantly.
#[derive(Clone)]
pub struct AudioController {
    tx: Option<Sender<AudioCmd>>,
}

impl AudioController {
    pub fn disabled() -> Self {
        Self { tx: None }
    }

    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();

        let spawned = thread::Builder::new()
            .name("samt-audio".into())
            .spawn(move || {
                // Lazily open OutputStream so startup stays instant and headless hosts don't fail.
                let mut stream_opt: Option<(OutputStream, rodio::OutputStreamHandle)> = None;
                let mut current_sink: Option<Sink> = None;

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        AudioCmd::Stop => {
                            if let Some(sink) = current_sink.take() {
                                sink.stop();
                            }
                        }
                        AudioCmd::PlayFile { path, done } => {
                            if let Some(sink) = current_sink.take() {
                                sink.stop();
                            }
                            if stream_opt.is_none() {
                                match OutputStream::try_default() {
                                    Ok(pair) => stream_opt = Some(pair),
                                    Err(err) => {
                                        eprintln!("samt-linux: audio output unavailable ({err})");
                                        if let Some(cb) = done {
                                            cb();
                                        }
                                        continue;
                                    }
                                }
                            }
                            let Some((_, handle)) = stream_opt.as_ref() else {
                                continue;
                            };
                            let file = match File::open(&path) {
                                Ok(f) => f,
                                Err(err) => {
                                    eprintln!("samt-linux: failed to open audio {} ({err})", path.display());
                                    if let Some(cb) = done {
                                        cb();
                                    }
                                    continue;
                                }
                            };
                            let source = match Decoder::new(BufReader::new(file)) {
                                Ok(s) => s,
                                Err(err) => {
                                    eprintln!("samt-linux: failed to decode audio {} ({err})", path.display());
                                    if let Some(cb) = done {
                                        cb();
                                    }
                                    continue;
                                }
                            };
                            match Sink::try_new(handle) {
                                Ok(sink) => {
                                    eprintln!("samt-linux: playing audio {}", path.display());
                                    sink.append(source);
                                    current_sink = Some(sink);
                                }
                                Err(err) => {
                                    eprintln!("samt-linux: sink error ({err})");
                                }
                            }
                            if let Some(cb) = done {
                                cb();
                            }
                        }
                        AudioCmd::PlayTone { kind, done } => {
                            if let Some(sink) = current_sink.take() {
                                sink.stop();
                            }
                            if stream_opt.is_none() {
                                match OutputStream::try_default() {
                                    Ok(pair) => stream_opt = Some(pair),
                                    Err(err) => {
                                        eprintln!("samt-linux: audio output unavailable ({err})");
                                        if let Some(cb) = done {
                                            cb();
                                        }
                                        continue;
                                    }
                                }
                            }
                            let Some((_, handle)) = stream_opt.as_ref() else {
                                continue;
                            };
                            if let Ok(sink) = Sink::try_new(handle) {
                                append_tone(&sink, kind);
                                current_sink = Some(sink);
                            }
                            if let Some(cb) = done {
                                cb();
                            }
                        }
                    }
                }
            });

        if spawned.is_err() {
            return Self::disabled();
        }
        Self { tx: Some(tx) }
    }

    pub fn play_sound_id(&self, sound_id: &str, settings: &AppSettings) {
        let Some(tx) = &self.tx else { return };
        match resolve_sound_id(sound_id, settings) {
            ResolvedAudio::Silent => {
                let _ = tx.send(AudioCmd::Stop);
            }
            ResolvedAudio::File(path) => {
                let _ = tx.send(AudioCmd::PlayFile { path, done: None });
            }
            ResolvedAudio::Tone(kind) => {
                let _ = tx.send(AudioCmd::PlayTone { kind, done: None });
            }
        }
    }

    pub fn stop(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::Stop);
        }
    }
}

fn append_tone(sink: &Sink, kind: ToneKind) {
    match kind {
        ToneKind::Soft => {
            sink.append(
                SineWave::new(523.25)
                    .take_duration(Duration::from_millis(450))
                    .amplify(0.18),
            );
        }
        ToneKind::Takbir => {
            sink.append(
                SineWave::new(523.25)
                    .take_duration(Duration::from_millis(550))
                    .amplify(0.20),
            );
            sink.append(
                SineWave::new(659.25)
                    .take_duration(Duration::from_millis(650))
                    .amplify(0.20),
            );
        }
        ToneKind::Hayya => {
            sink.append(
                SineWave::new(440.0)
                    .take_duration(Duration::from_millis(750))
                    .amplify(0.20),
            );
            sink.append(
                SineWave::new(587.33)
                    .take_duration(Duration::from_millis(900))
                    .amplify(0.20),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_all_builtin_mp3_files() {
        let files = [
            "adhan-alaqsa.mp3",
            "adhan-egypt.mp3",
            "adhan-abdul-basit.mp3",
            "adhan-abdul-ghaffar.mp3",
            "adhan-abdul-hakam.mp3",
            "Haya-ALA-SALAT.mp3",
        ];
        for name in files {
            let path = find_audio_file(name)
                .unwrap_or_else(|| panic!("missing built-in audio file: {name}"));
            let file = File::open(&path)
                .unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
            let decoder = Decoder::new(BufReader::new(file))
                .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
            let count = decoder.take(1000).count();
            assert_eq!(count, 1000, "{name} yielded only {count} samples");
        }
    }
}
