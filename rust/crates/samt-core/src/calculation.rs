use std::collections::BTreeMap;

use chrono::{
    DateTime, Datelike, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeDelta,
    TimeZone, Timelike, Weekday,
};
use chrono_tz::Tz;

use crate::domain::{
    AsrMadhab, CalculationMethods, CalculationProfile, FridayTimeMode, HighLatitudeRule,
    LocationProfile, PrayerEvent, PrayerSchedule, RoundMode, TwilightKind,
};
use crate::locations::KnownLocations;
use crate::time::HijriConverter;

/// Solar position helpers matching `Samt.Core.Calculation.AstronomicalMath` verbatim.
pub struct AstronomicalMath;

impl AstronomicalMath {
    const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;
    const RAD_TO_DEG: f64 = 180.0 / std::f64::consts::PI;
    pub const SUNRISE_SUNSET_ANGLE: f64 = 0.833;

    pub fn degrees_to_radians(degrees: f64) -> f64 {
        degrees * Self::DEG_TO_RAD
    }

    pub fn radians_to_degrees(radians: f64) -> f64 {
        radians * Self::RAD_TO_DEG
    }

    pub fn fix_angle(mut angle: f64) -> f64 {
        angle %= 360.0;
        if angle < 0.0 {
            angle += 360.0;
        }
        angle
    }

    pub fn fix_hour(mut hour: f64) -> f64 {
        hour %= 24.0;
        if hour < 0.0 {
            hour += 24.0;
        }
        hour
    }

    pub fn julian_day(mut year: i32, mut month: i32, day: i32) -> f64 {
        if month <= 2 {
            year -= 1;
            month += 12;
        }
        let a = (year as f64 / 100.0).floor();
        let b = 2.0 - a + (a / 4.0).floor();
        (365.25 * (year + 4716) as f64).floor()
            + (30.6001 * (month + 1) as f64).floor()
            + day as f64
            + b
            - 1524.5
    }

    pub fn sun_position(julian_day: f64) -> (f64, f64) {
        let d = julian_day - 2451545.0;
        let g = Self::fix_angle(357.529 + 0.98560028 * d);
        let q = Self::fix_angle(280.459 + 0.98564736 * d);
        let l = Self::fix_angle(q + 1.915 * Self::sin_deg(g) + 0.020 * Self::sin_deg(2.0 * g));
        let e = 23.439 - 0.00000036 * d;
        let ra = Self::atan2_deg(Self::cos_deg(e) * Self::sin_deg(l), Self::cos_deg(l)) / 15.0;
        let equation = q / 15.0 - Self::fix_hour(ra);
        let declination = Self::asin_deg(Self::sin_deg(e) * Self::sin_deg(l));
        (equation, declination)
    }

    pub fn hour_angle_hours(latitude: f64, declination: f64, altitude_degrees: f64) -> Option<f64> {
        let lat = Self::degrees_to_radians(latitude);
        let dec = Self::degrees_to_radians(declination);
        let alt = Self::degrees_to_radians(altitude_degrees);

        let numerator = alt.sin() - lat.sin() * dec.sin();
        let denominator = lat.cos() * dec.cos();
        if denominator.abs() < 1e-12 {
            return None;
        }
        let cos_h = numerator / denominator;
        if !(-1.0..=1.0).contains(&cos_h) {
            return None;
        }
        Some(Self::radians_to_degrees(cos_h.acos()) / 15.0)
    }

    pub fn asr_altitude_degrees(latitude: f64, declination: f64, shadow_factor: f64) -> f64 {
        let absolute = (latitude - declination).abs();
        Self::radians_to_degrees(
            (1.0 / (shadow_factor + Self::degrees_to_radians(absolute).tan())).atan(),
        )
    }

    fn sin_deg(degrees: f64) -> f64 {
        Self::degrees_to_radians(degrees).sin()
    }
    fn cos_deg(degrees: f64) -> f64 {
        Self::degrees_to_radians(degrees).cos()
    }
    fn asin_deg(value: f64) -> f64 {
        Self::radians_to_degrees(value.asin())
    }
    fn atan2_deg(y: f64, x: f64) -> f64 {
        Self::radians_to_degrees(y.atan2(x))
    }
}

/// Rounding and minute-offset helpers matching `Samt.Core.Calculation.PrayerTimeRounder`.
pub struct PrayerTimeRounder;

impl PrayerTimeRounder {
    pub fn round(value: DateTime<FixedOffset>, mode: RoundMode) -> DateTime<FixedOffset> {
        match mode {
            RoundMode::FloorMinute => Self::floor_minute(value),
            RoundMode::CeilMinute => Self::ceil_minute(value),
            RoundMode::NearestMinute => Self::round_nearest_minute(value),
        }
    }

    pub fn apply_adjustment(value: DateTime<FixedOffset>, minutes: i32) -> DateTime<FixedOffset> {
        value + TimeDelta::minutes(minutes as i64)
    }

    fn round_nearest_minute(value: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
        let truncated = Self::floor_minute(value);
        if value.second() >= 30 {
            truncated + TimeDelta::minutes(1)
        } else {
            truncated
        }
    }

    fn floor_minute(value: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
        let naive = value
            .naive_local()
            .date()
            .and_hms_opt(value.hour(), value.minute(), 0)
            .unwrap();
        value.offset().from_local_datetime(&naive).single().unwrap()
    }

    fn ceil_minute(value: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
        let floor = Self::floor_minute(value);
        if value == floor {
            floor
        } else {
            floor + TimeDelta::minutes(1)
        }
    }
}

/// Local offline prayer-time engine matching `Samt.Core.Calculation.PrayerEngine` verbatim.
pub struct PrayerEngine;

impl PrayerEngine {
    pub fn calculate(
        date: NaiveDate,
        location: &LocationProfile,
        profile: &CalculationProfile,
        tz_override: Option<Tz>,
    ) -> PrayerSchedule {
        let tz = tz_override.unwrap_or_else(|| {
            KnownLocations::resolve_timezone(
                &location.time_zone_id,
                location.country_code.as_deref(),
            )
        });
        let offset = local_noon_offset(tz, date);
        let timezone_hours = offset.local_minus_utc() as f64 / 3600.0;

        let jd = AstronomicalMath::julian_day(date.year(), date.month() as i32, date.day() as i32)
            - location.longitude / (15.0 * 24.0);
        let (equation_of_time, declination) = AstronomicalMath::sun_position(jd);

        let dhuhr_hours = AstronomicalMath::fix_hour(
            12.0 + timezone_hours - location.longitude / 15.0 - equation_of_time,
        );

        let altitude = location
            .altitude_meters
            .or(profile.altitude_meters)
            .unwrap_or(0.0);
        let rise_set_altitude =
            -(AstronomicalMath::SUNRISE_SUNSET_ANGLE + 0.0347 * altitude.max(0.0).sqrt());

        let mut sunrise_hours = time_from_transit(
            dhuhr_hours,
            location.latitude,
            declination,
            rise_set_altitude,
            true,
        );
        let mut sunset_hours = time_from_transit(
            dhuhr_hours,
            location.latitude,
            declination,
            rise_set_altitude,
            false,
        );
        let mut fajr_hours = time_from_transit(
            dhuhr_hours,
            location.latitude,
            declination,
            -profile.fajr_angle_degrees.abs(),
            true,
        );
        let mut isha_hours = compute_isha_hours(
            dhuhr_hours,
            sunset_hours,
            location.latitude,
            declination,
            profile,
        );
        // The Umm al-Qura calendar gives Isha 120 minutes, not 90, in Ramadan.
        if profile.id == CalculationMethods::UMM_AL_QURA_ID
            && HijriConverter::from_gregorian(date, 0).month == 9
        {
            isha_hours = isha_hours.map(|h| h + 0.5);
        }
        let mut maghrib_hours = compute_maghrib_hours(
            dhuhr_hours,
            sunset_hours,
            location.latitude,
            declination,
            profile,
        );

        let asr_factor = match profile.asr_madhab {
            AsrMadhab::Hanafi => 2.0,
            AsrMadhab::Standard => 1.0,
        };
        let asr_altitude =
            AstronomicalMath::asr_altitude_degrees(location.latitude, declination, asr_factor);
        let mut asr_hours = time_from_transit(
            dhuhr_hours,
            location.latitude,
            declination,
            asr_altitude,
            false,
        );

        apply_high_latitude_adjustments(
            profile,
            &mut fajr_hours,
            &mut isha_hours,
            sunrise_hours,
            sunset_hours,
        );

        let fajr = fajr_hours.unwrap_or(match sunrise_hours {
            Some(sr) => sr - 1.5,
            None => dhuhr_hours - 2.0,
        });
        let isha = isha_hours.unwrap_or(match sunset_hours {
            Some(ss) => ss + 1.5,
            None => dhuhr_hours + 2.0,
        });
        let sunrise = sunrise_hours.get_or_insert(fajr + 1.0);
        let sunset = sunset_hours.get_or_insert_with(|| maghrib_hours.unwrap_or(isha - 1.0));
        let maghrib = maghrib_hours.get_or_insert(*sunset);
        let asr = asr_hours.get_or_insert((dhuhr_hours + *sunset) / 2.0);

        let midnight_hours = AstronomicalMath::fix_hour((*sunset + (fajr + 24.0)) / 2.0);

        let mut raw = BTreeMap::new();
        let fajr_dt = to_datetime_offset(date, fajr, offset);
        raw.insert(PrayerEvent::Fajr, fajr_dt);
        raw.insert(
            PrayerEvent::Sunrise,
            to_datetime_offset(date, *sunrise, offset),
        );
        raw.insert(
            PrayerEvent::Dhuhr,
            to_datetime_offset(date, dhuhr_hours, offset),
        );
        raw.insert(PrayerEvent::Asr, to_datetime_offset(date, *asr, offset));
        raw.insert(
            PrayerEvent::Maghrib,
            to_datetime_offset(date, *maghrib, offset),
        );
        raw.insert(PrayerEvent::Isha, to_datetime_offset(date, isha, offset));
        raw.insert(
            PrayerEvent::Midnight,
            to_datetime_offset(date, midnight_hours, offset),
        );
        raw.insert(
            PrayerEvent::Imsak,
            fajr_dt - TimeDelta::minutes(profile.imsak_offset_minutes as i64),
        );

        if date.weekday() == Weekday::Fri {
            let jumuah = if location.friday_time_mode == FridayTimeMode::FixedTime
                && let Some(fixed_time) = location.fixed_friday_local_time
            {
                let naive = NaiveDateTime::new(date, fixed_time);
                offset.from_local_datetime(&naive).single().unwrap()
            } else {
                raw[&PrayerEvent::Dhuhr]
            };
            raw.insert(PrayerEvent::Jumuah, jumuah);
        }

        let mut times = BTreeMap::new();
        for (&event, &value) in &raw {
            let rounded = PrayerTimeRounder::round(value, profile.round_mode);
            times.insert(
                event,
                PrayerTimeRounder::apply_adjustment(rounded, profile.get_adjustment(event)),
            );
        }

        PrayerSchedule {
            date,
            location_id: location.id,
            calculation_profile_id: profile.id.clone(),
            time_zone_id: location.time_zone_id.clone(),
            times,
            raw_times: raw,
        }
    }
}

fn local_noon_offset(tz: Tz, date: NaiveDate) -> FixedOffset {
    let noon = NaiveDateTime::new(date, NaiveTime::from_hms_opt(12, 0, 0).unwrap());
    match tz.from_local_datetime(&noon) {
        chrono::LocalResult::Single(dt) => dt.offset().fix(),
        chrono::LocalResult::Ambiguous(earliest, _) => earliest.offset().fix(),
        chrono::LocalResult::None => {
            // Mirror .NET TimeZoneInfo.GetUtcOffset(unspecified) fallback to standard offset.
            let std_probe = NaiveDateTime::new(
                NaiveDate::from_ymd_opt(date.year(), 1, 15).unwrap(),
                NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            );
            tz.from_local_datetime(&std_probe)
                .earliest()
                .map(|dt| dt.offset().fix())
                .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap())
        }
    }
}

fn compute_maghrib_hours(
    dhuhr_hours: f64,
    sunset_hours: Option<f64>,
    latitude: f64,
    declination: f64,
    profile: &CalculationProfile,
) -> Option<f64> {
    match profile.maghrib.kind {
        TwilightKind::Sunset => sunset_hours,
        TwilightKind::MinutesAfter => {
            sunset_hours.map(|ss| ss + profile.maghrib.minutes_after as f64 / 60.0)
        }
        TwilightKind::Angle => time_from_transit(
            dhuhr_hours,
            latitude,
            declination,
            -profile.maghrib.angle_degrees.abs(),
            false,
        ),
    }
}

fn compute_isha_hours(
    dhuhr_hours: f64,
    sunset_hours: Option<f64>,
    latitude: f64,
    declination: f64,
    profile: &CalculationProfile,
) -> Option<f64> {
    match profile.isha.kind {
        TwilightKind::Angle => time_from_transit(
            dhuhr_hours,
            latitude,
            declination,
            -profile.isha.angle_degrees.abs(),
            false,
        ),
        TwilightKind::MinutesAfter => {
            sunset_hours.map(|ss| ss + profile.isha.minutes_after as f64 / 60.0)
        }
        TwilightKind::Sunset => sunset_hours,
    }
}

fn time_from_transit(
    transit_hours: f64,
    latitude: f64,
    declination: f64,
    altitude_degrees: f64,
    before: bool,
) -> Option<f64> {
    let hour_angle = AstronomicalMath::hour_angle_hours(latitude, declination, altitude_degrees)?;
    Some(if before {
        AstronomicalMath::fix_hour(transit_hours - hour_angle)
    } else {
        AstronomicalMath::fix_hour(transit_hours + hour_angle)
    })
}

fn apply_high_latitude_adjustments(
    profile: &CalculationProfile,
    fajr_hours: &mut Option<f64>,
    isha_hours: &mut Option<f64>,
    sunrise_hours: Option<f64>,
    sunset_hours: Option<f64>,
) {
    if profile.high_latitude_rule == HighLatitudeRule::None {
        return;
    }
    let (Some(sunrise), Some(sunset)) = (sunrise_hours, sunset_hours) else {
        return;
    };
    let night = AstronomicalMath::fix_hour(sunrise + 24.0 - sunset);
    if night <= 0.0 {
        return;
    }
    let portion = match profile.high_latitude_rule {
        HighLatitudeRule::MiddleOfTheNight => night / 2.0,
        HighLatitudeRule::OneSeventhOfTheNight => night / 7.0,
        HighLatitudeRule::AngleBased => night * (profile.fajr_angle_degrees / 60.0),
        HighLatitudeRule::None => unreachable!(),
    };
    let safe_fajr = AstronomicalMath::fix_hour(sunrise - portion);
    let safe_isha = AstronomicalMath::fix_hour(sunset + portion);

    if fajr_hours.is_none_or(|f| !is_within_night(f, sunset, sunrise)) {
        *fajr_hours = Some(safe_fajr);
    }
    if isha_hours.is_none_or(|i| !is_within_night(i, sunset, sunrise)) {
        *isha_hours = Some(safe_isha);
    }
}

fn is_within_night(mut time: f64, sunset: f64, mut sunrise: f64) -> bool {
    if time < sunset {
        time += 24.0;
    }
    if sunrise <= sunset {
        sunrise += 24.0;
    }
    time >= sunset && time <= sunrise
}

fn to_datetime_offset(
    date: NaiveDate,
    mut hours_from_midnight: f64,
    offset: FixedOffset,
) -> DateTime<FixedOffset> {
    hours_from_midnight = AstronomicalMath::fix_hour(hours_from_midnight);
    let total_seconds = (hours_from_midnight * 3600.0).floor() as i32;
    let h = (total_seconds / 3600) as u32;
    let m = ((total_seconds % 3600) / 60) as u32;
    let s = (total_seconds % 60) as u32;
    let naive = NaiveDateTime::new(date, NaiveTime::from_hms_opt(h, m, s).unwrap());
    offset.from_local_datetime(&naive).single().unwrap()
}

/// Static qibla bearing and distance matching `Samt.Core.Calculation.QiblaCalculator`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QiblaInfo {
    pub bearing_degrees: f64,
    pub distance_km: f64,
    pub is_at_kaaba: bool,
}

pub struct QiblaCalculator;

impl QiblaCalculator {
    pub const KAABA_LATITUDE: f64 = 21.422487;
    pub const KAABA_LONGITUDE: f64 = 39.826206;
    const EARTH_RADIUS_KM: f64 = 6371.0;
    pub const AT_KAABA_THRESHOLD_KM: f64 = 0.05;

    pub fn calculate(latitude: f64, longitude: f64) -> QiblaInfo {
        assert!(
            (-90.0..=90.0).contains(&latitude),
            "Latitude must be in [-90, 90]"
        );
        assert!(
            (-180.0..=180.0).contains(&longitude),
            "Longitude must be in [-180, 180]"
        );
        let distance_km = Self::haversine_km(
            latitude,
            longitude,
            Self::KAABA_LATITUDE,
            Self::KAABA_LONGITUDE,
        );
        if distance_km < Self::AT_KAABA_THRESHOLD_KM {
            return QiblaInfo {
                bearing_degrees: 0.0,
                distance_km,
                is_at_kaaba: true,
            };
        }
        let bearing_degrees = Self::bearing_degrees(
            latitude,
            longitude,
            Self::KAABA_LATITUDE,
            Self::KAABA_LONGITUDE,
        );
        QiblaInfo {
            bearing_degrees,
            distance_km,
            is_at_kaaba: false,
        }
    }

    pub fn compass_octant_key(bearing_degrees: f64) -> &'static str {
        let mut normalized = bearing_degrees % 360.0;
        if normalized < 0.0 {
            normalized += 360.0;
        }
        match (((normalized + 22.5) / 45.0).floor() as i32) % 8 {
            0 => "N",
            1 => "NE",
            2 => "E",
            3 => "SE",
            4 => "S",
            5 => "SW",
            6 => "W",
            _ => "NW",
        }
    }

    fn bearing_degrees(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
        let phi1 = lat1.to_radians();
        let phi2 = lat2.to_radians();
        let d_lon = (lon2 - lon1).to_radians();
        let y = d_lon.sin() * phi2.cos();
        let x = phi1.cos() * phi2.sin() - phi1.sin() * phi2.cos() * d_lon.cos();
        (y.atan2(x).to_degrees() + 360.0) % 360.0
    }

    fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
        let phi1 = lat1.to_radians();
        let phi2 = lat2.to_radians();
        let d_phi = (lat2 - lat1).to_radians();
        let d_lon = (lon2 - lon1).to_radians();
        let a = (d_phi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (d_lon / 2.0).sin().powi(2);
        let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
        Self::EARTH_RADIUS_KM * c
    }
}
