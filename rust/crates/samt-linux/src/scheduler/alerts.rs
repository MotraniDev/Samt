//! Starting, muting, dismissing and test-firing the alert.

use chrono::{TimeDelta, Utc};
use samt_core::{AdhkarCollectionKind, AppSettings, KnownLocations, LatinDigits, PrayerEvent};
use samt_ipc::{ActiveAlertSnapshot, prayer_names};

use super::{RuntimeController, SharedRuntime};
use crate::i18n;
use crate::overlay::AlertSound;
use crate::theme::{Palette, palette_for_setting};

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

impl OverlayContent {
    /// The card in the language and theme the settings hold now.
    pub(super) fn new(
        settings: &AppSettings,
        title: String,
        subtitle: String,
        time_label: String,
        is_before: bool,
    ) -> Self {
        Self {
            title,
            subtitle,
            time_label,
            is_before,
            lang: settings.language.clone(),
            palette: palette_for_setting(&settings.theme),
        }
    }
}

impl RuntimeController {
    /// Mutes or restores only the alert that is playing and returns whether it
    /// is now silent. Does nothing while the global Mute is on.
    pub fn toggle_alert_mute(&self) -> bool {
        let mut st = self.inner.lock().unwrap();
        if !st.muted
            && let Some(id) = st.alert_playback.filter(|id| self.audio.is_playing(*id))
        {
            st.alert_muted = !st.alert_muted;
            self.audio.set_playback_muted(id, st.alert_muted);
        }
        self.sync_overlay_sound(&st).muted
    }

    fn alert_sound(&self, st: &SharedRuntime) -> AlertSound {
        AlertSound {
            playing: st
                .alert_playback
                .is_some_and(|id| self.audio.is_playing(id)),
            muted: st.muted || st.alert_muted,
            locked: st.muted,
        }
    }

    /// Bring the overlay's sound button up to date. Called with the lock held so
    /// updates queue in the order the state changed; `update_if` only queues.
    pub(super) fn sync_overlay_sound(&self, st: &SharedRuntime) -> AlertSound {
        let sound = self.alert_sound(st);
        self.overlay.update_if(move |ov, _tx| ov.set_sound(sound));
        sound
    }

    pub fn set_muted(&self, muted: bool) -> bool {
        {
            let mut st = self.inner.lock().unwrap();
            st.muted = muted;
            // Silences the sound; the alert and its Adhkar keep the track's
            // timing. A mute made on the overlay outlives the global one.
            match st.alert_playback.filter(|id| self.audio.is_playing(*id)) {
                Some(id) => self.audio.set_playback_muted(id, muted || st.alert_muted),
                None => self.audio.set_muted(muted),
            }
            self.sync_overlay_sound(&st);
        }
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
            st.clear_alert();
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
            // Every alert starts with its sound on.
            st.alert_muted = false;
            st.alert_playback = playback;
            st.active_alert = Some(request.snapshot);
            self.sync_overlay_sound(&st);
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
        let (settings, loc_name) = {
            let st = self.inner.lock().unwrap();
            let loc = st
                .settings
                .get_active_location()
                .cloned()
                .unwrap_or_else(KnownLocations::kennadsa);
            (st.settings.clone(), loc.display_name)
        };
        let tz = settings
            .get_active_location()
            .map(|l| KnownLocations::resolve_timezone(&l.time_zone_id, l.country_code.as_deref()))
            .unwrap_or(chrono_tz::UTC);
        let now_fixed = now_utc.with_timezone(&tz).fixed_offset();
        let time_hm = LatinDigits::time_hm(now_fixed);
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
                overlay: Some(OverlayContent::new(
                    &settings,
                    i18n::prayer_name(&settings.language, PrayerEvent::Asr).to_string(),
                    LatinDigits::ensure_latin(&loc_name),
                    time_hm,
                    false,
                )),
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

    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use chrono::{NaiveTime, TimeDelta, TimeZone, Utc};
    use rodio::OutputStream;
    use samt_core::{
        AdhkarCollectionKind, FridayTimeMode, NotificationChannel, NotificationEventKind,
        NotificationRule, NotificationRulesComposer, PrayerEvent, SettingsJson, SettingsStore,
        UserSoundEntry,
    };

    use super::super::RuntimeController;
    use super::OverlayContent;
    use crate::audio::{AudioController, write_silence};
    use crate::overlay::AlertSound;
    use crate::theme::{light_palette, ramadan_palette};

    const TRACK: Duration = Duration::from_secs(3);

    #[test]
    fn the_overlay_wears_the_saved_theme_without_a_settings_change() {
        let mut settings = SettingsJson::create_default();
        for (theme, palette) in [("light", light_palette()), ("ramadan", ramadan_palette())] {
            settings.theme = theme.into();
            let card = OverlayContent::new(&settings, "".into(), "".into(), "".into(), false);
            assert_eq!(card.palette.bg_top, palette.bg_top, "{theme}");
            assert_eq!(card.palette.ivory, palette.ivory, "{theme}");
        }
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
            let popup = app.overlay(crate::popup::spec(), Default::default());
            let ctrl = RuntimeController::new(
                settings,
                AudioController::start(),
                overlay,
                popup,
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

        /// What the overlay's sound button is told.
        fn sound(&self) -> AlertSound {
            let st = self.ctrl.inner.lock().unwrap();
            self.ctrl.alert_sound(&st)
        }

        /// Volume of whatever the audio thread is playing.
        fn volume(&self) -> Option<f32> {
            self.ctrl.audio.sink_volume().map(|(_, volume)| volume)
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

    const AUDIBLE: AlertSound = AlertSound {
        playing: true,
        muted: false,
        locked: false,
    };
    const MUTED_HERE: AlertSound = AlertSound {
        playing: true,
        muted: true,
        locked: false,
    };
    const MUTED_GLOBALLY: AlertSound = AlertSound {
        playing: true,
        muted: true,
        locked: true,
    };

    #[test]
    fn overlay_mute_silences_this_alert_only_and_keeps_its_timing() {
        let Some(rig) = Rig::new("overlay-mute") else {
            return;
        };
        let started = Instant::now();
        rig.ctrl.trigger_test_overlay();
        assert_eq!(rig.sound(), AUDIBLE);

        assert!(rig.ctrl.toggle_alert_mute());
        assert_eq!(rig.sound(), MUTED_HERE);
        assert_eq!(rig.volume(), Some(0.0));
        let status = rig.ctrl.status_snapshot(Utc::now(), true);
        assert!(!status.muted, "the global Mute is unchanged");

        assert!(!rig.ctrl.toggle_alert_mute());
        assert_eq!(rig.volume(), Some(1.0));
        assert!(rig.ctrl.toggle_alert_mute());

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

        rig.ctrl.trigger_test_overlay();
        assert_eq!(rig.sound(), AUDIBLE, "the next alert has its sound");
        assert_eq!(rig.volume(), Some(1.0));
    }

    #[test]
    fn a_new_alert_is_audible_after_a_muted_one_was_replaced_or_dismissed() {
        let Some(rig) = Rig::new("reset") else {
            return;
        };
        rig.ctrl.trigger_test_overlay();
        rig.ctrl.toggle_alert_mute();
        rig.ctrl.trigger_test_overlay();
        assert_eq!(rig.sound(), AUDIBLE);
        assert_eq!(rig.volume(), Some(1.0));

        rig.ctrl.toggle_alert_mute();
        rig.ctrl.dismiss_alert();
        assert!(!rig.alert_on_screen());
        assert_eq!(rig.volume(), None, "Dismiss stops a muted track");
        assert!(!rig.ctrl.toggle_alert_mute(), "nothing left to mute");

        rig.ctrl.trigger_test_overlay();
        assert_eq!(rig.sound(), AUDIBLE);
        assert_eq!(rig.volume(), Some(1.0));
    }

    #[test]
    fn the_overlay_cannot_undo_the_global_mute() {
        let Some(rig) = Rig::new("global") else {
            return;
        };
        rig.ctrl.set_muted(true);
        rig.ctrl.trigger_test_overlay();
        assert_eq!(rig.sound(), MUTED_GLOBALLY);

        assert!(rig.ctrl.toggle_alert_mute(), "still muted");
        assert_eq!(rig.sound(), MUTED_GLOBALLY);
        assert_eq!(rig.volume(), Some(0.0));

        rig.ctrl.set_muted(false);
        assert_eq!(rig.sound(), AUDIBLE, "the press left no mute behind");
        assert_eq!(rig.volume(), Some(1.0));
    }

    #[test]
    fn an_overlay_mute_outlives_the_global_mute_turning_on_and_off() {
        let Some(rig) = Rig::new("both") else { return };
        rig.ctrl.trigger_test_overlay();
        rig.ctrl.toggle_alert_mute();

        rig.ctrl.set_muted(true);
        assert_eq!(rig.sound(), MUTED_GLOBALLY);
        rig.ctrl.set_muted(false);
        assert_eq!(rig.sound(), MUTED_HERE);
        assert_eq!(rig.volume(), Some(0.0));

        assert!(!rig.ctrl.toggle_alert_mute());
        assert_eq!(rig.volume(), Some(1.0));
    }

    #[test]
    fn a_preview_replacing_a_muted_alert_is_not_touched() {
        let Some(rig) = Rig::new("preview") else {
            return;
        };
        rig.ctrl.trigger_test_overlay();
        rig.ctrl.toggle_alert_mute();

        rig.ctrl.preview_sound("user-silence");
        assert_eq!(rig.volume(), Some(1.0), "a preview starts audible");
        assert!(!rig.sound().playing, "no button for a replaced Adhan");
        rig.ctrl.toggle_alert_mute();
        assert_eq!(rig.volume(), Some(1.0));
    }

    #[test]
    fn there_is_nothing_to_mute_once_the_track_has_ended() {
        let Some(rig) = Rig::new("ended") else { return };
        let started = Instant::now();
        rig.ctrl.trigger_test_overlay();
        while rig.sound().playing && started.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(50));
        }
        rig.tick();

        assert!(rig.alert_on_screen(), "still in the hold after the track");
        assert!(!rig.sound().playing);
        assert!(!rig.ctrl.toggle_alert_mute());
    }

    #[test]
    fn an_alert_without_sound_has_nothing_to_mute() {
        let Some(rig) = Rig::new("silent") else {
            return;
        };
        rig.ctrl
            .update_settings(|s| s.adhan_sound_id = samt_core::BuiltInSoundIds::SILENT.into());
        rig.ctrl.trigger_test_overlay();

        assert!(rig.alert_on_screen());
        assert!(!rig.sound().playing);
        assert!(!rig.ctrl.toggle_alert_mute());
    }

    #[test]
    fn a_jumuah_moved_later_the_same_day_is_announced_again() {
        let Some(rig) = Rig::new("jumuah") else {
            return;
        };
        let set_jumuah = |hour, minute| {
            rig.ctrl.update_settings(|s| {
                for location in &mut s.locations {
                    location.friday_time_mode = FridayTimeMode::FixedTime;
                    location.fixed_friday_local_time = NaiveTime::from_hms_opt(hour, minute, 0);
                }
            });
        };
        rig.ctrl.update_settings(|s| {
            s.notification_rules = vec![NotificationRule {
                id: NotificationRulesComposer::prayer_start_rule_id(),
                kind: NotificationEventKind::PrayerStart,
                target_prayers: vec![PrayerEvent::Dhuhr],
                offset_minutes: None,
                channels: NotificationChannel::AUDIO,
                enabled: true,
                audio: None,
                overlay: None,
                extra: Default::default(),
            }];
        });
        // A local time on Friday 25 December 2026 (UTC+1), 10 s after the last
        // tick: the alert is due, and the gap is too short to be a resume.
        let tick_at = |hour: u32, minute, second| {
            let now = Utc
                .with_ymd_and_hms(2026, 12, 25, hour - 1, minute, second)
                .unwrap();
            rig.ctrl.inner.lock().unwrap().last_wall_utc = now - TimeDelta::seconds(10);
            rig.ctrl.tick(now, &|_, _, _| {});
        };

        set_jumuah(13, 30);
        tick_at(13, 30, 5);
        assert!(rig.alert_on_screen(), "the Friday Adhan fires");
        rig.ctrl.dismiss_alert();
        tick_at(13, 30, 6);
        assert!(!rig.alert_on_screen(), "once per time");

        set_jumuah(13, 45);
        tick_at(13, 45, 5);
        assert!(rig.alert_on_screen(), "the moved time fires too");
    }
}
