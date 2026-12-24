use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use rodio::cpal::traits::{HostTrait, StreamTrait};
use rodio::cpal::{self, Sample as CpalSample, SampleFormat};
use rodio::source::{SineWave, Source};
use rodio::{Decoder, Device, DeviceTrait, Sink, SupportedStreamConfig, dynamic_mixer};
use samt_core::{AppSettings, BuiltInSoundIds, SoundCatalogItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneKind {
    Soft,
    Takbir,
    Hayya,
}

enum AudioCmd {
    Play {
        playback: u64,
        source: ResolvedAudio,
    },
    /// `playback: None` means whatever is playing.
    SetMuted {
        playback: Option<PlaybackId>,
        muted: bool,
    },
    Stop,
    /// The current sink's playback and volume.
    #[cfg(test)]
    Volume(Sender<Option<(PlaybackId, f32)>>),
    /// Simulate a backend stream error on the active playback.
    #[cfg(test)]
    SimulateStreamError,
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

/// Identifies one playback, so callers can ask whether *their* sound is still on.
pub type PlaybackId = u64;

/// How often the audio thread checks whether the current track has finished.
const END_POLL: Duration = Duration::from_millis(200);

/// Dedicated audio thread that opens an output stream per playback and tears it
/// down immediately when stopped, finished, or errored so stale ALSA/PipeWire
/// handles can never spin in the background or leak file descriptors.
#[derive(Clone)]
pub struct AudioController {
    tx: Option<Sender<AudioCmd>>,
    /// Id of the playback in progress, 0 when silent.
    current: Arc<AtomicU64>,
    last_id: Arc<AtomicU64>,
}

struct ActivePlayback {
    id: PlaybackId,
    sink: Sink,
    stream: Option<cpal::Stream>,
    error_flag: Arc<AtomicBool>,
}

impl ActivePlayback {
    fn should_finish(&self) -> bool {
        should_finish_playback(self.error_flag.load(Ordering::SeqCst), self.sink.empty())
    }
}

impl Drop for ActivePlayback {
    fn drop(&mut self) {
        // Stop first, then drop the stream so cpal's worker thread wakes via
        // its self-pipe, joins, and releases any queued Decoder file handles.
        self.sink.stop();
        drop(self.stream.take());
    }
}

fn should_finish_playback(stream_errored: bool, sink_empty: bool) -> bool {
    stream_errored || sink_empty
}

impl AudioController {
    pub fn disabled() -> Self {
        Self {
            tx: None,
            current: Arc::default(),
            last_id: Arc::default(),
        }
    }

    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let current = Arc::new(AtomicU64::new(0));
        let current_thread = current.clone();

        let spawned = thread::Builder::new()
            .name("samt-audio".into())
            .spawn(move || {
                let mut playing: Option<ActivePlayback> = None;
                let finished = |playback: PlaybackId| {
                    let _ = current_thread.compare_exchange(
                        playback,
                        0,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                };

                loop {
                    let cmd = if playing.is_some() {
                        match rx.recv_timeout(END_POLL) {
                            Ok(cmd) => cmd,
                            Err(RecvTimeoutError::Timeout) => {
                                if playing.as_ref().is_some_and(ActivePlayback::should_finish)
                                    && let Some(active) = playing.take()
                                {
                                    let playback = active.id;
                                    drop(active);
                                    finished(playback);
                                }
                                continue;
                            }
                            Err(RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match rx.recv() {
                            Ok(cmd) => cmd,
                            Err(_) => break,
                        }
                    };

                    match cmd {
                        AudioCmd::Stop => {
                            drop(playing.take());
                        }
                        AudioCmd::SetMuted { playback, muted } => {
                            if let Some(active) = &playing
                                && playback.is_none_or(|wanted| wanted == active.id)
                            {
                                active.sink.set_volume(if muted { 0.0 } else { 1.0 });
                            }
                        }
                        #[cfg(test)]
                        AudioCmd::Volume(reply) => {
                            let _ = reply.send(
                                playing
                                    .as_ref()
                                    .map(|active| (active.id, active.sink.volume())),
                            );
                        }
                        #[cfg(test)]
                        AudioCmd::SimulateStreamError => {
                            if let Some(active) = &playing {
                                active.error_flag.store(true, Ordering::SeqCst);
                            }
                        }
                        AudioCmd::Play { playback, source } => {
                            // Always tear down the previous stream before opening a new one.
                            drop(playing.take());
                            match open_playback(playback, source) {
                                Some(active) => playing = Some(active),
                                None => finished(playback),
                            }
                        }
                    }
                }
            });

        if spawned.is_err() {
            return Self::disabled();
        }
        Self {
            tx: Some(tx),
            current,
            last_id: Arc::default(),
        }
    }

    /// Start a sound, replacing any other. `None` when nothing will play.
    pub fn play_sound_id(&self, sound_id: &str, settings: &AppSettings) -> Option<PlaybackId> {
        let tx = self.tx.as_ref()?;
        match resolve_sound_id(sound_id, settings) {
            ResolvedAudio::Silent => {
                self.stop();
                None
            }
            source => {
                let playback = self.last_id.fetch_add(1, Ordering::SeqCst) + 1;
                self.current.store(playback, Ordering::SeqCst);
                tx.send(AudioCmd::Play { playback, source }).ok()?;
                Some(playback)
            }
        }
    }

    pub fn is_playing(&self, playback: PlaybackId) -> bool {
        self.current.load(Ordering::SeqCst) == playback
    }

    /// Silence or restore the current sound without changing how long it lasts.
    pub fn set_muted(&self, muted: bool) {
        self.send_muted(None, muted);
    }

    /// `set_muted` for `playback` only; a sound that has replaced it is untouched.
    pub fn set_playback_muted(&self, playback: PlaybackId, muted: bool) {
        self.send_muted(Some(playback), muted);
    }

    fn send_muted(&self, playback: Option<PlaybackId>, muted: bool) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::SetMuted { playback, muted });
        }
    }

    /// Playback and volume of the current sink, once earlier commands are done.
    #[cfg(test)]
    pub(crate) fn sink_volume(&self) -> Option<(PlaybackId, f32)> {
        let (reply, answer) = mpsc::channel();
        self.tx.as_ref()?.send(AudioCmd::Volume(reply)).ok()?;
        answer.recv().ok()?
    }

    #[cfg(test)]
    pub(crate) fn simulate_stream_error(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::SimulateStreamError);
        }
    }

    /// Stop `playback` only; a sound that has since replaced it keeps going.
    pub fn stop_playback(&self, playback: PlaybackId) {
        if self.is_playing(playback) {
            self.stop();
        }
    }

    pub fn stop(&self) {
        self.current.store(0, Ordering::SeqCst);
        if let Some(tx) = &self.tx {
            let _ = tx.send(AudioCmd::Stop);
        }
    }
}

enum PreparedSource {
    Tone(ToneKind),
    File {
        path: PathBuf,
        decoder: Decoder<BufReader<File>>,
    },
}

fn prepare_source(source: ResolvedAudio) -> Option<PreparedSource> {
    match source {
        ResolvedAudio::Silent => None,
        ResolvedAudio::Tone(kind) => Some(PreparedSource::Tone(kind)),
        ResolvedAudio::File(path) => {
            let file = File::open(&path)
                .inspect_err(|err| {
                    eprintln!(
                        "samt-linux: failed to open audio {} ({err})",
                        path.display()
                    );
                })
                .ok()?;
            let decoder = Decoder::new(BufReader::new(file))
                .inspect_err(|err| {
                    eprintln!(
                        "samt-linux: failed to decode audio {} ({err})",
                        path.display()
                    );
                })
                .ok()?;
            Some(PreparedSource::File { path, decoder })
        }
    }
}

fn build_typed_stream(
    device: &Device,
    format: SupportedStreamConfig,
    error_flag: Arc<AtomicBool>,
) -> Result<
    (
        Arc<dynamic_mixer::DynamicMixerController<f32>>,
        cpal::Stream,
    ),
    String,
> {
    let (mixer_tx, mut mixer_rx) =
        dynamic_mixer::mixer::<f32>(format.channels(), format.sample_rate().0);
    let error_callback = move |err: cpal::StreamError| {
        // Latch and log once per stream so a broken ALSA handle never floods journald.
        if !error_flag.swap(true, Ordering::SeqCst) {
            eprintln!("samt-linux: audio output stream error ({err})");
        }
    };
    let config = format.config();

    macro_rules! build {
        ($sample:ty, $conv:expr) => {
            device.build_output_stream::<$sample, _, _>(
                &config,
                move |data, _| {
                    for slot in data.iter_mut() {
                        *slot = $conv(mixer_rx.next().unwrap_or(0.0f32));
                    }
                },
                error_callback,
                None,
            )
        };
    }

    let stream = match format.sample_format() {
        SampleFormat::F32 => build!(f32, |s| s),
        SampleFormat::F64 => build!(f64, CpalSample::from_sample),
        SampleFormat::I8 => build!(i8, CpalSample::from_sample),
        SampleFormat::I16 => build!(i16, CpalSample::from_sample),
        SampleFormat::I32 => build!(i32, CpalSample::from_sample),
        SampleFormat::I64 => build!(i64, CpalSample::from_sample),
        SampleFormat::U8 => build!(u8, CpalSample::from_sample),
        SampleFormat::U16 => build!(u16, CpalSample::from_sample),
        SampleFormat::U32 => build!(u32, CpalSample::from_sample),
        SampleFormat::U64 => build!(u64, CpalSample::from_sample),
        other => return Err(format!("unsupported sample format: {other:?}")),
    }
    .map_err(|err| err.to_string())?;

    stream.play().map_err(|err| err.to_string())?;
    Ok((mixer_tx, stream))
}

fn open_device_stream(
    device: &Device,
    error_flag: Arc<AtomicBool>,
) -> Result<
    (
        Arc<dynamic_mixer::DynamicMixerController<f32>>,
        cpal::Stream,
    ),
    String,
> {
    let format = device
        .default_output_config()
        .map_err(|err| err.to_string())?;
    build_typed_stream(device, format, error_flag)
}

fn open_default_stream(
    error_flag: Arc<AtomicBool>,
) -> Result<
    (
        Arc<dynamic_mixer::DynamicMixerController<f32>>,
        cpal::Stream,
    ),
    String,
> {
    let host = cpal::default_host();
    let default_device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let default_err = match open_device_stream(&default_device, Arc::clone(&error_flag)) {
        Ok(pair) => return Ok(pair),
        Err(err) => err,
    };

    let Ok(devices) = host.output_devices() else {
        return Err(default_err);
    };
    for device in devices {
        if let Ok(pair) = open_device_stream(&device, Arc::clone(&error_flag)) {
            return Ok(pair);
        }
    }
    Err(default_err)
}

fn open_playback(id: PlaybackId, source: ResolvedAudio) -> Option<ActivePlayback> {
    // Decode before opening the audio device so bad/missing files never touch ALSA.
    let prepared = prepare_source(source)?;
    let error_flag = Arc::new(AtomicBool::new(false));
    let (mixer, stream) = match open_default_stream(Arc::clone(&error_flag)) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("samt-linux: audio output unavailable ({err})");
            return None;
        }
    };

    let (sink, queue_rx) = Sink::new_idle();
    mixer.add(queue_rx);

    match prepared {
        PreparedSource::Tone(kind) => append_tone(&sink, kind),
        PreparedSource::File { path, decoder } => {
            eprintln!("samt-linux: playing audio {}", path.display());
            sink.append(decoder);
        }
    }

    Some(ActivePlayback {
        id,
        sink,
        stream: Some(stream),
        error_flag,
    })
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

/// A silent mono WAV of whole seconds: tests must never be heard.
#[cfg(test)]
pub(crate) fn write_silence(path: &std::path::Path, length: Duration) {
    let data_len = (16_000 * length.as_secs()) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    for field in [16u32.to_le_bytes(), [1, 0, 1, 0], 8000u32.to_le_bytes()] {
        bytes.extend_from_slice(&field);
    }
    bytes.extend_from_slice(&16_000u32.to_le_bytes());
    bytes.extend_from_slice(&[2, 0, 16, 0]);
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(bytes.len() + data_len as usize, 0);
    std::fs::write(path, bytes).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use samt_core::UserSoundEntry;
    use std::time::Instant;

    #[test]
    fn should_finish_on_stream_error_even_when_sink_not_empty() {
        assert!(!should_finish_playback(false, false));
        assert!(should_finish_playback(false, true));
        assert!(should_finish_playback(true, false));
        assert!(should_finish_playback(true, true));
    }

    #[test]
    fn playback_reports_its_real_end() {
        if rodio::OutputStream::try_default().is_err() {
            eprintln!("skipped: no audio output on this host");
            return;
        }
        let track = std::env::temp_dir().join(format!("samt-audio-end-{}.wav", std::process::id()));
        write_silence(&track, Duration::from_secs(1));
        let audio = AudioController::start();
        let mut settings = samt_core::SettingsJson::create_default();
        settings.user_sounds.push(UserSoundEntry {
            id: "user-silence".into(),
            display_name: "Silence".into(),
            file_path: track.to_string_lossy().into_owned(),
            extra: Default::default(),
        });
        let started = Instant::now();
        let playback = audio
            .play_sound_id("user-silence", &settings)
            .expect("track plays");
        audio.set_muted(true);
        assert!(audio.is_playing(playback));

        while audio.is_playing(playback) && started.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
        }

        let _ = std::fs::remove_file(&track);
        assert!(!audio.is_playing(playback), "end was never reported");
        assert!(
            started.elapsed() >= Duration::from_millis(900),
            "muting must not cut the 1 s track short"
        );
    }

    #[test]
    fn stream_error_tears_down_playback_and_next_playback_recovers() {
        if rodio::OutputStream::try_default().is_err() {
            eprintln!("skipped: no audio output on this host");
            return;
        }
        let track =
            std::env::temp_dir().join(format!("samt-audio-recover-{}.wav", std::process::id()));
        write_silence(&track, Duration::from_secs(1));
        let audio = AudioController::start();
        let mut settings = samt_core::SettingsJson::create_default();
        settings.user_sounds.push(UserSoundEntry {
            id: "user-silence".into(),
            display_name: "Silence".into(),
            file_path: track.to_string_lossy().into_owned(),
            extra: Default::default(),
        });

        // First playback fails mid-stream and must clear promptly instead of hanging.
        let first = audio
            .play_sound_id("user-silence", &settings)
            .expect("first track plays");
        audio.set_muted(true);
        audio.simulate_stream_error();
        let failed_at = Instant::now();
        while audio.is_playing(first) && failed_at.elapsed() < Duration::from_secs(2) {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !audio.is_playing(first),
            "stream error must terminate the active playback"
        );

        // Next playback opens a fresh stream and plays to its real end.
        let started = Instant::now();
        let second = audio
            .play_sound_id("user-silence", &settings)
            .expect("second track plays");
        audio.set_muted(true);
        while audio.is_playing(second) && started.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
        }
        let _ = std::fs::remove_file(&track);
        assert!(
            !audio.is_playing(second),
            "recovered playback must finish cleanly"
        );
        assert!(
            started.elapsed() >= Duration::from_millis(900),
            "recovered playback must run the full 1 s track"
        );
    }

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
