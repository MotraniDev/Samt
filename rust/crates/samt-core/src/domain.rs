use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// Stable keys for astronomical and user-facing timeline events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PrayerEvent {
    Fajr = 0,
    Sunrise = 1,
    Dhuhr = 2,
    Asr = 3,
    Maghrib = 4,
    Isha = 5,
    Imsak = 6,
    Midnight = 7,
    Jumuah = 8,
}

impl PrayerEvent {
    pub const ALL: [PrayerEvent; 9] = [
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        PrayerEvent::Dhuhr,
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
        PrayerEvent::Imsak,
        PrayerEvent::Midnight,
        PrayerEvent::Jumuah,
    ];

    pub const CORE_DISPLAY_ORDER: [PrayerEvent; 8] = [
        PrayerEvent::Imsak,
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        PrayerEvent::Dhuhr,
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
        PrayerEvent::Midnight,
    ];

    pub const NOTIFIABLE_PRAYERS: [PrayerEvent; 6] = [
        PrayerEvent::Fajr,
        PrayerEvent::Dhuhr,
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
        PrayerEvent::Jumuah,
    ];

    pub const FIVE_DAILY: [PrayerEvent; 5] = [
        PrayerEvent::Fajr,
        PrayerEvent::Dhuhr,
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PrayerEvent::Fajr => "Fajr",
            PrayerEvent::Sunrise => "Sunrise",
            PrayerEvent::Dhuhr => "Dhuhr",
            PrayerEvent::Asr => "Asr",
            PrayerEvent::Maghrib => "Maghrib",
            PrayerEvent::Isha => "Isha",
            PrayerEvent::Imsak => "Imsak",
            PrayerEvent::Midnight => "Midnight",
            PrayerEvent::Jumuah => "Jumuah",
        }
    }

    pub fn parse_ignore_case(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fajr" => Some(PrayerEvent::Fajr),
            "sunrise" => Some(PrayerEvent::Sunrise),
            "dhuhr" => Some(PrayerEvent::Dhuhr),
            "asr" => Some(PrayerEvent::Asr),
            "maghrib" => Some(PrayerEvent::Maghrib),
            "isha" => Some(PrayerEvent::Isha),
            "imsak" => Some(PrayerEvent::Imsak),
            "midnight" => Some(PrayerEvent::Midnight),
            "jumuah" => Some(PrayerEvent::Jumuah),
            _ => None,
        }
    }
}

impl fmt::Display for PrayerEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PrayerEvent {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_ignore_case(s).ok_or(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AsrMadhab {
    #[default]
    Standard = 0,
    Hanafi = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighLatitudeRule {
    None = 0,
    MiddleOfTheNight = 1,
    OneSeventhOfTheNight = 2,
    #[default]
    AngleBased = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundMode {
    #[default]
    NearestMinute = 0,
    FloorMinute = 1,
    CeilMinute = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TwilightKind {
    #[default]
    Sunset = 0,
    Angle = 1,
    MinutesAfter = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TwilightRule {
    pub kind: TwilightKind,
    #[serde(default)]
    pub angle_degrees: f64,
    #[serde(default)]
    pub minutes_after: i32,
}

impl TwilightRule {
    pub const fn sunset() -> Self {
        Self {
            kind: TwilightKind::Sunset,
            angle_degrees: 0.0,
            minutes_after: 0,
        }
    }

    pub const fn angle(degrees: f64) -> Self {
        Self {
            kind: TwilightKind::Angle,
            angle_degrees: degrees,
            minutes_after: 0,
        }
    }

    pub const fn minutes_after(minutes: i32) -> Self {
        Self {
            kind: TwilightKind::MinutesAfter,
            angle_degrees: 0.0,
            minutes_after: minutes,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FridayTimeMode {
    #[default]
    FollowDhuhr = 0,
    FixedTime = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocationSource {
    #[default]
    Manual = 0,
    Gps = 1,
    CitySeed = 2,
    PlaceSearch = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NotificationEventKind {
    BeforePrayer = 0,
    PrayerStart = 1,
    Dhikr = 2,
    Friday = 3,
}

/// Windows-compatible `[Flags]` channel bitmask (`WindowsToast`, `Overlay`, `Audio`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotificationChannel(pub u8);

impl NotificationChannel {
    pub const NONE: Self = Self(0);
    pub const WINDOWS_TOAST: Self = Self(1);
    pub const OVERLAY: Self = Self(2);
    pub const AUDIO: Self = Self(4);
    pub const ALL: Self = Self(Self::WINDOWS_TOAST.0 | Self::OVERLAY.0 | Self::AUDIO.0);

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn remove(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn to_dotnet_string(self) -> String {
        let bits = self.0 & Self::ALL.0;
        if bits == 0 {
            return "None".to_string();
        }
        if bits == Self::ALL.0 {
            return "All".to_string();
        }
        let mut parts = Vec::with_capacity(3);
        if (bits & Self::WINDOWS_TOAST.0) != 0 {
            parts.push("WindowsToast");
        }
        if (bits & Self::OVERLAY.0) != 0 {
            parts.push("Overlay");
        }
        if (bits & Self::AUDIO.0) != 0 {
            parts.push("Audio");
        }
        parts.join(", ")
    }

    pub fn parse_dotnet_string(s: &str) -> Result<Self, String> {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            return Ok(Self::NONE);
        }
        if trimmed.eq_ignore_ascii_case("all") {
            return Ok(Self::ALL);
        }
        if let Ok(n) = trimmed.parse::<u8>() {
            return Ok(Self(n & Self::ALL.0));
        }
        let mut mask = 0u8;
        for part in trimmed.split(',') {
            match part.trim().to_ascii_lowercase().as_str() {
                "none" | "" => {}
                "windowstoast" | "desktopnotification" | "toast" => {
                    mask |= Self::WINDOWS_TOAST.0;
                }
                "overlay" => mask |= Self::OVERLAY.0,
                "audio" => mask |= Self::AUDIO.0,
                "all" => mask |= Self::ALL.0,
                other => {
                    return Err(format!("unknown NotificationChannel flag: {other}"));
                }
            }
        }
        Ok(Self(mask))
    }
}

impl Default for NotificationChannel {
    fn default() -> Self {
        Self::ALL
    }
}

impl Serialize for NotificationChannel {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_dotnet_string())
    }
}

impl<'de> Deserialize<'de> for NotificationChannel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ChannelVisitor;
        impl<'de> Visitor<'de> for ChannelVisitor {
            type Value = NotificationChannel;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a NotificationChannel flag string or integer bitmask")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                NotificationChannel::parse_dotnet_string(v).map_err(E::custom)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(NotificationChannel((v as u8) & NotificationChannel::ALL.0))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(NotificationChannel((v as u8) & NotificationChannel::ALL.0))
            }
        }
        deserializer.deserialize_any(ChannelVisitor)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioSource {
    Silent = 0,
    #[default]
    WindowsDefault = 1,
    Bundled = 2,
    LocalFile = 3,
    Library = 4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayEdge {
    #[default]
    Top = 0,
    Bottom = 1,
    Left = 2,
    Right = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundCatalogRole {
    #[default]
    Any = 0,
    Adhan = 1,
    PreAlert = 2,
}

pub struct BuiltInSoundIds;

impl BuiltInSoundIds {
    pub const SOFT_TONE: &'static str = "soft-tone";
    pub const ADHAN_ABDUL_BASIT: &'static str = "adhan-abdul-basit";
    pub const ADHAN_ABDUL_GHAFFAR: &'static str = "adhan-abdul-ghaffar";
    pub const ADHAN_ABDUL_HAKAM: &'static str = "adhan-abdul-hakam";
    pub const ADHAN_ALAQSA: &'static str = "adhan-alaqsa";
    pub const ADHAN_EGYPT: &'static str = "adhan-egypt";
    pub const TAKBIR: &'static str = "phrase-takbir";
    pub const HAYYA_ALA_SALAH: &'static str = "phrase-hayya-alas-salah";
    pub const SILENT: &'static str = "silent";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundCatalogItem {
    pub id: &'static str,
    pub display_name_ar: &'static str,
    pub display_name_en: &'static str,
    pub relative_file_name: Option<&'static str>,
    pub is_built_in: bool,
    pub is_silent: bool,
    pub role: SoundCatalogRole,
}

impl SoundCatalogItem {
    pub fn built_in_catalog() -> &'static [SoundCatalogItem] {
        &[
            SoundCatalogItem {
                id: BuiltInSoundIds::SILENT,
                display_name_ar: "صامت",
                display_name_en: "Silent",
                relative_file_name: None,
                is_built_in: true,
                is_silent: true,
                role: SoundCatalogRole::Any,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::SOFT_TONE,
                display_name_ar: "نغمة ناعمة",
                display_name_en: "Soft alert tone",
                relative_file_name: None,
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::PreAlert,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::TAKBIR,
                display_name_ar: "تكبير",
                display_name_en: "Takbir",
                relative_file_name: Some("phrase-takbir.wav"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::PreAlert,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::HAYYA_ALA_SALAH,
                display_name_ar: "حي على الصلاة",
                display_name_en: "Hayya 'ala as-salah",
                relative_file_name: Some("Haya-ALA-SALAT.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::PreAlert,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::ADHAN_ALAQSA,
                display_name_ar: "أذان الأقصى",
                display_name_en: "Adhan Al-Aqsa",
                relative_file_name: Some("adhan-alaqsa.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::Adhan,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::ADHAN_EGYPT,
                display_name_ar: "أذان مصر",
                display_name_en: "Adhan Egypt",
                relative_file_name: Some("adhan-egypt.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::Adhan,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::ADHAN_ABDUL_BASIT,
                display_name_ar: "عبد الباسط",
                display_name_en: "Abdul Basit",
                relative_file_name: Some("adhan-abdul-basit.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::Adhan,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::ADHAN_ABDUL_GHAFFAR,
                display_name_ar: "عبد الغفار",
                display_name_en: "Abdul Ghaffar",
                relative_file_name: Some("adhan-abdul-ghaffar.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::Adhan,
            },
            SoundCatalogItem {
                id: BuiltInSoundIds::ADHAN_ABDUL_HAKAM,
                display_name_ar: "عبد الحكم",
                display_name_en: "Abdul Hakam",
                relative_file_name: Some("adhan-abdul-hakam.mp3"),
                is_built_in: true,
                is_silent: false,
                role: SoundCatalogRole::Adhan,
            },
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSoundEntry {
    pub id: String,
    pub display_name: String,
    pub file_path: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Serde helpers for .NET `TimeSpan` (`"HH:MM:SS"` or `"HH:MM:SS.fffffff"`).
pub mod dotnet_timespan {
    use super::*;

    pub fn format(td: TimeDelta) -> String {
        let neg = td < TimeDelta::zero();
        let abs = if neg { -td } else { td };
        let total_secs = abs.num_seconds();
        let nanos = (abs - TimeDelta::seconds(total_secs))
            .num_nanoseconds()
            .unwrap_or(0);
        let ticks_100ns = nanos / 100;
        let days = total_secs / 86_400;
        let hours = (total_secs % 86_400) / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        let sign = if neg { "-" } else { "" };
        if days > 0 {
            if ticks_100ns > 0 {
                format!("{sign}{days}.{hours:02}:{minutes:02}:{seconds:02}.{ticks_100ns:07}")
            } else {
                format!("{sign}{days}.{hours:02}:{minutes:02}:{seconds:02}")
            }
        } else if ticks_100ns > 0 {
            format!("{sign}{hours:02}:{minutes:02}:{seconds:02}.{ticks_100ns:07}")
        } else {
            format!("{sign}{hours:02}:{minutes:02}:{seconds:02}")
        }
    }

    pub fn parse(s: &str) -> Result<TimeDelta, String> {
        let trimmed = s.trim();
        let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
            (true, r)
        } else {
            (false, trimmed)
        };
        let (day_part, hms_part) = if let Some((left, right)) = rest.split_once('.') {
            if right.contains(':') {
                (left.parse::<i64>().map_err(|e| e.to_string())?, right)
            } else {
                (0, rest)
            }
        } else {
            (0, rest)
        };
        let (hms, frac) = if let Some((a, b)) = hms_part.split_once('.') {
            (a, b)
        } else {
            (hms_part, "")
        };
        let mut iter = hms.split(':');
        let h: i64 = iter
            .next()
            .ok_or("missing hours")?
            .parse()
            .map_err(|_| format!("invalid timespan: {s}"))?;
        let m: i64 = iter
            .next()
            .ok_or("missing minutes")?
            .parse()
            .map_err(|_| format!("invalid timespan: {s}"))?;
        let sec: i64 = iter
            .next()
            .ok_or("missing seconds")?
            .parse()
            .map_err(|_| format!("invalid timespan: {s}"))?;
        let nanos = if frac.is_empty() {
            0i64
        } else {
            let mut buf = frac.chars().take(9).collect::<String>();
            while buf.len() < 9 {
                buf.push('0');
            }
            buf.parse::<i64>()
                .map_err(|_| format!("invalid fractional seconds: {s}"))?
        };
        let total = TimeDelta::days(day_part)
            + TimeDelta::hours(h)
            + TimeDelta::minutes(m)
            + TimeDelta::seconds(sec)
            + TimeDelta::nanoseconds(nanos);
        Ok(if neg { -total } else { total })
    }

    pub fn serialize<S: Serializer>(td: &TimeDelta, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format(*td))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TimeDelta, D::Error> {
        let s = String::deserialize(deserializer)?;
        parse(&s).map_err(de::Error::custom)
    }
}

/// Serde helpers for .NET `TimeOnly?` (`"HH:mm:ss"`).
pub mod dotnet_timeonly_opt {
    use super::*;

    pub fn serialize<S: Serializer>(
        val: &Option<NaiveTime>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match val {
            Some(t) => serializer.serialize_str(&t.format("%H:%M:%S").to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<NaiveTime>, D::Error> {
        let opt = Option::<String>::deserialize(deserializer)?;
        match opt {
            None => Ok(None),
            Some(s) if s.trim().is_empty() => Ok(None),
            Some(s) => {
                let t = NaiveTime::parse_from_str(s.trim(), "%H:%M:%S")
                    .or_else(|_| NaiveTime::parse_from_str(s.trim(), "%H:%M"))
                    .map_err(de::Error::custom)?;
                Ok(Some(t))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioProfile {
    #[serde(default = "default_audio_source")]
    pub source: AudioSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound_id: Option<String>,
    #[serde(rename = "loop", default)]
    pub loop_audio: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn default_audio_source() -> AudioSource {
    AudioSource::WindowsDefault
}

impl Default for AudioProfile {
    fn default() -> Self {
        Self {
            source: AudioSource::WindowsDefault,
            file_path: None,
            sound_id: None,
            loop_audio: false,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayProfile {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub entry_edge: OverlayEdge,
    #[serde(default = "default_anim_duration", with = "dotnet_timespan")]
    pub animation_duration: TimeDelta,
    #[serde(default = "default_post_audio_hold", with = "dotnet_timespan")]
    pub post_audio_hold: TimeDelta,
    #[serde(default = "default_overlay_opacity")]
    pub opacity: f64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn default_true() -> bool {
    true
}

fn default_anim_duration() -> TimeDelta {
    TimeDelta::milliseconds(280)
}

fn default_post_audio_hold() -> TimeDelta {
    TimeDelta::seconds(5)
}

fn default_overlay_opacity() -> f64 {
    0.94
}

impl Default for OverlayProfile {
    fn default() -> Self {
        Self {
            enabled: true,
            entry_edge: OverlayEdge::Top,
            animation_duration: default_anim_duration(),
            post_audio_hold: default_post_audio_hold(),
            opacity: default_overlay_opacity(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRule {
    pub id: Uuid,
    pub kind: NotificationEventKind,
    #[serde(default)]
    pub target_prayers: Vec<PrayerEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_minutes: Option<i32>,
    #[serde(default)]
    pub channels: NotificationChannel,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<OverlayProfile>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationProfile {
    pub id: Uuid,
    pub display_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub time_zone_id: String,
    #[serde(default)]
    pub source: LocationSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    #[serde(default)]
    pub friday_time_mode: FridayTimeMode,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "dotnet_timeonly_opt"
    )]
    pub fixed_friday_local_time: Option<NaiveTime>,
    #[serde(default = "default_true")]
    pub suppress_dhuhr_notifications_on_friday: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude_meters: Option<f64>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalculationProfile {
    pub id: String,
    pub display_name: String,
    pub fajr_angle_degrees: f64,
    pub maghrib: TwilightRule,
    pub isha: TwilightRule,
    pub asr_madhab: AsrMadhab,
    pub high_latitude_rule: HighLatitudeRule,
    pub round_mode: RoundMode,
    pub altitude_meters: Option<f64>,
    pub imsak_offset_minutes: i32,
    pub minute_adjustments: BTreeMap<PrayerEvent, i32>,
}

impl CalculationProfile {
    pub fn get_adjustment(&self, event: PrayerEvent) -> i32 {
        self.minute_adjustments.get(&event).copied().unwrap_or(0)
    }

    pub fn with_asr(mut self, madhab: AsrMadhab) -> Self {
        self.asr_madhab = madhab;
        self
    }

    pub fn with_high_latitude(mut self, rule: HighLatitudeRule) -> Self {
        self.high_latitude_rule = rule;
        self
    }

    pub fn with_adjustments(mut self, adjustments: BTreeMap<PrayerEvent, i32>) -> Self {
        self.minute_adjustments = adjustments;
        self
    }

    /// Adds minutes on top of the method's own adjustments.
    pub fn adjusted(mut self, extra: impl IntoIterator<Item = (PrayerEvent, i32)>) -> Self {
        for (event, minutes) in extra {
            *self.minute_adjustments.entry(event).or_insert(0) += minutes;
        }
        self
    }
}

pub struct CalculationMethods;

impl CalculationMethods {
    pub const ALGERIA_ID: &'static str = "algeria";
    pub const MWL_ID: &'static str = "mwl";
    pub const ISNA_ID: &'static str = "isna";
    pub const EGYPT_ID: &'static str = "egypt";
    pub const UMM_AL_QURA_ID: &'static str = "umm_al_qura";
    pub const KARACHI_ID: &'static str = "karachi";
    pub const CUSTOM_ID: &'static str = "custom";

    /// The Ministry of Religious Affairs timetable: 18°/17°, rounded up to the
    /// next minute, with Maghrib 4 minutes after sunset so it is never early.
    pub fn algeria() -> CalculationProfile {
        let mut p = Self::preset(
            Self::ALGERIA_ID,
            "Algeria (18°/17°)",
            18.0,
            TwilightRule::sunset(),
            TwilightRule::angle(17.0),
        );
        p.round_mode = RoundMode::CeilMinute;
        p.minute_adjustments.insert(PrayerEvent::Maghrib, 4);
        p
    }

    pub fn muslim_world_league() -> CalculationProfile {
        Self::angles(Self::MWL_ID, "Muslim World League", 18.0, 17.0)
    }

    pub fn isna() -> CalculationProfile {
        Self::angles(Self::ISNA_ID, "ISNA", 15.0, 15.0)
    }

    pub fn egypt() -> CalculationProfile {
        Self::angles(Self::EGYPT_ID, "Egyptian General Authority", 19.5, 17.5)
    }

    /// Isha is 90 minutes after Maghrib, 120 in Ramadan (see the prayer engine).
    pub fn umm_al_qura() -> CalculationProfile {
        Self::preset(
            Self::UMM_AL_QURA_ID,
            "Umm al-Qura",
            18.5,
            TwilightRule::sunset(),
            TwilightRule::minutes_after(90),
        )
    }

    pub fn karachi() -> CalculationProfile {
        Self::angles(
            Self::KARACHI_ID,
            "University of Islamic Sciences, Karachi",
            18.0,
            18.0,
        )
    }

    /// Every preset, Algeria first. Parameters follow the published method list
    /// at api.aladhan.com/v1/methods (read 2026-12-23). The Moonsighting
    /// Committee method needs seasonal formulas and is not offered.
    pub fn all_presets() -> Vec<CalculationProfile> {
        use PrayerEvent::{Asr, Dhuhr, Maghrib, Sunrise};
        let sunset = TwilightRule::sunset;
        let angle = TwilightRule::angle;
        let after = TwilightRule::minutes_after;
        vec![
            Self::algeria(),
            Self::muslim_world_league(),
            Self::isna(),
            Self::egypt(),
            Self::umm_al_qura(),
            Self::karachi(),
            Self::angles("tunisia", "Tunisia", 18.0, 18.0),
            Self::angles("morocco", "Morocco", 19.0, 17.0).adjusted([(Dhuhr, 5), (Maghrib, 5)]),
            Self::preset("jordan", "Jordan", 18.0, after(5), angle(18.0)),
            Self::angles("kuwait", "Kuwait", 18.0, 17.5),
            Self::preset("qatar", "Qatar", 18.0, sunset(), after(90)),
            Self::angles("dubai", "Dubai", 18.2, 18.2).adjusted([(Dhuhr, 3), (Maghrib, 3)]),
            Self::preset("gulf", "Gulf Region", 19.5, sunset(), after(90)),
            Self::angles("turkey", "Turkey (Diyanet)", 18.0, 17.0).adjusted([
                (Sunrise, -7),
                (Dhuhr, 5),
                (Asr, 4),
                (Maghrib, 7),
            ]),
            Self::angles("france", "France (UOIF 12°)", 12.0, 12.0),
            Self::angles("russia", "Russia", 16.0, 15.0),
            // Isha is 77 minutes after a Maghrib that is 3 after sunset.
            Self::preset("portugal", "Portugal (Lisbon)", 18.0, after(3), after(80))
                .adjusted([(Dhuhr, 5)]),
            Self::angles("singapore", "Singapore (MUIS)", 20.0, 18.0),
            Self::angles("jakim", "Malaysia (JAKIM)", 20.0, 18.0),
            Self::angles("kemenag", "Indonesia (Kemenag)", 20.0, 18.0),
            Self::preset("tehran", "Tehran", 17.7, angle(4.5), angle(14.0)),
            Self::preset("jafari", "Jafari (Qum)", 16.0, angle(4.0), angle(14.0)),
        ]
    }

    fn angles(id: &str, name: &str, fajr: f64, isha: f64) -> CalculationProfile {
        Self::preset(
            id,
            name,
            fajr,
            TwilightRule::sunset(),
            TwilightRule::angle(isha),
        )
    }

    fn preset(
        id: &str,
        name: &str,
        fajr_angle_degrees: f64,
        maghrib: TwilightRule,
        isha: TwilightRule,
    ) -> CalculationProfile {
        CalculationProfile {
            id: id.into(),
            display_name: name.into(),
            fajr_angle_degrees,
            maghrib,
            isha,
            asr_madhab: AsrMadhab::Standard,
            high_latitude_rule: HighLatitudeRule::AngleBased,
            round_mode: RoundMode::NearestMinute,
            altitude_meters: None,
            imsak_offset_minutes: 10,
            minute_adjustments: BTreeMap::new(),
        }
    }

    pub fn get_by_id(id: &str) -> CalculationProfile {
        Self::all_presets()
            .into_iter()
            .find(|p| p.id.eq_ignore_ascii_case(id))
            .unwrap_or_else(Self::algeria)
    }

    pub fn custom(
        fajr_angle: f64,
        maghrib: TwilightRule,
        isha: TwilightRule,
        asr: AsrMadhab,
        high_latitude: HighLatitudeRule,
        adjustments: BTreeMap<PrayerEvent, i32>,
        imsak_offset_minutes: i32,
    ) -> CalculationProfile {
        CalculationProfile {
            id: Self::CUSTOM_ID.into(),
            display_name: "Custom".into(),
            fajr_angle_degrees: fajr_angle,
            maghrib,
            isha,
            asr_madhab: asr,
            high_latitude_rule: high_latitude,
            round_mode: RoundMode::NearestMinute,
            altitude_meters: None,
            imsak_offset_minutes,
            minute_adjustments: adjustments,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrayerSchedule {
    pub date: NaiveDate,
    pub location_id: Uuid,
    pub calculation_profile_id: String,
    pub time_zone_id: String,
    pub times: BTreeMap<PrayerEvent, DateTime<FixedOffset>>,
    pub raw_times: BTreeMap<PrayerEvent, DateTime<FixedOffset>>,
}

impl PrayerSchedule {
    pub fn get(&self, event: PrayerEvent) -> Option<DateTime<FixedOffset>> {
        self.times.get(&event).copied()
    }
    pub fn fajr(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Fajr]
    }
    pub fn sunrise(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Sunrise]
    }
    pub fn dhuhr(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Dhuhr]
    }
    pub fn asr(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Asr]
    }
    pub fn maghrib(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Maghrib]
    }
    pub fn isha(&self) -> DateTime<FixedOffset> {
        self.times[&PrayerEvent::Isha]
    }
    pub fn imsak(&self) -> Option<DateTime<FixedOffset>> {
        self.get(PrayerEvent::Imsak)
    }
    pub fn midnight(&self) -> Option<DateTime<FixedOffset>> {
        self.get(PrayerEvent::Midnight)
    }
    pub fn jumuah(&self) -> Option<DateTime<FixedOffset>> {
        self.get(PrayerEvent::Jumuah)
    }
}

/// Which calendar system is primary on the Calendar page grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalendarPrimaryMode {
    #[default]
    Hijri = 0,
    Gregorian = 1,
}

/// How calendar / user day reminders are delivered (not prayer adhan channels).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CalendarReminderDelivery(u8);

impl CalendarReminderDelivery {
    pub const NONE: Self = Self(0);
    pub const WINDOWS_NOTIFICATION: Self = Self(1);
    pub const SOUND: Self = Self(2);
    pub const SILENT_WINDOW: Self = Self(4);
    pub const ALL_KNOWN: Self = Self(7);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn from_bits_truncate(bits: u8) -> Self {
        Self(bits & Self::ALL_KNOWN.0)
    }

    pub fn to_dotnet_string(self) -> String {
        let m = self.0 & Self::ALL_KNOWN.0;
        if m == 0 {
            return "None".into();
        }
        let mut parts = Vec::new();
        if m & Self::WINDOWS_NOTIFICATION.0 != 0 {
            parts.push("WindowsNotification");
        }
        if m & Self::SOUND.0 != 0 {
            parts.push("Sound");
        }
        if m & Self::SILENT_WINDOW.0 != 0 {
            parts.push("SilentWindow");
        }
        parts.join(", ")
    }

    pub fn parse_dotnet_string(s: &str) -> Result<Self, String> {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            return Ok(Self::NONE);
        }
        if let Ok(n) = trimmed.parse::<u8>() {
            return Ok(Self(n & Self::ALL_KNOWN.0));
        }
        let mut mask = 0u8;
        for part in trimmed.split(',') {
            match part.trim().to_ascii_lowercase().as_str() {
                "none" | "" => {}
                "windowsnotification" | "windowstoast" | "desktopnotification" | "toast" => {
                    mask |= Self::WINDOWS_NOTIFICATION.0;
                }
                "sound" => mask |= Self::SOUND.0,
                "silentwindow" => mask |= Self::SILENT_WINDOW.0,
                other => {
                    return Err(format!("unknown CalendarReminderDelivery flag: {other}"));
                }
            }
        }
        Ok(Self(mask))
    }
}

impl Default for CalendarReminderDelivery {
    fn default() -> Self {
        Self::WINDOWS_NOTIFICATION
    }
}

impl Serialize for CalendarReminderDelivery {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_dotnet_string())
    }
}

impl<'de> Deserialize<'de> for CalendarReminderDelivery {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DeliveryVisitor;
        impl<'de> Visitor<'de> for DeliveryVisitor {
            type Value = CalendarReminderDelivery;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a CalendarReminderDelivery flag string or integer bitmask")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                CalendarReminderDelivery::parse_dotnet_string(v).map_err(E::custom)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(CalendarReminderDelivery::from_bits_truncate(v as u8))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(CalendarReminderDelivery::from_bits_truncate(v as u8))
            }
        }
        deserializer.deserialize_any(DeliveryVisitor)
    }
}

/// User-authored one-shot or repeating reminder on a civil calendar day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserCalendarReminder {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub civil_date: NaiveDate,
    #[serde(default = "default_nine_am")]
    pub time: String,
    #[serde(default = "default_one")]
    pub repeat_count: i32,
    #[serde(default = "default_five")]
    pub interval_minutes: i32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_event_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_updated_utc: Option<DateTime<FixedOffset>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_utc: Option<DateTime<FixedOffset>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// A reminder that cannot be read is left out instead of failing the whole file.
/// `SettingsStore::save` keeps a copy of such a file before replacing it.
fn readable_reminders<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<UserCalendarReminder>, D::Error> {
    let items = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(items
        .into_iter()
        .filter_map(|item| {
            serde_json::from_value(item)
                .map_err(|err| eprintln!("samt-core: left out a calendar reminder ({err})"))
                .ok()
        })
        .collect())
}

/// Persisted `settings.json` sharing wire schema with Windows `Samt.Core`.
/// Still-unported Windows fields (e.g. `googleCalendarLink`, `calendarSyncTombstones`)
/// are preserved losslessly in `extra`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_schema_version")]
    pub schema_version: i32,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_location_id: Option<Uuid>,
    #[serde(default = "default_calc_profile")]
    pub active_calculation_profile_id: String,
    #[serde(default)]
    pub asr_madhab: AsrMadhab,
    #[serde(default = "default_true")]
    pub auto_start_enabled: bool,
    #[serde(default = "default_true")]
    pub show_missed_alert_on_resume: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub adhkar_reminders_enabled: bool,
    #[serde(default = "default_true")]
    pub adhkar_morning_enabled: bool,
    #[serde(default = "default_true")]
    pub adhkar_evening_enabled: bool,
    #[serde(default = "default_true")]
    pub adhkar_after_prayer_enabled: bool,
    #[serde(default = "default_true")]
    pub adhkar_sleep_enabled: bool,
    #[serde(default = "default_six_am")]
    pub adhkar_morning_time: String,
    #[serde(default = "default_five_pm")]
    pub adhkar_evening_time: String,
    #[serde(default = "default_ten_pm")]
    pub adhkar_sleep_time: String,
    #[serde(default)]
    pub adhkar_after_prayer_delay_minutes: i32,
    #[serde(default = "default_true")]
    pub adhkar_auto_advance_enabled: bool,
    #[serde(default = "default_window_opacity")]
    pub window_opacity: f64,
    #[serde(default = "default_true")]
    pub setup_wizard_completed: bool,
    #[serde(default)]
    pub hijri_day_offset: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar_country_override: Option<String>,
    #[serde(default)]
    pub special_day_reminders_enabled: bool,
    #[serde(default)]
    pub special_day_islamic_set_enabled: bool,
    #[serde(default)]
    pub special_day_country_set_enabled: bool,
    #[serde(default = "default_nine_am")]
    pub special_day_reminder_time: String,
    #[serde(default)]
    pub special_day_muted_ids: Vec<String>,
    #[serde(default)]
    pub calendar_primary_mode: CalendarPrimaryMode,
    #[serde(default)]
    pub calendar_reminder_delivery: CalendarReminderDelivery,
    #[serde(default, deserialize_with = "readable_reminders")]
    pub user_calendar_reminders: Vec<UserCalendarReminder>,
    #[serde(default)]
    pub locations: Vec<LocationProfile>,
    #[serde(default)]
    pub notification_rules: Vec<NotificationRule>,
    #[serde(default)]
    pub default_audio: AudioProfile,
    #[serde(default)]
    pub default_overlay: OverlayProfile,
    #[serde(default = "default_adhan_sound")]
    pub adhan_sound_id: String,
    #[serde(default = "default_pre_alert_sound")]
    pub pre_alert_sound_id: String,
    #[serde(default)]
    pub user_sounds: Vec<UserSoundEntry>,
    #[serde(default)]
    pub minute_adjustments: BTreeMap<String, i32>,
    /// Lossless preservation of remaining Windows fields (`googleCalendarLink`,
    /// `calendarSyncTombstones`, etc.).
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl AppSettings {
    pub const CURRENT_SCHEMA_VERSION: i32 = 1;

    pub fn get_active_location(&self) -> Option<&LocationProfile> {
        if self.locations.is_empty() {
            return None;
        }
        if let Some(id) = self.active_location_id
            && let Some(found) = self.locations.iter().find(|l| l.id == id)
        {
            return Some(found);
        }
        self.locations.first()
    }

    pub fn get_active_calculation_profile(&self) -> CalculationProfile {
        let base = CalculationMethods::get_by_id(&self.active_calculation_profile_id)
            .with_asr(self.asr_madhab);
        base.adjusted(Self::to_prayer_adjustments(&self.minute_adjustments))
    }

    pub fn get_minute_adjustment(&self, prayer: PrayerEvent) -> i32 {
        let target = prayer.as_str();
        self.minute_adjustments
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(target))
            .map(|(_, v)| *v)
            .unwrap_or(0)
    }

    pub fn to_prayer_adjustments(source: &BTreeMap<String, i32>) -> BTreeMap<PrayerEvent, i32> {
        let mut result = BTreeMap::new();
        for (k, &m) in source {
            if m == 0 {
                continue;
            }
            if let Some(prayer) = PrayerEvent::parse_ignore_case(k) {
                result.insert(prayer, m);
            }
        }
        result
    }
}

fn default_schema_version() -> i32 {
    AppSettings::CURRENT_SCHEMA_VERSION
}
fn default_language() -> String {
    "ar".into()
}
fn default_theme() -> String {
    "system".into()
}
fn default_calc_profile() -> String {
    CalculationMethods::ALGERIA_ID.into()
}
fn default_window_opacity() -> f64 {
    1.0
}
fn default_adhan_sound() -> String {
    BuiltInSoundIds::ADHAN_ALAQSA.into()
}
fn default_pre_alert_sound() -> String {
    BuiltInSoundIds::TAKBIR.into()
}
fn default_six_am() -> String {
    "06:00".into()
}
fn default_five_pm() -> String {
    "17:00".into()
}
fn default_ten_pm() -> String {
    "22:00".into()
}
fn default_nine_am() -> String {
    "09:00".into()
}
fn default_one() -> i32 {
    1
}
fn default_five() -> i32 {
    5
}
