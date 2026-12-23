//! The location editor: what it shows, what it accepts, and what saving and deleting do.
//! Ported from `Samt.App.ViewModels.LocationsViewModel`.

use std::collections::BTreeMap;

use chrono::NaiveTime;
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::{AppSettings, FridayTimeMode, LocationProfile, LocationSource};
use crate::formatting::LatinDigits;
use crate::locations::KnownLocations;

const DEFAULT_TIME_ZONE: &str = "Africa/Algiers";
const DEFAULT_FRIDAY_TIME: &str = "13:00";

/// The fields of the editor, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationDraft {
    pub name: String,
    pub latitude: String,
    pub longitude: String,
    pub time_zone_id: String,
    pub country_code: String,
    pub friday_mode: FridayTimeMode,
    /// Local `HH:mm`, read only with [`FridayTimeMode::FixedTime`].
    pub fixed_friday_time: String,
    pub suppress_dhuhr_on_friday: bool,
}

/// The empty form of a new location.
impl Default for LocationDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            latitude: String::new(),
            longitude: String::new(),
            time_zone_id: DEFAULT_TIME_ZONE.into(),
            country_code: KnownLocations::ALGERIA_COUNTRY_CODE.into(),
            friday_mode: FridayTimeMode::FollowDhuhr,
            fixed_friday_time: DEFAULT_FRIDAY_TIME.into(),
            suppress_dhuhr_on_friday: true,
        }
    }
}

/// The first field that cannot be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationFormError {
    Name,
    Latitude,
    Longitude,
    TimeZone,
    CountryCode,
    FridayTime,
}

impl LocationDraft {
    /// The form of a saved location.
    pub fn from_profile(profile: &LocationProfile) -> Self {
        Self {
            name: profile.display_name.clone(),
            latitude: format_coordinate(profile.latitude),
            longitude: format_coordinate(profile.longitude),
            time_zone_id: profile.time_zone_id.clone(),
            country_code: profile.country_code.clone().unwrap_or_default(),
            friday_mode: profile.friday_time_mode,
            fixed_friday_time: profile.fixed_friday_local_time.map_or_else(
                || DEFAULT_FRIDAY_TIME.into(),
                |t| t.format("%H:%M").to_string(),
            ),
            suppress_dhuhr_on_friday: profile.suppress_dhuhr_notifications_on_friday,
        }
    }

    /// The location these fields describe. It has no id yet: [`upsert_location`] gives it one.
    pub fn validate(&self) -> Result<LocationProfile, LocationFormError> {
        let latitude = parse_degrees(&self.latitude, 90.0).ok_or(LocationFormError::Latitude)?;
        let longitude =
            parse_degrees(&self.longitude, 180.0).ok_or(LocationFormError::Longitude)?;
        let name = self.name.trim();
        if name.is_empty() {
            return Err(LocationFormError::Name);
        }
        let country = self.country_code.trim().to_ascii_uppercase();
        let country_code = match country.len() {
            0 => None,
            2 if country.bytes().all(|b| b.is_ascii_alphabetic()) => Some(country),
            _ => return Err(LocationFormError::CountryCode),
        };
        let time_zone_id = self.time_zone_id.trim();
        if !is_known_time_zone(time_zone_id, country_code.as_deref()) {
            return Err(LocationFormError::TimeZone);
        }
        let fixed_friday_local_time = match self.friday_mode {
            FridayTimeMode::FollowDhuhr => None,
            FridayTimeMode::FixedTime => {
                Some(parse_clock(&self.fixed_friday_time).ok_or(LocationFormError::FridayTime)?)
            }
        };

        Ok(LocationProfile {
            id: Uuid::nil(),
            display_name: name.into(),
            latitude,
            longitude,
            time_zone_id: time_zone_id.into(),
            source: LocationSource::Manual,
            country_code,
            friday_time_mode: self.friday_mode,
            fixed_friday_local_time,
            suppress_dhuhr_notifications_on_friday: self.suppress_dhuhr_on_friday,
            altitude_meters: None,
            extra: BTreeMap::new(),
        })
    }
}

/// Saves `profile` over the location `editing`, or adds it when there is none, and makes it
/// the active one. Returns its id.
pub fn upsert_location(
    settings: &mut AppSettings,
    editing: Option<Uuid>,
    mut profile: LocationProfile,
) -> Uuid {
    let existing = editing.and_then(|id| settings.locations.iter_mut().find(|l| l.id == id));
    let id = match existing {
        Some(old) => {
            profile.id = old.id;
            profile.altitude_meters = old.altitude_meters;
            profile.extra = std::mem::take(&mut old.extra);
            *old = profile;
            old.id
        }
        None => {
            profile.id = Uuid::new_v4();
            let id = profile.id;
            settings.locations.push(profile);
            id
        }
    };
    settings.active_location_id = Some(id);
    id
}

/// Removes a location unless it is the only one. Deleting the active one activates the first
/// of the others. Returns whether anything was removed.
pub fn delete_location(settings: &mut AppSettings, id: Uuid) -> bool {
    if settings.locations.len() <= 1 || settings.locations.iter().all(|l| l.id != id) {
        return false;
    }
    let was_active = settings.get_active_location().is_some_and(|l| l.id == id);
    settings.locations.retain(|l| l.id != id);
    if was_active {
        settings.active_location_id = settings.locations.first().map(|l| l.id);
    }
    true
}

/// Up to six decimals, without trailing zeros.
fn format_coordinate(value: f64) -> String {
    let fixed = format!("{value:.6}");
    fixed.trim_end_matches('0').trim_end_matches('.').into()
}

/// An Arabic keyboard types its own decimal mark, U+066B.
fn parse_degrees(raw: &str, limit: f64) -> Option<f64> {
    let typed = LatinDigits::ensure_latin(raw).replace('\u{066B}', ".");
    let value: f64 = typed.trim().parse().ok()?;
    (-limit..=limit).contains(&value).then_some(value)
}

/// `H:mm` or `HH:mm`, with optional seconds.
fn parse_clock(raw: &str) -> Option<NaiveTime> {
    let text = LatinDigits::ensure_latin(raw);
    let parts: Vec<&str> = text.trim().split(':').collect();
    let number = |part: &str, shortest: usize| -> Option<u32> {
        let digits =
            (shortest..=2).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| part.parse().ok())?
    };
    let (hour, minute, second) = match parts[..] {
        [h, m] => (number(h, 1)?, number(m, 2)?, 0),
        [h, m, s] => (number(h, 1)?, number(m, 2)?, number(s, 2)?),
        _ => return None,
    };
    NaiveTime::from_hms_opt(hour, minute, second)
}

/// An IANA id, or a Windows id the engine can map. The engine falls back to UTC for anything
/// else, which would show wrong times without a word.
fn is_known_time_zone(id: &str, country_code: Option<&str>) -> bool {
    if id.parse::<Tz>().is_ok() {
        return true;
    }
    let mapped = KnownLocations::to_iana_timezone_id(id, country_code);
    mapped.parse::<Tz>().is_ok()
        && (mapped != "Etc/UTC" || id.eq_ignore_ascii_case("Coordinated Universal Time"))
}
