use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};
use rune::OverlayHandle;
use rune::tray::Tray;
use samt_core::{
    AdhkarCatalog, AdhkarCollectionKind, AlertFlow, AppSettings, CalendarReminderDelivery,
    KnownLocations, LatinDigits, NotificationChannel, NotificationPlanner, PlannedNotification,
    PlannedNotificationKind, PrayerEngine, PrayerEvent, PrayerSchedule, SettingsStore,
    SpecialDayReminderPlanner, UserCalendarReminderPlanner,
};
use samt_ipc::{ActiveAlertSnapshot, StatusSnapshot, build_status_snapshot, prayer_names};

use crate::audio::{AudioController, PlaybackId};
use crate::i18n;
use crate::notify;
use crate::overlay::OverlayState;
use crate::theme::{Palette, ThemePackage, night_mosque_palette};
use crate::tray;
use crate::updates::{self, UpdateCheckState};

pub struct SharedRuntime {
    pub settings: AppSettings,
    pub settings_rev: u64,
    pub muted: bool,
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

type AdhkarOpener = Arc<dyn Fn(AdhkarCollectionKind) + Send + Sync>;

/// An alert about to take over: what to announce, play and draw.
struct AlertRequest {
    snapshot: ActiveAlertSnapshot,
    sound_id: Option<String>,
    overlay: Option<OverlayContent>,
    /// How long the alert stays when nothing plays.
    silent_hold_secs: u64,
}

struct OverlayContent {
    title: String,
    subtitle: String,
    time_label: String,
    is_before: bool,
    lang: String,
    palette: Palette,
}

#[derive(Clone)]
pub struct RuntimeController {
    inner: Arc<Mutex<SharedRuntime>>,
    audio: AudioController,
    overlay: OverlayHandle<OverlayState>,
    tray_slot: Arc<Mutex<Option<Arc<Tray>>>>,
    store: Arc<SettingsStore>,
    adhkar_opener: Arc<OnceLock<AdhkarOpener>>,
}

impl RuntimeController {
    pub fn new(
        settings: AppSettings,
        audio: AudioController,
        overlay: OverlayHandle<OverlayState>,
        store: SettingsStore,
    ) -> Self {
        let now_utc = Utc::now();
        Self {
            inner: Arc::new(Mutex::new(SharedRuntime {
                settings,
                settings_rev: 0,
                muted: false,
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
            tray_slot: Arc::new(Mutex::new(None)),
            store: Arc::new(store),
            adhkar_opener: Arc::default(),
        }
    }

    /// How to bring up the reader window; without one a notification is sent.
    pub fn set_adhkar_opener(&self, opener: AdhkarOpener) {
        let _ = self.adhkar_opener.set(opener);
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
    fn begin_alert(&self, request: AlertRequest, settings: &AppSettings) {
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

    /// Bring up the due readers; the after-prayer one goes last so it stays in front.
    fn open_adhkar(&self, mut kinds: Vec<AdhkarCollectionKind>) {
        if kinds.is_empty() {
            return;
        }
        let settings = self.settings();
        if !settings.adhkar_reminders_enabled {
            return;
        }
        kinds.sort_by_key(|kind| *kind == AdhkarCollectionKind::AfterPrayer);
        for kind in kinds {
            match self.adhkar_opener.get() {
                Some(open) => open(kind),
                None => send_adhkar_notification(&settings.language, kind),
            }
        }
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
        let mut special_to_notify: Vec<(String, String)> = Vec::new();
        let mut user_rem_to_notify: Vec<(String, String, bool, AppSettings)> = Vec::new();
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
                    st.active_alert = None;
                    st.alert_playback = None;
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
                    if st.fired_ids.insert(item.id.clone())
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
                for item in SpecialDayReminderPlanner::plan_missed(
                    now_fixed,
                    prev_fixed,
                    &st.settings,
                    tz,
                    Some(TimeDelta::minutes(2)),
                    None,
                ) {
                    if st.fired_ids.insert(item.id) && !st.muted {
                        let names: Vec<&str> = item
                            .display_keys
                            .iter()
                            .map(|k| i18n::t(&st.settings.language, k))
                            .collect();
                        special_to_notify.push((
                            i18n::t(&st.settings.language, "notify.special_title").to_string(),
                            names.join(" · "),
                        ));
                    }
                }
                for item in UserCalendarReminderPlanner::plan_missed(
                    now_fixed,
                    prev_fixed,
                    &st.settings,
                    tz,
                    Some(TimeDelta::minutes(2)),
                ) {
                    if st.fired_ids.insert(item.id) && !st.muted {
                        user_rem_to_notify.push((
                            item.title,
                            item.note,
                            false,
                            st.settings.clone(),
                        ));
                    }
                }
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
                    if item.fire_at <= now_fixed && st.fired_ids.insert(item.id.clone()) {
                        to_fire.push((
                            item,
                            st.settings.clone(),
                            location.display_name.clone(),
                            st.palette,
                        ));
                    }
                }

                // Special-day reminders (sibling planner, toast-only).
                for item in SpecialDayReminderPlanner::plan(window_start, &st.settings, tz, None) {
                    if item.fire_at <= now_fixed && st.fired_ids.insert(item.id) {
                        let names: Vec<&str> = item
                            .display_keys
                            .iter()
                            .map(|k| i18n::t(&st.settings.language, k))
                            .collect();
                        special_to_notify.push((
                            i18n::t(&st.settings.language, "notify.special_title").to_string(),
                            names.join(" · "),
                        ));
                    }
                }

                // User calendar reminders.
                let play_sound = st
                    .settings
                    .calendar_reminder_delivery
                    .contains(CalendarReminderDelivery::SOUND);
                for item in UserCalendarReminderPlanner::plan(window_start, &st.settings, tz) {
                    if item.fire_at <= now_fixed && st.fired_ids.insert(item.id) {
                        user_rem_to_notify.push((
                            item.title,
                            item.note,
                            play_sound,
                            st.settings.clone(),
                        ));
                    }
                }

                // Scheduled Adhkar clock reminders.
                if st.settings.adhkar_reminders_enabled {
                    if st.settings.adhkar_morning_enabled
                        && st.last_adhkar_morning != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_morning_time)
                    {
                        st.last_adhkar_morning = Some(today);
                        st.flow.queue_adhkar(AdhkarCollectionKind::Morning, now_utc);
                    }
                    if st.settings.adhkar_evening_enabled
                        && st.last_adhkar_evening != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_evening_time)
                    {
                        st.last_adhkar_evening = Some(today);
                        st.flow.queue_adhkar(AdhkarCollectionKind::Evening, now_utc);
                    }
                    if st.settings.adhkar_sleep_enabled
                        && st.last_adhkar_sleep != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_sleep_time)
                    {
                        st.last_adhkar_sleep = Some(today);
                        st.flow.queue_adhkar(AdhkarCollectionKind::Sleep, now_utc);
                    }
                }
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
                let key = format!("{}:{}", item.fire_at.date_naive(), item.prayer.as_str());
                let mut st = self.inner.lock().unwrap();
                if st.fired_after_prayer.insert(key) {
                    let delay = settings.adhkar_after_prayer_delay_minutes.clamp(0, 180);
                    st.flow.queue_adhkar(
                        AdhkarCollectionKind::AfterPrayer,
                        now_utc + TimeDelta::minutes(delay as i64),
                    );
                }
            }
        }

        for (title, body) in special_to_notify {
            notify::send_notification(&title, &body, 1, 15_000);
        }
        for (title, note, play_sound, settings) in user_rem_to_notify {
            let body = if note.is_empty() {
                i18n::t(&settings.language, "notify.user_reminder_title").to_string()
            } else {
                note
            };
            notify::send_notification(&title, &body, 1, 15_000);
            // A reminder chime never talks over an Adhan.
            if play_sound && self.inner.lock().unwrap().alert_playback.is_none() {
                self.audio
                    .play_sound_id(&settings.pre_alert_sound_id, &settings);
            }
        }

        let (step, playback, muted_now, alert_now, update_now) = {
            let mut st = self.inner.lock().unwrap();
            let playback = st.alert_playback;
            let playing = playback.is_some_and(|id| self.audio.is_playing(id));
            let step = st.flow.tick(Utc::now(), playing);
            if step.close_alert {
                st.active_alert = None;
                st.alert_playback = None;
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

fn in_clock_window(now: NaiveTime, raw_time: &str) -> bool {
    let trimmed = raw_time.trim();
    let parsed = NaiveTime::parse_from_str(trimmed, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%-H:%M"))
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M:%S"));
    let Ok(at) = parsed else { return false };
    let end = at + TimeDelta::minutes(2);
    if end > at {
        now >= at && now < end
    } else {
        now >= at || now < end
    }
}

fn send_adhkar_notification(lang: &str, kind: AdhkarCollectionKind) {
    let title = i18n::t(lang, "adhkar.notify_title");
    let body = i18n::t(lang, &AdhkarCatalog::get(kind).title_key);
    notify::send_notification(title, body, 1, 15_000);
}

#[cfg(test)]
mod tests {
    //! The real scheduler and audio thread, driven with a silent file. No window
    //! is opened: the overlay handle belongs to an app that never runs.

    use super::*;
    use rodio::OutputStream;
    use samt_core::{SettingsJson, UserSoundEntry};
    use std::path::{Path, PathBuf};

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
                crate::overlay::OverlayState::sample(Arc::default(), Arc::default()),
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
