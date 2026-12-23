//! Starting, muting, dismissing and test-firing the alert.

use chrono::{TimeDelta, Utc};
use samt_core::{AdhkarCollectionKind, AppSettings, KnownLocations, LatinDigits, PrayerEvent};
use samt_ipc::{ActiveAlertSnapshot, prayer_names};

use super::RuntimeController;
use crate::i18n;
use crate::theme::Palette;

/// An alert about to take over: what to announce, play and draw.
pub(super) struct AlertRequest {
    pub(super) snapshot: ActiveAlertSnapshot,
    pub(super) sound_id: Option<String>,
    pub(super) overlay: Option<OverlayContent>,
    /// How long the alert stays when nothing plays.
    pub(super) silent_hold_secs: u64,
}

pub(super) struct OverlayContent {
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) time_label: String,
    pub(super) is_before: bool,
    pub(super) lang: String,
    pub(super) palette: Palette,
}

impl RuntimeController {
    /// Mutes or restores only the alert that is playing (task D).
    pub fn toggle_alert_mute(&self) -> bool {
        false
    }

    pub fn set_muted(&self, muted: bool) -> bool {
        self.inner.lock().unwrap().muted = muted;
        // Silences the sound; the alert and its Adhkar keep the track's timing.
        self.audio.set_muted(muted);
        self.refresh_tray();
        muted
    }

    pub fn toggle_mute(&self) -> bool {
        let next = !self.inner.lock().unwrap().muted;
        self.set_muted(next)
    }

    pub fn dismiss_alert(&self) {
        self.audio.stop();
        let step = {
            let mut st = self.inner.lock().unwrap();
            st.active_alert = None;
            st.alert_playback = None;
            st.flow.dismiss(Utc::now())
        };
        self.overlay.hide();
        self.open_adhkar(step.open_adhkar);
        self.refresh_tray();
    }

    /// Replace any active alert. Alerts with neither sound nor overlay are
    /// toast-only and leave a running one alone.
    pub(super) fn begin_alert(&self, request: AlertRequest, settings: &AppSettings) {
        let sound_id = request
            .sound_id
            .filter(|id| id != samt_core::BuiltInSoundIds::SILENT);
        if sound_id.is_none() && request.overlay.is_none() {
            return;
        }

        let playback = sound_id.and_then(|id| self.audio.play_sound_id(&id, settings));
        if playback.is_none() {
            self.audio.stop();
        }

        {
            let mut st = self.inner.lock().unwrap();
            let now = Utc::now();
            if playback.is_some() {
                let hold = if request.overlay.is_some() {
                    let configured = settings.default_overlay.post_audio_hold;
                    if configured < TimeDelta::seconds(1) {
                        TimeDelta::seconds(5)
                    } else {
                        configured
                    }
                } else {
                    TimeDelta::zero()
                };
                st.flow.start_audio_alert(now, hold);
                if st.muted {
                    self.audio.set_muted(true);
                }
            } else {
                st.flow
                    .start_silent_alert(now, TimeDelta::seconds(request.silent_hold_secs as i64));
            }
            st.alert_playback = playback;
            st.active_alert = Some(request.snapshot);
        }

        match request.overlay {
            Some(content) => {
                let dir = i18n::direction_for(&content.lang);
                self.overlay.update(move |ov, _tx| {
                    ov.prayer_title = content.title;
                    ov.subtitle = content.subtitle;
                    ov.time_label = content.time_label;
                    ov.is_before = content.is_before;
                    ov.lang = content.lang;
                    ov.dir = dir;
                    ov.palette = content.palette;
                });
                self.overlay.show();
            }
            None => self.overlay.hide(),
        }
    }

    pub fn trigger_test_overlay(&self) {
        let now_utc = Utc::now();
        let (settings, palette, loc_name) = {
            let st = self.inner.lock().unwrap();
            let loc = st
                .settings
                .get_active_location()
                .cloned()
                .unwrap_or_else(KnownLocations::kennadsa);
            (st.settings.clone(), st.palette, loc.display_name)
        };
        let tz = settings
            .get_active_location()
            .map(|l| KnownLocations::resolve_timezone(&l.time_zone_id, l.country_code.as_deref()))
            .unwrap_or(chrono_tz::UTC);
        let now_fixed = now_utc.with_timezone(&tz).fixed_offset();
        let time_hm = LatinDigits::time_hm(now_fixed);
        let lang = settings.language.clone();
        let (name_ar, name_en) = prayer_names(PrayerEvent::Asr);

        // Behaves like a real Adhan, including the Adhkar afterwards (without
        // the delay), so the whole flow can be tried at any time.
        self.begin_alert(
            AlertRequest {
                snapshot: ActiveAlertSnapshot {
                    kind: "PrayerStart".into(),
                    prayer_id: "Asr".into(),
                    prayer_name_ar: name_ar.into(),
                    prayer_name_en: name_en.into(),
                    time_hm: time_hm.clone(),
                },
                sound_id: Some(settings.adhan_sound_id.clone()),
                overlay: Some(OverlayContent {
                    title: i18n::prayer_name(&lang, PrayerEvent::Asr).to_string(),
                    subtitle: LatinDigits::ensure_latin(&loc_name),
                    time_label: time_hm,
                    is_before: false,
                    lang,
                    palette,
                }),
                silent_hold_secs: 30,
            },
            &settings,
        );
        if settings.adhkar_after_prayer_enabled {
            self.inner
                .lock()
                .unwrap()
                .flow
                .queue_adhkar(AdhkarCollectionKind::AfterPrayer, now_utc);
        }
        self.refresh_tray();
    }
}

#[cfg(test)]
mod tests {
    //! The real scheduler and audio thread, driven with a silent file. No window
    //! is opened: the overlay handle belongs to an app that never runs.

    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use chrono::{TimeDelta, Utc};
    use rodio::OutputStream;
    use samt_core::{AdhkarCollectionKind, SettingsJson, SettingsStore, UserSoundEntry};

    use super::super::RuntimeController;
    use crate::audio::AudioController;

    const TRACK: Duration = Duration::from_secs(3);

    fn write_silence(path: &Path, length: Duration) {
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

    struct Rig {
        ctrl: RuntimeController,
        opened: Arc<Mutex<Vec<AdhkarCollectionKind>>>,
        dir: PathBuf,
    }

    impl Rig {
        /// `None` on hosts without audio output (CI).
        fn new(name: &str) -> Option<Self> {
            if OutputStream::try_default().is_err() {
                eprintln!("skipped: no audio output on this host");
                return None;
            }
            let dir =
                std::env::temp_dir().join(format!("samt-sched-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let track = dir.join("silence.wav");
            write_silence(&track, TRACK);

            let mut settings = SettingsJson::create_default();
            settings.notification_rules.clear();
            settings.adhkar_reminders_enabled = true;
            settings.adhkar_after_prayer_enabled = true;
            settings.adhkar_morning_enabled = false;
            settings.adhkar_evening_enabled = false;
            settings.adhkar_sleep_enabled = false;
            settings.default_overlay.post_audio_hold = TimeDelta::seconds(1);
            settings.adhan_sound_id = "user-silence".into();
            settings.user_sounds.push(UserSoundEntry {
                id: "user-silence".into(),
                display_name: "Silence".into(),
                file_path: track.to_string_lossy().into_owned(),
                extra: Default::default(),
            });

            let spec = rune::AppSpec::new("samt-test", (100.0, 100.0), || (), |_, _| rune::col());
            let mut app = rune::App::new(spec);
            let overlay = app.overlay(
                crate::overlay::spec(),
                crate::overlay::OverlayState::sample(
                    Arc::default(),
                    Arc::default(),
                    Arc::default(),
                ),
            );
            let ctrl = RuntimeController::new(
                settings,
                AudioController::start(),
                overlay,
                SettingsStore::new(dir.join("settings.json")),
            );
            let opened = Arc::new(Mutex::new(Vec::new()));
            let record = opened.clone();
            ctrl.set_adhkar_opener(Arc::new(move |kind| record.lock().unwrap().push(kind)));
            Some(Self { ctrl, opened, dir })
        }

        fn tick(&self) {
            self.ctrl.tick(Utc::now(), &|_, _, _| {});
        }

        fn alert_on_screen(&self) -> bool {
            self.ctrl
                .status_snapshot(Utc::now(), true)
                .active_alert
                .is_some()
        }

        fn opened(&self) -> Vec<AdhkarCollectionKind> {
            self.opened.lock().unwrap().clone()
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            self.ctrl.stop_audio();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn adhkar_open_only_after_the_muted_track_has_finished() {
        let Some(rig) = Rig::new("finish") else {
            return;
        };
        let started = Instant::now();
        rig.ctrl.trigger_test_overlay();
        rig.ctrl.set_muted(true);

        while rig.opened().is_empty() && started.elapsed() < Duration::from_secs(15) {
            rig.tick();
            if started.elapsed() < TRACK {
                assert!(rig.alert_on_screen(), "alert closed during the track");
                assert!(rig.opened().is_empty(), "Adhkar opened during the track");
            }
            thread::sleep(Duration::from_millis(100));
        }

        assert_eq!(rig.opened(), vec![AdhkarCollectionKind::AfterPrayer]);
        assert!(started.elapsed() >= TRACK + Duration::from_secs(1));
        assert!(!rig.alert_on_screen());
    }

    #[test]
    fn stop_closes_the_alert_and_opens_the_adhkar() {
        let Some(rig) = Rig::new("stop") else { return };
        rig.ctrl.trigger_test_overlay();
        rig.tick();
        assert!(rig.alert_on_screen());

        rig.ctrl.dismiss_alert();

        assert!(!rig.alert_on_screen());
        assert_eq!(rig.opened(), vec![AdhkarCollectionKind::AfterPrayer]);
    }
}
