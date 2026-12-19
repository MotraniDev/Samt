use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{NaiveTime, TimeDelta};
use thiserror::Error;

use crate::domain::{
    AppSettings, AsrMadhab, AudioProfile, AudioSource, BuiltInSoundIds, CalculationMethods,
    LocationProfile, NotificationChannel, NotificationEventKind, NotificationRule, OverlayEdge,
    OverlayProfile, PrayerEvent, UserSoundEntry,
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
            window_opacity: 1.0,
            setup_wizard_completed: false,
            hijri_day_offset: 0,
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

    pub fn normalize(mut settings: AppSettings) -> AppSettings {
        let locations: Vec<LocationProfile> = if settings.locations.is_empty() {
            Self::create_default().locations
        } else {
            settings.locations.into_iter().map(normalize_location).collect()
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

        // Normalize well-known extra Windows Phase 8/9 fields if present while preserving all others verbatim.
        normalize_extra_fields(&mut settings.extra);

        let rules = if settings.notification_rules.is_empty() {
            Self::create_default_notification_rules()
        } else {
            upgrade_legacy_default_rules(settings.notification_rules)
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
            window_opacity: settings.window_opacity.clamp(0.30, 1.0),
            setup_wizard_completed: settings.setup_wizard_completed,
            hijri_day_offset: HijriConverter::clamp_day_offset(settings.hijri_day_offset),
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

fn normalize_audio(audio: AudioProfile) -> AudioProfile {
    let missing_sound = audio
        .sound_id
        .as_deref()
        .is_none_or(|s| s.trim().is_empty());
    let missing_file = audio
        .file_path
        .as_deref()
        .is_none_or(|s| s.trim().is_empty());
    if matches!(audio.source, AudioSource::WindowsDefault | AudioSource::Bundled)
        && missing_sound
        && missing_file
    {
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

fn normalize_extra_fields(extra: &mut BTreeMap<String, serde_json::Value>) {
    // Clock time normalization if present in Windows Phase 8/9 fields.
    for (key, fallback) in [
        ("adhkarMorningTime", "06:00"),
        ("adhkarEveningTime", "17:00"),
        ("adhkarSleepTime", "22:00"),
        ("specialDayReminderTime", "09:00"),
    ] {
        if let Some(val) = extra.get_mut(key) {
            let norm = SettingsJson::normalize_clock_time(val.as_str(), fallback);
            *val = serde_json::Value::String(norm);
        }
    }
    if let Some(val) = extra.get_mut("adhkarAfterPrayerDelayMinutes")
        && let Some(n) = val.as_i64()
    {
        *val = serde_json::Value::from(n.clamp(0, 180));
    }
    if let Some(val) = extra.get_mut("calendarCountryOverride") {
        match val.as_str().map(str::trim) {
            Some(s) if !s.is_empty() => *val = serde_json::Value::String(s.to_ascii_uppercase()),
            _ => {
                extra.remove("calendarCountryOverride");
            }
        }
    }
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
        PathBuf::from(home).join(".local").join("share").join("samt")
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

    pub fn save(&self, settings: &AppSettings) -> Result<(), StorageError> {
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
}
