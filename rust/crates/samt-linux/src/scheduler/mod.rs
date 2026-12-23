mod adhkar;
mod alerts;
mod reminders;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use rune::OverlayHandle;
use rune::tray::Tray;
use samt_core::{
    AlertFlow, AppSettings, KnownLocations, LatinDigits, NotificationChannel, NotificationPlanner,
    PlannedNotification, PlannedNotificationKind, PrayerEngine, PrayerEvent, PrayerSchedule,
    SettingsStore,
};
use samt_ipc::{ActiveAlertSnapshot, StatusSnapshot, build_status_snapshot, prayer_names};

use self::adhkar::AdhkarOpener;
use self::alerts::{AlertRequest, OverlayContent};
use self::reminders::DueReminders;
use crate::audio::{AudioController, PlaybackId};
use crate::i18n;
use crate::notify;
use crate::overlay::OverlayState;
use crate::popup::PopupState;
use crate::theme::{Palette, ThemePackage, night_mosque_palette};
use crate::tray;
use crate::updates::{self, UpdateCheckState};

/// What marks a planned alert as fired today. The Friday time can be moved later
/// the same day and must then sound again, so Jumu'ah includes the time.
fn fired_key(item: &PlannedNotification) -> String {
    if item.prayer == PrayerEvent::Jumuah {
        format!("{}-{}", item.id, item.fire_at.format("%H%M"))
    } else {
        item.id.clone()
    }
}

pub struct SharedRuntime {
    pub settings: AppSettings,
    pub settings_rev: u64,
    pub muted: bool,
    /// The active alert's sound was muted on the overlay (this playback only).
    pub alert_muted: bool,
    pub active_alert: Option<ActiveAlertSnapshot>,
    pub flow: AlertFlow,
    /// The sound belonging to the active alert.
    pub alert_playback: Option<PlaybackId>,
    pub fired_ids: HashSet<String>,
    pub fired_after_prayer: HashSet<String>,
    pub last_adhkar_morning: Option<NaiveDate>,
    pub last_adhkar_evening: Option<NaiveDate>,
    pub last_adhkar_sleep: Option<NaiveDate>,
    pub last_local_date: Option<NaiveDate>,
    pub last_wall_utc: DateTime<Utc>,
    pub last_mono: Instant,
    pub last_tooltip_key: String,
    pub cached_schedule: Option<(NaiveDate, uuid::Uuid, u64, PrayerSchedule, PrayerSchedule)>,
    pub palette: Palette,
    pub update_state: UpdateCheckState,
    pub update_check_in_flight: bool,
}

impl SharedRuntime {
    /// Forget the active alert, and the overlay mute that belonged to it.
    fn clear_alert(&mut self) {
        self.active_alert = None;
        self.alert_playback = None;
        self.alert_muted = false;
    }
}

#[derive(Clone)]
pub struct RuntimeController {
    inner: Arc<Mutex<SharedRuntime>>,
    audio: AudioController,
    overlay: OverlayHandle<OverlayState>,
    #[allow(dead_code)] // shown by task C
    popup: OverlayHandle<PopupState>,
    tray_slot: Arc<Mutex<Option<Arc<Tray>>>>,
    store: Arc<SettingsStore>,
    adhkar_opener: Arc<OnceLock<AdhkarOpener>>,
}

impl RuntimeController {
    pub fn new(
        settings: AppSettings,
        audio: AudioController,
        overlay: OverlayHandle<OverlayState>,
        popup: OverlayHandle<PopupState>,
        store: SettingsStore,
    ) -> Self {
        let now_utc = Utc::now();
        Self {
            inner: Arc::new(Mutex::new(SharedRuntime {
                settings,
                settings_rev: 0,
                muted: false,
                alert_muted: false,
                active_alert: None,
                flow: AlertFlow::default(),
                alert_playback: None,
                fired_ids: HashSet::new(),
                fired_after_prayer: HashSet::new(),
                last_adhkar_morning: None,
                last_adhkar_evening: None,
                last_adhkar_sleep: None,
                last_local_date: None,
                last_wall_utc: now_utc,
                last_mono: Instant::now(),
                last_tooltip_key: String::new(),
                cached_schedule: None,
                palette: night_mosque_palette(),
                update_state: UpdateCheckState::Idle,
                update_check_in_flight: false,
            })),
            audio,
            overlay,
            popup,
            tray_slot: Arc::new(Mutex::new(None)),
            store: Arc::new(store),
            adhkar_opener: Arc::default(),
        }
    }

    pub fn attach_tray(&self, tray_handle: Option<Arc<Tray>>) {
        *self.tray_slot.lock().unwrap() = tray_handle;
        self.refresh_tray();
    }

    pub fn set_palette(&self, palette: Palette) {
        self.inner.lock().unwrap().palette = palette;
    }

    pub fn settings(&self) -> AppSettings {
        self.inner.lock().unwrap().settings.clone()
    }

    pub fn update_settings<F>(&self, f: F) -> AppSettings
    where
        F: FnOnce(&mut AppSettings),
    {
        let updated = {
            let mut st = self.inner.lock().unwrap();
            f(&mut st.settings);
            st.settings_rev += 1;
            st.cached_schedule = None;
            st.settings.clone()
        };
        if let Err(err) = self.store.save(&updated) {
            eprintln!("samt-linux: failed to save settings.json ({err})");
        }
        self.refresh_tray();
        updated
    }

    pub fn trigger_update_check<F>(&self, on_done: F)
    where
        F: Fn(UpdateCheckState) + Send + 'static,
    {
        {
            let mut st = self.inner.lock().unwrap();
            if st.update_check_in_flight {
                return;
            }
            st.update_check_in_flight = true;
            st.update_state = UpdateCheckState::Checking;
        }
        on_done(UpdateCheckState::Checking);
        let inner = self.inner.clone();
        let _ = thread::Builder::new()
            .name("samt-update-check".into())
            .spawn(move || {
                let result = updates::check_default_updates();
                {
                    let mut st = inner.lock().unwrap();
                    st.update_state = result.clone();
                    st.update_check_in_flight = false;
                }
                on_done(result);
            });
    }

    pub fn status_snapshot(&self, now_utc: DateTime<Utc>, daemon_running: bool) -> StatusSnapshot {
        let st = self.inner.lock().unwrap();
        build_status_snapshot(
            &st.settings,
            now_utc,
            st.muted,
            st.active_alert.clone(),
            daemon_running,
        )
    }

    pub fn preview_sound(&self, sound_id: &str) {
        let settings = self.settings();
        self.audio.play_sound_id(sound_id, &settings);
    }

    pub fn stop_audio(&self) {
        self.audio.stop();
    }

    pub fn refresh_tray(&self) {
        let tray_opt = self.tray_slot.lock().unwrap().clone();
        let Some(tray_handle) = tray_opt else { return };

        let now_utc = Utc::now();
        let (lang, muted, has_alert, tooltip) = {
            let st = self.inner.lock().unwrap();
            let snap = build_status_snapshot(
                &st.settings,
                now_utc,
                st.muted,
                st.active_alert.clone(),
                true,
            );
            let is_ar = i18n::normalize_lang(&st.settings.language) == "ar";
            let next_name = if is_ar {
                snap.next_prayer_name_ar.as_deref()
            } else {
                snap.next_prayer_name_en.as_deref()
            }
            .unwrap_or("");
            let next_time = snap.next_prayer_time_hm.as_deref().unwrap_or("");
            let muted_suffix = if st.muted {
                format!(
                    " [{}]",
                    i18n::t(&st.settings.language, "action.muted_badge")
                )
            } else {
                String::new()
            };
            let tip = LatinDigits::ensure_latin(&format!(
                "{} — {} {} ({}){}",
                i18n::t(&st.settings.language, "app.name"),
                next_name,
                next_time,
                &snap.countdown_hms[..5.min(snap.countdown_hms.len())],
                muted_suffix
            ));
            (
                st.settings.language.clone(),
                st.muted,
                st.active_alert.is_some(),
                tip,
            )
        };

        tray_handle.set_tooltip(tooltip);
        tray_handle.set_menu(tray::build_menu(&lang, muted, has_alert));
    }

    /// Spawn the 1-second background scheduler thread (prayer alerts, Adhkar
    /// reminders, special-day & user calendar reminders, suspend/resume summary,
    /// overlay auto-hide, tray tooltip refresh, and UI tick while visible).
    pub fn spawn_scheduler<F>(&self, on_ui_tick: F)
    where
        F: Fn(bool, Option<ActiveAlertSnapshot>, UpdateCheckState) + Send + 'static,
    {
        let ctrl = self.clone();
        let _ = thread::Builder::new()
            .name("samt-scheduler".into())
            .spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(1));
                    ctrl.tick(Utc::now(), &on_ui_tick);
                }
            });
    }

    fn tick<F>(&self, now_utc: DateTime<Utc>, on_ui_tick: &F)
    where
        F: Fn(bool, Option<ActiveAlertSnapshot>, UpdateCheckState),
    {
        let mut to_fire: Vec<(PlannedNotification, AppSettings, String, Palette)> = Vec::new();
        let mut missed_to_notify: Option<(String, Vec<String>)> = None;
        let mut reminders_due = DueReminders::default();
        let mut abandoned = false;
        let mut should_refresh_tray = false;

        {
            let mut st = self.inner.lock().unwrap();
            let now_mono = Instant::now();
            let wall_delta = now_utc - st.last_wall_utc;
            let mono_delta = now_mono.saturating_duration_since(st.last_mono);
            let prev_wall_utc = st.last_wall_utc;
            st.last_wall_utc = now_utc;
            st.last_mono = now_mono;

            let location = st
                .settings
                .get_active_location()
                .cloned()
                .unwrap_or_else(KnownLocations::kennadsa);
            let profile = st.settings.get_active_calculation_profile();
            let tz = KnownLocations::resolve_timezone(
                &location.time_zone_id,
                location.country_code.as_deref(),
            );
            let now_fixed = now_utc.with_timezone(&tz).fixed_offset();
            let prev_fixed = prev_wall_utc.with_timezone(&tz).fixed_offset();
            let today = now_fixed.date_naive();
            let now_time = now_fixed.time();

            // Roll fired sets cleanly at local midnight.
            if st.last_local_date != Some(today) {
                st.fired_ids.clear();
                st.fired_after_prayer.clear();
                st.last_local_date = Some(today);
                st.cached_schedule = None;
            }

            let needs_recalc = st
                .cached_schedule
                .as_ref()
                .is_none_or(|(d, lid, rev, _, _)| {
                    *d != today || *lid != location.id || *rev != st.settings_rev
                });
            if needs_recalc {
                let today_sched = PrayerEngine::calculate(today, &location, &profile, Some(tz));
                let tomorrow_sched = PrayerEngine::calculate(
                    today + TimeDelta::days(1),
                    &location,
                    &profile,
                    Some(tz),
                );
                st.cached_schedule = Some((
                    today,
                    location.id,
                    st.settings_rev,
                    today_sched,
                    tomorrow_sched,
                ));
            }
            let today_sched = st.cached_schedule.as_ref().unwrap().3.clone();

            // Suspend / resume clock-jump detection: never play a stale late adhan.
            let jump_secs = wall_delta.num_seconds() - mono_delta.as_secs() as i64;
            let jumped = jump_secs > 30 || wall_delta.num_seconds() > 120;
            if jumped {
                if st.flow.abandon(now_utc) {
                    st.clear_alert();
                    abandoned = true;
                }
                let missed = NotificationPlanner::plan_missed(
                    &today_sched,
                    &st.settings.notification_rules,
                    now_fixed,
                    prev_fixed,
                    Some(TimeDelta::minutes(2)),
                    location.suppress_dhuhr_notifications_on_friday,
                );
                let mut lines = Vec::new();
                for item in missed {
                    if st.fired_ids.insert(fired_key(&item))
                        && item.kind == PlannedNotificationKind::PrayerStart
                    {
                        lines.push(format!(
                            "{} — {}",
                            i18n::prayer_name(&st.settings.language, item.prayer),
                            item.fire_at_display_time()
                        ));
                    }
                }
                if !lines.is_empty() && st.settings.show_missed_alert_on_resume && !st.muted {
                    missed_to_notify = Some((
                        i18n::t(&st.settings.language, "notify.missed_title").to_string(),
                        lines,
                    ));
                }
                // Also mark missed special-day and user reminders.
                reminders::collect_missed(&mut st, now_fixed, prev_fixed, tz, &mut reminders_due);
            } else if !st.muted {
                let grace_start = now_fixed - TimeDelta::minutes(2);
                let window_start = if prev_fixed < grace_start {
                    grace_start
                } else {
                    prev_fixed
                };
                let due = NotificationPlanner::plan(
                    &today_sched,
                    &st.settings.notification_rules,
                    window_start,
                    location.suppress_dhuhr_notifications_on_friday,
                );
                for item in due {
                    if item.fire_at <= now_fixed && st.fired_ids.insert(fired_key(&item)) {
                        to_fire.push((
                            item,
                            st.settings.clone(),
                            location.display_name.clone(),
                            st.palette,
                        ));
                    }
                }

                reminders::collect_due(&mut st, window_start, now_fixed, tz, &mut reminders_due);

                adhkar::queue_clock_adhkar(&mut st, today, now_time, now_utc);
            }

            // Refresh tray tooltip once per minute (when HH:MM changes).
            let minute_key = LatinDigits::time_hm(now_fixed);
            if st.last_tooltip_key != minute_key {
                st.last_tooltip_key = minute_key;
                should_refresh_tray = true;
            }
        }

        if abandoned {
            self.audio.stop();
            self.overlay.hide();
            should_refresh_tray = true;
        }

        if let Some((title, lines)) = missed_to_notify {
            notify::send_missed_summary(&title, &lines);
        }

        for (item, settings, loc_name, palette) in to_fire {
            let is_start = item.kind == PlannedNotificationKind::PrayerStart;
            let lang = settings.language.clone();
            let prayer_localized = i18n::prayer_name(&lang, item.prayer).to_string();
            let time_hm = item.fire_at_display_time();

            if item.channels.contains(NotificationChannel::WINDOWS_TOAST) {
                let title = if is_start {
                    format!(
                        "{} {}",
                        i18n::t(&lang, "notify.prayer_start_title"),
                        prayer_localized
                    )
                } else {
                    format!(
                        "{} {}",
                        i18n::t(&lang, "notify.before_title"),
                        prayer_localized
                    )
                };
                let body = if is_start {
                    format!("{} — {}", LatinDigits::ensure_latin(&loc_name), time_hm)
                } else {
                    format!(
                        "{} {} — {}",
                        item.offset_minutes.unwrap_or(15),
                        i18n::t(&lang, "notify.minutes_left"),
                        time_hm
                    )
                };
                notify::send_prayer_alert(&title, &body, is_start);
            }

            let overlay = (item.channels.contains(NotificationChannel::OVERLAY)
                && settings.default_overlay.enabled)
                .then(|| OverlayContent {
                    title: prayer_localized.clone(),
                    subtitle: LatinDigits::ensure_latin(&loc_name),
                    time_label: time_hm.clone(),
                    is_before: !is_start,
                    lang: lang.clone(),
                    palette,
                });
            let sound_id = item.channels.contains(NotificationChannel::AUDIO).then(|| {
                if is_start {
                    settings.adhan_sound_id.clone()
                } else {
                    settings.pre_alert_sound_id.clone()
                }
            });
            let (name_ar, name_en) = prayer_names(item.prayer);
            self.begin_alert(
                AlertRequest {
                    snapshot: ActiveAlertSnapshot {
                        kind: if is_start {
                            "PrayerStart".into()
                        } else {
                            "BeforePrayer".into()
                        },
                        prayer_id: item.prayer.as_str().into(),
                        prayer_name_ar: name_ar.into(),
                        prayer_name_en: name_en.into(),
                        time_hm,
                    },
                    sound_id,
                    overlay,
                    silent_hold_secs: if is_start { 60 } else { 12 },
                },
                &settings,
            );
            should_refresh_tray = true;

            // Queue After-prayer Adhkar; they wait for the Adhan to finish.
            if is_start && settings.adhkar_reminders_enabled && settings.adhkar_after_prayer_enabled
            {
                self.queue_after_prayer_adhkar(item.fire_at, item.prayer, &settings, now_utc);
            }
        }

        self.deliver_reminders(reminders_due);

        let (step, playback, muted_now, alert_now, update_now) = {
            let mut st = self.inner.lock().unwrap();
            let playback = st.alert_playback;
            let playing = playback.is_some_and(|id| self.audio.is_playing(id));
            let step = st.flow.tick(Utc::now(), playing);
            if step.close_alert {
                st.clear_alert();
            } else if playback.is_some() && !playing {
                // Ended or replaced by a preview: there is nothing left to mute.
                self.sync_overlay_sound(&st);
            }
            (
                step,
                playback,
                st.muted,
                st.active_alert.clone(),
                st.update_state.clone(),
            )
        };
        if step.close_alert {
            if let Some(id) = playback {
                self.audio.stop_playback(id);
            }
            self.overlay.hide();
            should_refresh_tray = true;
        }
        self.open_adhkar(step.open_adhkar);

        if should_refresh_tray {
            self.refresh_tray();
        }
        let _ = ThemePackage::NightMosque;
        on_ui_tick(muted_now, alert_now, update_now);
    }
}
