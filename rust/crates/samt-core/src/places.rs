//! Place search: parsing the OpenStreetMap Nominatim answer, choosing a time zone, pacing
//! requests, and saving a picked place. Ported from `NominatimPlaceSearchService`; the network
//! itself lives in the app.

use std::time::{Duration, Instant};

use chrono_tz::Tz;
use serde_json::Value;
use thiserror::Error;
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
/// `zone_table` is what [`guess_time_zone`] takes.
pub fn parse_search_response(
    body: &str,
    system_time_zone: &str,
    zone_table: &str,
) -> Result<Vec<PlaceResult>, PlaceParseError> {
    let rows: Vec<Value> = serde_json::from_str(body).map_err(|_| PlaceParseError)?;
    Ok(rows
        .iter()
        .filter_map(|row| place_from_row(row, system_time_zone, zone_table))
        .collect())
}

fn place_from_row(row: &Value, system_time_zone: &str, zone_table: &str) -> Option<PlaceResult> {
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
            zone_table,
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

/// The IANA zone of a found place, as the service does not send one. `zone_table` is the text
/// of the system's `zone.tab`, empty when there is none.
///
/// A country in the table gets its zone, or with several the one whose listed city is nearest.
/// Failing that, Algeria and Morocco get theirs, the Algeria box gets Algiers, and any other
/// place gets the computer's zone.
pub fn guess_time_zone(
    country_code: Option<&str>,
    latitude: f64,
    longitude: f64,
    system_time_zone: &str,
    zone_table: &str,
) -> String {
    let country = country_code.map(str::to_ascii_uppercase);
    let listed = country
        .as_deref()
        .and_then(|country| nearest_zone(zone_table, country, latitude, longitude));
    let zone = match (listed, country.as_deref()) {
        (Some(zone), _) => zone,
        (None, Some("DZ")) => ALGIERS,
        (None, Some("MA")) => CASABLANCA,
        _ if (18.9..=37.5).contains(&latitude) && (-8.7..=12.0).contains(&longitude) => ALGIERS,
        _ => system_time_zone,
    };
    zone.into()
}

/// The zone of `country` in a `zone.tab` table whose listed city is nearest to the place.
/// Zones the prayer engine cannot read are passed over.
fn nearest_zone<'a>(
    zone_table: &'a str,
    country: &str,
    latitude: f64,
    longitude: f64,
) -> Option<&'a str> {
    zone_table
        .lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            if columns.next()? != country {
                return None;
            }
            let city = iso6709(columns.next()?)?;
            let zone = columns.next()?.trim();
            zone.parse::<Tz>().ok()?;
            Some((remoteness((latitude, longitude), city), zone))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, zone)| zone)
}

/// A number that grows with the great-circle distance between two `(latitude, longitude)`.
fn remoteness(from: (f64, f64), to: (f64, f64)) -> f64 {
    let half_chord = |degrees: f64| (degrees.to_radians() / 2.0).sin().powi(2);
    half_chord(to.0 - from.0)
        + from.0.to_radians().cos() * to.0.to_radians().cos() * half_chord(to.1 - from.1)
}

/// ISO 6709 coordinates, `±DDMM±DDDMM` or `±DDMMSS±DDDMMSS`, as degrees.
fn iso6709(text: &str) -> Option<(f64, f64)> {
    let second_sign = text.get(1..)?.find(['+', '-'])? + 1;
    let (latitude, longitude) = text.split_at(second_sign);
    Some((angle(latitude, 2)?, angle(longitude, 3)?))
}

fn angle(text: &str, degree_digits: usize) -> Option<f64> {
    let (sign, digits) = match text.split_at_checked(1)? {
        ("+", digits) => (1.0, digits),
        ("-", digits) => (-1.0, digits),
        _ => return None,
    };
    let with_seconds = degree_digits + 4;
    if ![degree_digits + 2, with_seconds].contains(&digits.len())
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let number: u32 = digits.parse().ok()?;
    // Pad to DDDMMSS so both forms split the same way.
    let number = if digits.len() == with_seconds {
        number
    } else {
        number * 100
    };
    Some(
        sign * (f64::from(number / 10_000)
            + f64::from(number / 100 % 100) / 60.0
            + f64::from(number % 100) / 3600.0),
    )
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

/// Adds a found place as a new location and makes it the active one. Returns its id.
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
    Ok(upsert_location(settings, None, profile))
}
