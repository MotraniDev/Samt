use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

use crate::domain::{
    AppSettings, AsrMadhab, AudioProfile, AudioSource, BuiltInSoundIds, CalculationMethods,
    CalendarPrimaryMode, CalendarReminderDelivery, LocationProfile, NotificationChannel,
    NotificationEventKind, NotificationRule, OverlayEdge, OverlayProfile, PrayerEvent,
    UserCalendarReminder, UserSoundEntry,
};
use crate::locations::KnownLocations;
use crate::notifications::NotificationRulesComposer;
use crate::time::HijriConverter;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct SettingsJson;

impl SettingsJson {
    pub fn create_default() -> AppSettings {
        let kennadsa = KnownLocations::kennadsa();
        AppSettings {
            schema_version: AppSettings::CURRENT_SCHEMA_VERSION,
            language: "ar".into(),
            theme: "system".into(),
            active_location_id: Some(kennadsa.id),
            active_calculation_profile_id: CalculationMethods::ALGERIA_ID.into(),
            asr_madhab: AsrMadhab::Standard,
            auto_start_enabled: true,
            show_missed_alert_on_resume: true,
            auto_check_updates: true,
            adhkar_reminders_enabled: false,
            adhkar_morning_enabled: true,
            adhkar_evening_enabled: true,
            adhkar_after_prayer_enabled: true,
            adhkar_sleep_enabled: true,
            adhkar_morning_time: "06:00".into(),
            adhkar_evening_time: "17:00".into(),
            adhkar_sleep_time: "22:00".into(),
            adhkar_after_prayer_delay_minutes: 0,
            adhkar_auto_advance_enabled: true,
            window_opacity: 1.0,
            setup_wizard_completed: false,
            hijri_day_offset: 0,
            calendar_country_override: None,
            special_day_reminders_enabled: false,
            special_day_islamic_set_enabled: false,
            special_day_country_set_enabled: false,
            special_day_reminder_time: "09:00".into(),
            special_day_muted_ids: Vec::new(),
            calendar_primary_mode: CalendarPrimaryMode::Hijri,
            calendar_reminder_delivery: CalendarReminderDelivery::WINDOWS_NOTIFICATION,
            user_calendar_reminders: Vec::new(),
            locations: vec![
                kennadsa,
                KnownLocations::bechar(),
                KnownLocations::oran(),
                KnownLocations::algiers(),
            ],
            notification_rules: Self::create_default_notification_rules(),
            default_audio: Self::create_default_audio(),
            default_overlay: Self::create_default_overlay(),
            adhan_sound_id: BuiltInSoundIds::ADHAN_ALAQSA.into(),
            pre_alert_sound_id: BuiltInSoundIds::TAKBIR.into(),
            user_sounds: Vec::new(),
            minute_adjustments: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    pub fn create_default_audio() -> AudioProfile {
        AudioProfile {
            source: AudioSource::Library,
            file_path: None,
            sound_id: Some(BuiltInSoundIds::ADHAN_ALAQSA.into()),
            loop_audio: false,
            extra: BTreeMap::new(),
        }
    }

    pub fn create_default_overlay() -> OverlayProfile {
        OverlayProfile {
            enabled: true,
            entry_edge: OverlayEdge::Bottom,
            animation_duration: TimeDelta::milliseconds(280),
            post_audio_hold: TimeDelta::seconds(5),
            opacity: 0.94,
            extra: BTreeMap::new(),
        }
    }

    pub fn create_default_notification_rules() -> Vec<NotificationRule> {
        let mut exceptions = BTreeMap::new();
        exceptions.insert(PrayerEvent::Fajr, Some(30));
        let five: BTreeSet<PrayerEvent> = PrayerEvent::FIVE_DAILY.into_iter().collect();
        NotificationRulesComposer::compose(
            15,
            &exceptions,
            &five,
            &five,
            NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY),
            NotificationChannel::ALL,
            true,
            true,
        )
    }

    pub fn serialize(settings: &AppSettings) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(settings)
    }

    pub fn deserialize(json: &str) -> Result<AppSettings, serde_json::Error> {
        let parsed: AppSettings = serde_json::from_str(json)?;
        Ok(Self::normalize(parsed))
    }

    /// Whether nothing in `json` would be lost by loading it.
    fn reads_completely(json: &str) -> bool {
        let reminders_read = serde_json::from_str::<Value>(json).is_ok_and(|file| {
            file.get("userCalendarReminders")
                .and_then(Value::as_array)
                .is_none_or(|all| {
                    all.iter()
                        .all(|one| UserCalendarReminder::deserialize(one).is_ok())
                })
        });
        reminders_read && serde_json::from_str::<AppSettings>(json).is_ok()
    }

    pub fn normalize(settings: AppSettings) -> AppSettings {
        let locations: Vec<LocationProfile> = if settings.locations.is_empty() {
            Self::create_default().locations
        } else {
            settings
                .locations
                .into_iter()
                .map(normalize_location)
                .collect()
        };

        let active_location_id = match settings.active_location_id {
            Some(id) if locations.iter().any(|l| l.id == id) => Some(id),
            _ => Some(locations[0].id),
        };

        let method = if settings.active_calculation_profile_id.trim().is_empty() {
            CalculationMethods::ALGERIA_ID.into()
        } else {
            settings.active_calculation_profile_id
        };

        let rules = if settings.notification_rules.is_empty() {
            Self::create_default_notification_rules()
        } else if is_legacy_audio(&settings.default_audio) {
            upgrade_legacy_default_rules(settings.notification_rules)
        } else {
            // In a current file toast-only is the user's own choice.
            settings.notification_rules
        };

        let country_override = settings.calendar_country_override.and_then(|s| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_ascii_uppercase())
            }
        });

        let delivery = CalendarReminderDelivery::from_bits_truncate(
            settings.calendar_reminder_delivery.bits(),
        );
        let delivery = if delivery == CalendarReminderDelivery::NONE {
            CalendarReminderDelivery::WINDOWS_NOTIFICATION
        } else {
            delivery
        };

        AppSettings {
            schema_version: AppSettings::CURRENT_SCHEMA_VERSION,
            language: if settings.language.trim().is_empty() {
                "ar".into()
            } else {
                settings.language
            },
            theme: if settings.theme.trim().is_empty() {
                "system".into()
            } else {
                settings.theme
            },
            active_location_id,
            active_calculation_profile_id: method,
            asr_madhab: settings.asr_madhab,
            auto_start_enabled: settings.auto_start_enabled,
            show_missed_alert_on_resume: settings.show_missed_alert_on_resume,
            auto_check_updates: settings.auto_check_updates,
            adhkar_reminders_enabled: settings.adhkar_reminders_enabled,
            adhkar_morning_enabled: settings.adhkar_morning_enabled,
            adhkar_evening_enabled: settings.adhkar_evening_enabled,
            adhkar_after_prayer_enabled: settings.adhkar_after_prayer_enabled,
            adhkar_sleep_enabled: settings.adhkar_sleep_enabled,
            adhkar_morning_time: Self::normalize_clock_time(
                Some(&settings.adhkar_morning_time),
                "06:00",
            ),
            adhkar_evening_time: Self::normalize_clock_time(
                Some(&settings.adhkar_evening_time),
                "17:00",
            ),
            adhkar_sleep_time: Self::normalize_clock_time(
                Some(&settings.adhkar_sleep_time),
                "22:00",
            ),
            adhkar_after_prayer_delay_minutes: settings
                .adhkar_after_prayer_delay_minutes
                .clamp(0, 180),
            adhkar_auto_advance_enabled: settings.adhkar_auto_advance_enabled,
            window_opacity: settings.window_opacity.clamp(0.30, 1.0),
            setup_wizard_completed: settings.setup_wizard_completed,
            hijri_day_offset: HijriConverter::clamp_day_offset(settings.hijri_day_offset),
            calendar_country_override: country_override,
            special_day_reminders_enabled: settings.special_day_reminders_enabled,
            special_day_islamic_set_enabled: settings.special_day_islamic_set_enabled,
            special_day_country_set_enabled: settings.special_day_country_set_enabled,
            special_day_reminder_time: Self::normalize_clock_time(
                Some(&settings.special_day_reminder_time),
                "09:00",
            ),
            special_day_muted_ids: normalize_special_day_muted_ids(settings.special_day_muted_ids),
            calendar_primary_mode: settings.calendar_primary_mode,
            calendar_reminder_delivery: delivery,
            user_calendar_reminders: normalize_user_calendar_reminders(
                settings.user_calendar_reminders,
            ),
            locations,
            notification_rules: rules,
            default_audio: normalize_audio(settings.default_audio),
            default_overlay: settings.default_overlay,
            adhan_sound_id: if settings.adhan_sound_id.trim().is_empty() {
                BuiltInSoundIds::ADHAN_ALAQSA.into()
            } else {
                settings.adhan_sound_id.trim().to_string()
            },
            pre_alert_sound_id: if settings.pre_alert_sound_id.trim().is_empty() {
                BuiltInSoundIds::TAKBIR.into()
            } else {
                settings.pre_alert_sound_id.trim().to_string()
            },
            user_sounds: normalize_user_sounds(settings.user_sounds),
            minute_adjustments: normalize_minute_adjustments(settings.minute_adjustments),
            extra: settings.extra,
        }
    }

    pub fn normalize_clock_time(value: Option<&str>, fallback: &str) -> String {
        let Some(raw) = value else {
            return fallback.to_string();
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return fallback.to_string();
        }
        for fmt in ["%H:%M:%S", "%H:%M", "%-H:%M", "%-H:%M:%S"] {
            if let Ok(t) = NaiveTime::parse_from_str(trimmed, fmt) {
                return t.format("%H:%M").to_string();
            }
        }
        fallback.to_string()
    }
}

fn normalize_location(mut loc: LocationProfile) -> LocationProfile {
    loc.country_code = loc.country_code.and_then(|c| {
        let t = c.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_ascii_uppercase())
        }
    });
    loc
}

/// The audio profile of a file written before the sound library.
fn is_legacy_audio(audio: &AudioProfile) -> bool {
    let missing_sound = audio
        .sound_id
        .as_deref()
        .is_none_or(|s| s.trim().is_empty());
    let missing_file = audio
        .file_path
        .as_deref()
        .is_none_or(|s| s.trim().is_empty());
    matches!(
        audio.source,
        AudioSource::WindowsDefault | AudioSource::Bundled
    ) && missing_sound
        && missing_file
}

fn normalize_audio(audio: AudioProfile) -> AudioProfile {
    if is_legacy_audio(&audio) {
        return SettingsJson::create_default_audio();
    }
    audio
}

fn normalize_user_sounds(entries: Vec<UserSoundEntry>) -> Vec<UserSoundEntry> {
    entries
        .into_iter()
        .filter(|e| !e.id.trim().is_empty() && !e.file_path.trim().is_empty())
        .map(|mut e| {
            e.id = e.id.trim().to_string();
            e.display_name = if e.display_name.trim().is_empty() {
                e.id.clone()
            } else {
                e.display_name.trim().to_string()
            };
            e.file_path = e.file_path.trim().to_string();
            e
        })
        .collect()
}

fn normalize_minute_adjustments(source: BTreeMap<String, i32>) -> BTreeMap<String, i32> {
    let mut out = BTreeMap::new();
    for (k, minutes) in source {
        if minutes == 0 {
            continue;
        }
        let clamped = minutes.clamp(-180, 180);
        if clamped == 0 {
            continue;
        }
        if let Some(prayer) = PrayerEvent::parse_ignore_case(&k) {
            out.insert(prayer.as_str().to_string(), clamped);
        }
    }
    out
}

fn upgrade_legacy_default_rules(rules: Vec<NotificationRule>) -> Vec<NotificationRule> {
    let start_id = NotificationRulesComposer::prayer_start_rule_id();
    let before_id = NotificationRulesComposer::before_general_rule_id();
    rules
        .into_iter()
        .map(|mut rule| {
            if rule.id == start_id
                && rule.kind == NotificationEventKind::PrayerStart
                && rule.channels == NotificationChannel::WINDOWS_TOAST
            {
                rule.channels = NotificationChannel::ALL;
            } else if rule.id == before_id
                && rule.kind == NotificationEventKind::BeforePrayer
                && rule.channels == NotificationChannel::WINDOWS_TOAST
            {
                rule.channels =
                    NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY);
            }
            rule
        })
        .collect()
}

fn normalize_special_day_muted_ids(ids: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in ids {
        let id = raw.trim();
        if id.is_empty() {
            continue;
        }
        if seen.insert(id.to_ascii_lowercase()) {
            out.push(id.to_string());
        }
    }
    out
}

fn normalize_user_calendar_reminders(
    items: Vec<UserCalendarReminder>,
) -> Vec<UserCalendarReminder> {
    let mut out = Vec::new();
    for mut item in items {
        let title = item.title.trim().to_string();
        if title.is_empty() {
            continue;
        }
        item.title = title;
        item.note = item.note.trim().to_string();
        item.time = SettingsJson::normalize_clock_time(Some(&item.time), "09:00");
        item.repeat_count = item.repeat_count.clamp(1, 20);
        item.interval_minutes = item.interval_minutes.clamp(0, 1440);
        if item.repeat_count > 1 && item.interval_minutes <= 0 {
            item.interval_minutes = 5;
        }
        out.push(item);
    }
    out
}

/// XDG-backed atomic settings store (`~/.config/samt/settings.json`).
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn xdg_config_dir() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("samt");
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home).join(".config").join("samt")
    }

    pub fn xdg_data_dir() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("samt");
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("samt")
    }

    pub fn default_path() -> PathBuf {
        Self::xdg_config_dir().join("settings.json")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_or_default(&self) -> AppSettings {
        match fs::read_to_string(&self.path) {
            Ok(raw) => SettingsJson::deserialize(&raw).unwrap_or_else(|err| {
                eprintln!(
                    "samt-core: failed to parse {} ({err}); using defaults",
                    self.path.display()
                );
                SettingsJson::create_default()
            }),
            Err(_) => SettingsJson::create_default(),
        }
    }

    /// Writes the settings. A file that cannot be read in full is copied
    /// first, and stays as it is when that copy cannot be made.
    pub fn save(&self, settings: &AppSettings) -> Result<(), StorageError> {
        self.keep_unreadable()?;
        let normalized = SettingsJson::normalize(settings.clone());
        let json = SettingsJson::serialize(&normalized)?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    /// Copies a file that cannot be read in full to a new
    /// `settings.unreadable-<UTC time>.json` beside it.
    fn keep_unreadable(&self) -> io::Result<()> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        if std::str::from_utf8(&bytes).is_ok_and(SettingsJson::reads_completely) {
            return Ok(());
        }
        let stamp = DateTime::<Utc>::from(SystemTime::now()).format("%Y%m%d-%H%M%SZ");
        let mut number = 1;
        loop {
            let suffix = if number == 1 {
                String::new()
            } else {
                format!("-{number}")
            };
            let copy = self
                .path
                .with_file_name(format!("settings.unreadable-{stamp}{suffix}.json"));
            // `create_new` never replaces an earlier copy.
            match fs::File::options().write(true).create_new(true).open(&copy) {
                Ok(mut file) => {
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                    eprintln!(
                        "samt-core: kept the old settings file as {}",
                        copy.display()
                    );
                    return Ok(());
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(err) => return Err(err),
            }
        }
    }
}
