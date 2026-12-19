use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};
use rune::OverlayHandle;
use rune::tray::Tray;
use samt_core::{
    AdhkarCatalog, AdhkarCollectionKind, AppSettings, CalendarReminderDelivery, KnownLocations,
    LatinDigits, NotificationChannel, NotificationPlanner, PlannedNotification,
    PlannedNotificationKind, PrayerEngine, PrayerEvent, PrayerSchedule, SettingsStore,
    SpecialDayReminderPlanner, UserCalendarReminderPlanner,
};
use samt_ipc::{ActiveAlertSnapshot, StatusSnapshot, build_status_snapshot, prayer_names};

use crate::audio::AudioController;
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
    pub alert_expires_at: Option<Instant>,
    pub fired_ids: HashSet<String>,
    pub fired_after_prayer: HashSet<String>,
    pub queued_after_prayer: bool,
    pub scheduled_after_prayer_utc: Option<DateTime<Utc>>,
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

#[derive(Clone)]
pub struct RuntimeController {
    inner: Arc<Mutex<SharedRuntime>>,
    audio: AudioController,
    overlay: OverlayHandle<OverlayState>,
    tray_slot: Arc<Mutex<Option<Arc<Tray>>>>,
    store: Arc<SettingsStore>,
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
                alert_expires_at: None,
                fired_ids: HashSet::new(),
                fired_after_prayer: HashSet::new(),
                queued_after_prayer: false,
                scheduled_after_prayer_utc: None,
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

    pub fn set_muted(&self, muted: bool) -> bool {
        {
            let mut st = self.inner.lock().unwrap();
            st.muted = muted;
        }
        if muted {
            self.audio.stop();
        }
        self.refresh_tray();
        muted
    }

    pub fn toggle_mute(&self) -> bool {
        let next = {
            let mut st = self.inner.lock().unwrap();
            st.muted = !st.muted;
            st.muted
        };
        if next {
            self.audio.stop();
        }
        self.refresh_tray();
        next
    }

    pub fn dismiss_alert(&self) {
        self.audio.stop();
        let queued_adhkar = {
            let mut st = self.inner.lock().unwrap();
            st.active_alert = None;
            st.alert_expires_at = None;
            if st.queued_after_prayer && st.settings.adhkar_reminders_enabled && !st.muted {
                st.queued_after_prayer = false;
                Some(st.settings.language.clone())
            } else {
                None
            }
        };
        self.overlay.hide();
        if let Some(lang) = queued_adhkar {
            send_adhkar_notification(&lang, AdhkarCollectionKind::AfterPrayer);
        }
        self.refresh_tray();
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
        let dir = i18n::direction_for(&lang);
        let title = i18n::prayer_name(&lang, PrayerEvent::Asr).to_string();
        let (name_ar, name_en) = prayer_names(PrayerEvent::Asr);

        {
            let mut st = self.inner.lock().unwrap();
            st.active_alert = Some(ActiveAlertSnapshot {
                kind: "PrayerStart".into(),
                prayer_id: "Asr".into(),
                prayer_name_ar: name_ar.into(),
                prayer_name_en: name_en.into(),
                time_hm: time_hm.clone(),
            });
            st.alert_expires_at = Some(Instant::now() + Duration::from_secs(30));
        }

        self.overlay.update(move |ov, _tx| {
            ov.prayer_title = title;
            ov.subtitle = LatinDigits::ensure_latin(&loc_name);
            ov.time_label = time_hm;
            ov.is_before = false;
            ov.lang = lang;
            ov.dir = dir;
            ov.palette = palette;
        });
        self.overlay.show();
        if settings.adhan_sound_id != samt_core::BuiltInSoundIds::SILENT {
            self.audio.play_sound_id(&settings.adhan_sound_id, &settings);
        } else {
            eprintln!("samt-linux: test adhan overlay triggered with silent sound selected");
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
                format!(" [{}]", i18n::t(&st.settings.language, "action.muted_badge"))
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
        let mut adhkar_to_notify: Vec<(String, AdhkarCollectionKind)> = Vec::new();
        let mut special_to_notify: Vec<(String, String)> = Vec::new();
        let mut user_rem_to_notify: Vec<(String, String, bool, AppSettings)> = Vec::new();
        let mut should_hide_overlay = false;
        let mut should_refresh_tray = false;

        let (muted_now, alert_now, update_now) = {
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

            let needs_recalc = st.cached_schedule.as_ref().is_none_or(|(d, lid, rev, _, _)| {
                *d != today || *lid != location.id || *rev != st.settings_rev
            });
            if needs_recalc {
                let today_sched = PrayerEngine::calculate(today, &location, &profile, Some(tz));
                let tomorrow_sched =
                    PrayerEngine::calculate(today + TimeDelta::days(1), &location, &profile, Some(tz));
                st.cached_schedule =
                    Some((today, location.id, st.settings_rev, today_sched, tomorrow_sched));
            }
            let today_sched = st.cached_schedule.as_ref().unwrap().3.clone();

            // Suspend / resume clock-jump detection: never play a stale late adhan.
            let jump_secs = wall_delta.num_seconds() - mono_delta.as_secs() as i64;
            let jumped = jump_secs > 30 || wall_delta.num_seconds() > 120;
            if jumped {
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

                // Scheduled Adhkar clock reminders + delayed after-prayer.
                if st.settings.adhkar_reminders_enabled {
                    let lang = st.settings.language.clone();
                    if let Some(sched_utc) = st.scheduled_after_prayer_utc
                        && st.settings.adhkar_after_prayer_enabled
                        && now_utc >= sched_utc
                    {
                        st.scheduled_after_prayer_utc = None;
                        adhkar_to_notify.push((lang.clone(), AdhkarCollectionKind::AfterPrayer));
                    }
                    if st.settings.adhkar_morning_enabled
                        && st.last_adhkar_morning != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_morning_time)
                    {
                        st.last_adhkar_morning = Some(today);
                        adhkar_to_notify.push((lang.clone(), AdhkarCollectionKind::Morning));
                    }
                    if st.settings.adhkar_evening_enabled
                        && st.last_adhkar_evening != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_evening_time)
                    {
                        st.last_adhkar_evening = Some(today);
                        adhkar_to_notify.push((lang.clone(), AdhkarCollectionKind::Evening));
                    }
                    if st.settings.adhkar_sleep_enabled
                        && st.last_adhkar_sleep != Some(today)
                        && in_clock_window(now_time, &st.settings.adhkar_sleep_time)
                    {
                        st.last_adhkar_sleep = Some(today);
                        adhkar_to_notify.push((lang, AdhkarCollectionKind::Sleep));
                    }
                }
            }

            // Auto-hide overlay after expiry (and flush queued After-prayer Adhkar).
            if let Some(expires) = st.alert_expires_at
                && Instant::now() >= expires
            {
                st.alert_expires_at = None;
                st.active_alert = None;
                should_hide_overlay = true;
                should_refresh_tray = true;
                if st.queued_after_prayer && st.settings.adhkar_reminders_enabled && !st.muted {
                    st.queued_after_prayer = false;
                    adhkar_to_notify.push((
                        st.settings.language.clone(),
                        AdhkarCollectionKind::AfterPrayer,
                    ));
                }
            }

            // Refresh tray tooltip once per minute (when HH:MM changes).
            let minute_key = LatinDigits::time_hm(now_fixed);
            if st.last_tooltip_key != minute_key {
                st.last_tooltip_key = minute_key;
                should_refresh_tray = true;
            }

            (st.muted, st.active_alert.clone(), st.update_state.clone())
        };

        if let Some((title, lines)) = missed_to_notify {
            notify::send_missed_summary(&title, &lines);
        }

        for (item, settings, loc_name, palette) in to_fire {
            let is_start = item.kind == PlannedNotificationKind::PrayerStart;
            let lang = settings.language.clone();
            let dir = i18n::direction_for(&lang);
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
                    format!("{} {}", i18n::t(&lang, "notify.before_title"), prayer_localized)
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

            let mut overlay_shown = false;
            if item.channels.contains(NotificationChannel::OVERLAY)
                && settings.default_overlay.enabled
            {
                overlay_shown = true;
                let (name_ar, name_en) = prayer_names(item.prayer);
                let hold_secs = if is_start {
                    60u64.max(settings.default_overlay.post_audio_hold.num_seconds().max(5) as u64)
                } else {
                    12u64
                };
                {
                    let mut st = self.inner.lock().unwrap();
                    st.active_alert = Some(ActiveAlertSnapshot {
                        kind: if is_start {
                            "PrayerStart".into()
                        } else {
                            "BeforePrayer".into()
                        },
                        prayer_id: item.prayer.as_str().into(),
                        prayer_name_ar: name_ar.into(),
                        prayer_name_en: name_en.into(),
                        time_hm: time_hm.clone(),
                    });
                    st.alert_expires_at = Some(Instant::now() + Duration::from_secs(hold_secs));
                }
                let loc_clone = LatinDigits::ensure_latin(&loc_name);
                let p_title = prayer_localized.clone();
                let t_label = time_hm.clone();
                let ov_lang = lang.clone();
                self.overlay.update(move |ov, _tx| {
                    ov.prayer_title = p_title;
                    ov.subtitle = loc_clone;
                    ov.time_label = t_label;
                    ov.is_before = !is_start;
                    ov.lang = ov_lang;
                    ov.dir = dir;
                    ov.palette = palette;
                });
                self.overlay.show();
                should_refresh_tray = true;
            }

            if item.channels.contains(NotificationChannel::AUDIO) {
                let sound_id = if is_start {
                    &settings.adhan_sound_id
                } else {
                    &settings.pre_alert_sound_id
                };
                self.audio.play_sound_id(sound_id, &settings);
            }

            // Schedule After-prayer Adhkar reminder when PrayerStart fires.
            if is_start && settings.adhkar_reminders_enabled && settings.adhkar_after_prayer_enabled
            {
                let key = format!("{}:{}", item.fire_at.date_naive(), item.prayer.as_str());
                let mut st = self.inner.lock().unwrap();
                if st.fired_after_prayer.insert(key) {
                    let delay = settings.adhkar_after_prayer_delay_minutes.clamp(0, 180);
                    if delay > 0 {
                        st.queued_after_prayer = false;
                        st.scheduled_after_prayer_utc =
                            Some(now_utc + TimeDelta::minutes(delay as i64));
                    } else if overlay_shown {
                        st.scheduled_after_prayer_utc = None;
                        st.queued_after_prayer = true;
                    } else {
                        adhkar_to_notify.push((lang, AdhkarCollectionKind::AfterPrayer));
                    }
                }
            }
        }

        for (lang, kind) in adhkar_to_notify {
            send_adhkar_notification(&lang, kind);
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
            if play_sound {
                self.audio.play_sound_id(&settings.pre_alert_sound_id, &settings);
            }
        }

        if should_hide_overlay {
            self.overlay.hide();
        }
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
