//! Place search: parsing the OpenStreetMap Nominatim answer, choosing a time zone, pacing
//! requests, and saving a picked place. Ported from `NominatimPlaceSearchService`; the network
//! itself lives in the app.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use chrono_tz::Tz;
use serde_json::Value;
use thiserror::Error;
use tzf_rs::EmbeddedFinder;
use uuid::Uuid;

use crate::domain::{AppSettings, LocationSource};
use crate::formatting::LatinDigits;
use crate::location_form::{LocationDraft, LocationFormError, upsert_location};

/// The service allows one request per second.
pub const MIN_REQUEST_INTERVAL: Duration = Duration::from_millis(1100);
/// The longest short name, in characters, with its ellipsis.
pub const MAX_NAME_CHARS: usize = 80;

const ALGIERS: &str = "Africa/Algiers";
const CASABLANCA: &str = "Africa/Casablanca";
const UTC: &str = "Etc/UTC";

/// Time zone boundaries built into the program (timezone-boundary-builder, ODbL 1.0), read
/// in place from the executable.
static BOUNDARIES: LazyLock<EmbeddedFinder> = LazyLock::new(EmbeddedFinder::new);

/// One place the search found.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceResult {
    /// The full name as the service wrote it.
    pub display_name: String,
    /// The name a saved location gets.
    pub short_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub time_zone_id: String,
    /// Two upper-case letters.
    pub country_code: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("the search answer is not a list of places")]
pub struct PlaceParseError;

/// Reads a `format=jsonv2` answer. Rows without usable coordinates are dropped.
pub fn parse_search_response(
    body: &str,
    system_time_zone: &str,
) -> Result<Vec<PlaceResult>, PlaceParseError> {
    let rows: Vec<Value> = serde_json::from_str(body).map_err(|_| PlaceParseError)?;
    Ok(rows
        .iter()
        .filter_map(|row| place_from_row(row, system_time_zone))
        .collect())
}

fn place_from_row(row: &Value, system_time_zone: &str) -> Option<PlaceResult> {
    let latitude = degrees(&row["lat"], 90.0)?;
    let longitude = degrees(&row["lon"], 180.0)?;
    let name = row["display_name"].as_str().unwrap_or_default().trim();
    let display_name = if name.is_empty() {
        format!("{latitude:.4}, {longitude:.4}")
    } else {
        LatinDigits::ensure_latin(name)
    };
    let country_code = row["address"]["country_code"]
        .as_str()
        .or_else(|| row["country_code"].as_str())
        .map(str::trim)
        .filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase);

    Some(PlaceResult {
        short_name: short_name(&display_name),
        time_zone_id: guess_time_zone(
            country_code.as_deref(),
            latitude,
            longitude,
            system_time_zone,
        ),
        display_name,
        latitude,
        longitude,
        country_code,
    })
}

/// A coordinate within `-limit..=limit`; the service sends it as a string.
fn degrees(value: &Value, limit: f64) -> Option<f64> {
    let degrees = match value {
        Value::String(text) => text.trim().parse().ok()?,
        other => other.as_f64()?,
    };
    (-limit..=limit).contains(&degrees).then_some(degrees)
}

/// The first and last comma parts of a long name, at most [`MAX_NAME_CHARS`] characters.
pub fn short_name(display_name: &str) -> String {
    let parts: Vec<&str> = display_name
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let name = match parts[..] {
        [first, _, .., last] => format!("{first}, {last}"),
        _ => display_name.to_string(),
    };
    if name.chars().count() <= MAX_NAME_CHARS {
        return name;
    }
    let mut cut: String = name.chars().take(MAX_NAME_CHARS - 1).collect();
    cut.push('…');
    cut
}

/// The IANA zone of a found place, as the service does not send one: the zone whose boundary
/// holds it, looked up offline.
pub fn guess_time_zone(
    country_code: Option<&str>,
    latitude: f64,
    longitude: f64,
    system_time_zone: &str,
) -> String {
    let found = BOUNDARIES.get_tz_name(longitude, latitude);
    zone_or_guess(found, country_code, latitude, longitude, system_time_zone).into()
}

/// The zone the boundaries `found`. When they name none, or one the prayer engine cannot read,
/// Algeria and Morocco get theirs, the Algeria box gets Algiers and any other place gets the
/// computer's zone.
fn zone_or_guess<'a>(
    found: &'a str,
    country_code: Option<&str>,
    latitude: f64,
    longitude: f64,
    system_time_zone: &'a str,
) -> &'a str {
    if found.parse::<Tz>().is_ok() {
        return found;
    }
    match country_code.map(str::to_ascii_uppercase).as_deref() {
        Some("DZ") => ALGIERS,
        Some("MA") => CASABLANCA,
        _ if (18.9..=37.5).contains(&latitude) && (-8.7..=12.0).contains(&longitude) => ALGIERS,
        _ => system_time_zone,
    }
}

/// The computer's IANA zone, from the `TZ` variable or the target of the `/etc/localtime`
/// link; UTC when neither names one.
pub fn system_time_zone_id(tz_variable: Option<&str>, localtime_target: Option<&str>) -> String {
    let id_in = |value: &str| {
        let value = value.trim().trim_start_matches(':');
        let id = value.rsplit_once("zoneinfo/").map_or(value, |(_, id)| id);
        let id = id.trim_start_matches("posix/").trim_start_matches("right/");
        id.parse::<Tz>().is_ok().then(|| id.to_string())
    };
    tz_variable
        .and_then(id_in)
        .or_else(|| localtime_target.and_then(id_in))
        .unwrap_or_else(|| UTC.into())
}

/// Spaces requests [`MIN_REQUEST_INTERVAL`] apart. The caller gives the time and does the
/// waiting.
#[derive(Debug, Default)]
pub struct RateLimiter {
    next_free: Option<Instant>,
}

impl RateLimiter {
    /// Books the next request at or after `now` and returns how long to wait before it.
    pub fn reserve(&mut self, now: Instant) -> Duration {
        let start = self.next_free.map_or(now, |free| free.max(now));
        self.next_free = Some(start + MIN_REQUEST_INTERVAL);
        start - now
    }
}

/// Adds a found place as a new location and makes it the active one. A location already at
/// those coordinates is made active instead, unchanged. Returns the id.
pub fn add_place(
    settings: &mut AppSettings,
    place: &PlaceResult,
) -> Result<Uuid, LocationFormError> {
    let draft = LocationDraft {
        name: place.short_name.clone(),
        // Six decimals, as the editor shows them.
        latitude: format!("{:.6}", place.latitude),
        longitude: format!("{:.6}", place.longitude),
        time_zone_id: place.time_zone_id.clone(),
        country_code: place.country_code.clone().unwrap_or_default(),
        ..LocationDraft::default()
    };
    let mut profile = draft.validate()?;
    profile.source = LocationSource::PlaceSearch;
    let spot = |latitude: f64, longitude: f64| format!("{latitude:.6},{longitude:.6}");
    let found = spot(profile.latitude, profile.longitude);
    if let Some(saved) = settings
        .locations
        .iter()
        .find(|l| spot(l.latitude, l.longitude) == found)
    {
        let id = saved.id;
        settings.active_location_id = Some(id);
        return Ok(id);
    }
    Ok(upsert_location(settings, None, profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_the_prayer_engine_cannot_read_is_not_taken() {
        for found in ["", "Mars/Olympus_Mons"] {
            let zone = |country, lat, lon| zone_or_guess(found, country, lat, lon, "Asia/Tokyo");
            assert_eq!(zone(Some("dz"), 0.0, 100.0), "Africa/Algiers");
            // Morocco wins over the box it shares with Algeria.
            assert_eq!(zone(Some("ma"), 34.0, -5.0), "Africa/Casablanca");
            for (lat, lon) in [(18.9, -8.7), (37.5, 12.0)] {
                assert_eq!(zone(None, lat, lon), "Africa/Algiers");
            }
            for (lat, lon) in [(18.8, 0.0), (37.6, 0.0), (30.0, -8.8), (30.0, 12.1)] {
                assert_eq!(zone(None, lat, lon), "Asia/Tokyo");
            }
        }
        assert_eq!(
            zone_or_guess("Europe/Paris", Some("dz"), 36.0, 3.0, "Asia/Tokyo"),
            "Europe/Paris"
        );
    }
}
