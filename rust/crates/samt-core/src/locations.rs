use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::{FridayTimeMode, LocationProfile, LocationSource};
use std::collections::BTreeMap;

/// Offline city seeds and Windows-to-IANA timezone mapping.
/// Mirrors `Samt.Core.Locations.KnownLocations`.
pub struct KnownLocations;

impl KnownLocations {
    /// Windows timezone id for Algeria (UTC+1, no DST).
    pub const ALGERIA_TIMEZONE_ID: &'static str = "W. Central Africa Standard Time";
    pub const ALGERIA_COUNTRY_CODE: &'static str = "DZ";

    pub fn kennadsa() -> LocationProfile {
        LocationProfile {
            id: Uuid::parse_str("a1111111-1111-4111-8111-111111111111").unwrap(),
            display_name: "القنادسة / Kennadsa".into(),
            latitude: 31.5569,
            longitude: -2.4181,
            time_zone_id: Self::ALGERIA_TIMEZONE_ID.into(),
            source: LocationSource::CitySeed,
            country_code: Some(Self::ALGERIA_COUNTRY_CODE.into()),
            friday_time_mode: FridayTimeMode::FollowDhuhr,
            fixed_friday_local_time: None,
            suppress_dhuhr_notifications_on_friday: true,
            altitude_meters: None,
            extra: BTreeMap::new(),
        }
    }

    pub fn bechar() -> LocationProfile {
        LocationProfile {
            id: Uuid::parse_str("a4444444-4444-4444-8444-444444444444").unwrap(),
            display_name: "بشار / Béchar".into(),
            latitude: 31.6167,
            longitude: -2.2167,
            time_zone_id: Self::ALGERIA_TIMEZONE_ID.into(),
            source: LocationSource::CitySeed,
            country_code: Some(Self::ALGERIA_COUNTRY_CODE.into()),
            friday_time_mode: FridayTimeMode::FollowDhuhr,
            fixed_friday_local_time: None,
            suppress_dhuhr_notifications_on_friday: true,
            altitude_meters: None,
            extra: BTreeMap::new(),
        }
    }

    pub fn oran() -> LocationProfile {
        LocationProfile {
            id: Uuid::parse_str("a3333333-3333-4333-8333-333333333333").unwrap(),
            display_name: "وهران / Oran".into(),
            latitude: 35.6969,
            longitude: -0.6331,
            time_zone_id: Self::ALGERIA_TIMEZONE_ID.into(),
            source: LocationSource::CitySeed,
            country_code: Some(Self::ALGERIA_COUNTRY_CODE.into()),
            friday_time_mode: FridayTimeMode::FollowDhuhr,
            fixed_friday_local_time: None,
            suppress_dhuhr_notifications_on_friday: true,
            altitude_meters: None,
            extra: BTreeMap::new(),
        }
    }

    pub fn algiers() -> LocationProfile {
        LocationProfile {
            id: Uuid::parse_str("a2222222-2222-4222-8222-222222222222").unwrap(),
            display_name: "الجزائر / Algiers".into(),
            latitude: 36.7538,
            longitude: 3.0588,
            time_zone_id: Self::ALGERIA_TIMEZONE_ID.into(),
            source: LocationSource::CitySeed,
            country_code: Some(Self::ALGERIA_COUNTRY_CODE.into()),
            friday_time_mode: FridayTimeMode::FollowDhuhr,
            fixed_friday_local_time: None,
            suppress_dhuhr_notifications_on_friday: true,
            altitude_meters: None,
            extra: BTreeMap::new(),
        }
    }

    pub fn algeria_seeds() -> Vec<LocationProfile> {
        vec![
            Self::kennadsa(),
            Self::bechar(),
            Self::oran(),
            Self::algiers(),
        ]
    }

    /// Convert a Windows (or already-IANA) timezone id to an IANA id.
    /// Does not modify the stored `timeZoneId` on `LocationProfile`.
    pub fn to_iana_timezone_id(time_zone_id: &str, country_code: Option<&str>) -> String {
        let id = time_zone_id.trim();
        if id.is_empty() {
            return "Etc/UTC".into();
        }
        if id.contains('/') {
            return id.to_string();
        }
        let region = country_code.map(|c| c.trim().to_ascii_uppercase());
        if id.eq_ignore_ascii_case(Self::ALGERIA_TIMEZONE_ID)
            || id.eq_ignore_ascii_case("Algeria Standard Time")
        {
            if matches!(region.as_deref(), Some("DZ") | None) {
                return "Africa/Algiers".into();
            }
            return "Africa/Lagos".into();
        }

        // Common Windows -> IANA mappings used across Muslim-majority & global locales.
        let mapped = match id.to_ascii_lowercase().as_str() {
            "utc" | "coordinated universal time" => Some("Etc/UTC"),
            "gmt standard time" => match region.as_deref() {
                Some("IE") => Some("Europe/Dublin"),
                Some("PT") => Some("Europe/Lisbon"),
                _ => Some("Europe/London"),
            },
            "greenwich standard time" => Some("Atlantic/Reykjavik"),
            "morocco standard time" => Some("Africa/Casablanca"),
            "w. europe standard time" => match region.as_deref() {
                Some("CH") => Some("Europe/Zurich"),
                Some("AT") => Some("Europe/Vienna"),
                Some("IT") => Some("Europe/Rome"),
                Some("NL") => Some("Europe/Amsterdam"),
                Some("SE") => Some("Europe/Stockholm"),
                Some("NO") => Some("Europe/Oslo"),
                _ => Some("Europe/Berlin"),
            },
            "romance standard time" => match region.as_deref() {
                Some("BE") => Some("Europe/Brussels"),
                Some("ES") => Some("Europe/Madrid"),
                Some("DK") => Some("Europe/Copenhagen"),
                _ => Some("Europe/Paris"),
            },
            "central europe standard time" => Some("Europe/Budapest"),
            "central european standard time" => Some("Europe/Warsaw"),
            "egypt standard time" => Some("Africa/Cairo"),
            "libya standard time" => Some("Africa/Tripoli"),
            "south africa standard time" => Some("Africa/Johannesburg"),
            "turkey standard time" => Some("Europe/Istanbul"),
            "arab standard time" => match region.as_deref() {
                Some("KW") => Some("Asia/Kuwait"),
                Some("QA") => Some("Asia/Qatar"),
                Some("BH") => Some("Asia/Bahrain"),
                Some("YE") => Some("Asia/Aden"),
                _ => Some("Asia/Riyadh"),
            },
            "arabic standard time" => Some("Asia/Baghdad"),
            "arabian standard time" => match region.as_deref() {
                Some("OM") => Some("Asia/Muscat"),
                _ => Some("Asia/Dubai"),
            },
            "jordan standard time" => Some("Asia/Amman"),
            "middle east standard time" => Some("Asia/Beirut"),
            "syria standard time" => Some("Asia/Damascus"),
            "west bank standard time" => Some("Asia/Hebron"),
            "iran standard time" => Some("Asia/Tehran"),
            "pakistan standard time" => Some("Asia/Karachi"),
            "india standard time" => Some("Asia/Kolkata"),
            "bangladesh standard time" => Some("Asia/Dhaka"),
            "se asia standard time" => Some("Asia/Bangkok"),
            "singapore standard time" => match region.as_deref() {
                Some("MY") => Some("Asia/Kuala_Lumpur"),
                _ => Some("Asia/Singapore"),
            },
            "china standard time" => Some("Asia/Shanghai"),
            "tokyo standard time" => Some("Asia/Tokyo"),
            "korea standard time" => Some("Asia/Seoul"),
            "eastern standard time" => match region.as_deref() {
                Some("CA") => Some("America/Toronto"),
                _ => Some("America/New_York"),
            },
            "central standard time" => Some("America/Chicago"),
            "mountain standard time" => Some("America/Denver"),
            "pacific standard time" => Some("America/Los_Angeles"),
            "aus eastern standard time" => Some("Australia/Sydney"),
            "new zealand standard time" => Some("Pacific/Auckland"),
            _ => None,
        };

        mapped.unwrap_or("Etc/UTC").to_string()
    }

    pub fn resolve_timezone(time_zone_id: &str, country_code: Option<&str>) -> Tz {
        if let Ok(tz) = time_zone_id.trim().parse::<Tz>() {
            return tz;
        }
        let iana = Self::to_iana_timezone_id(time_zone_id, country_code);
        iana.parse::<Tz>().unwrap_or(chrono_tz::UTC)
    }
}
