//! `settings.*`: what Android shows and edits of the desktop `settings.json`. Every
//! change answers with the whole view, and leaves the other fields of the file alone.

use std::collections::BTreeMap;
use std::path::Path;

use samt_core::location_form::{
    LocationDraft, LocationFormError, delete_location, upsert_location,
};
use samt_core::places::guess_time_zone;
use samt_core::{
    AppSettings, AsrMadhab, CalculationMethods, FridayTimeMode, HijriConverter, LocationProfile,
    LocationSource, PrayerEvent,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::reply::{self, OpError, OpResult};
use crate::store;

const LANGUAGES: [&str; 3] = ["ar", "en", "fr"];
const THEMES: [&str; 3] = ["system", "light", "dark"];
const MAX_ADJUSTMENT: i32 = 180;

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    Some(match name {
        "get" => reply::args(args).map(get),
        "update" => reply::args(args).and_then(update),
        "saveLocation" => reply::args(args).and_then(save_location),
        "useGps" => reply::args(args).and_then(use_gps),
        "selectLocation" => reply::args(args).and_then(select_location),
        "deleteLocation" => reply::args(args).and_then(remove_location),
        _ => return None,
    })
}

fn view(settings: &AppSettings) -> Value {
    let locations: Vec<Value> = settings.locations.iter().map(location_view).collect();
    json!({
        "setupCompleted": settings.setup_wizard_completed,
        "language": settings.language,
        "theme": settings.theme,
        "method": settings.active_calculation_profile_id,
        "asrMadhab": settings.asr_madhab,
        "hijriDayOffset": settings.hijri_day_offset,
        "adjustments": settings.minute_adjustments,
        "activeLocationId": settings.get_active_location().map(|l| l.id),
        "locations": locations,
    })
}

fn location_view(l: &LocationProfile) -> Value {
    json!({
        "id": l.id,
        "name": l.display_name,
        "latitude": l.latitude,
        "longitude": l.longitude,
        "timeZoneId": l.time_zone_id,
        "countryCode": l.country_code,
        "source": l.source,
        "fridayMode": l.friday_time_mode,
        "fixedFridayTime": l.fixed_friday_local_time.map(|t| t.format("%H:%M").to_string()),
        "suppressDhuhrOnFriday": l.suppress_dhuhr_notifications_on_friday,
    })
}

#[derive(Deserialize)]
struct PathArgs {
    path: String,
}

fn get(args: PathArgs) -> Value {
    let mut view = view(&store::load(&args.path));
    // A file the app has never written: nothing was chosen yet, not even the language.
    view["exists"] = json!(Path::new(&args.path).exists());
    view
}

/// Saves what `change` does and answers with the new view.
fn changed(path: &str, change: impl FnOnce(&mut AppSettings) -> Result<(), OpError>) -> OpResult {
    let (settings, ()) = store::update(path, change)?;
    Ok(view(&settings))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateArgs {
    path: String,
    language: Option<String>,
    theme: Option<String>,
    method: Option<String>,
    asr_madhab: Option<String>,
    hijri_day_offset: Option<i32>,
    /// Minutes per prayer; 0 removes one. Prayers not named keep theirs.
    adjustments: Option<BTreeMap<String, i32>>,
    setup_completed: Option<bool>,
}

fn update(args: UpdateArgs) -> OpResult {
    changed(&args.path, |settings| {
        let listed = |value: String, list: &[&str], field| {
            list.contains(&value.as_str())
                .then_some(value)
                .ok_or_else(|| OpError::invalid_field(field))
        };
        if let Some(language) = args.language {
            settings.language = listed(language, &LANGUAGES, "language")?;
        }
        if let Some(theme) = args.theme {
            settings.theme = listed(theme, &THEMES, "theme")?;
        }
        if let Some(method) = args.method {
            if !CalculationMethods::all_presets()
                .iter()
                .any(|p| p.id == method)
            {
                return Err(OpError::invalid_field("method"));
            }
            settings.active_calculation_profile_id = method;
        }
        if let Some(madhab) = args.asr_madhab {
            settings.asr_madhab = match madhab.as_str() {
                "Standard" => AsrMadhab::Standard,
                "Hanafi" => AsrMadhab::Hanafi,
                _ => return Err(OpError::invalid_field("asrMadhab")),
            };
        }
        if let Some(offset) = args.hijri_day_offset {
            if offset != HijriConverter::clamp_day_offset(offset) {
                return Err(OpError::invalid_field("hijriDayOffset"));
            }
            settings.hijri_day_offset = offset;
        }
        for (prayer, minutes) in args.adjustments.unwrap_or_default() {
            let event = PrayerEvent::parse_ignore_case(&prayer)
                .filter(|_| (-MAX_ADJUSTMENT..=MAX_ADJUSTMENT).contains(&minutes))
                .ok_or_else(|| OpError::invalid_field("adjustments"))?;
            // Zeros are dropped when the settings are saved.
            settings
                .minute_adjustments
                .insert(event.as_str().to_string(), minutes);
        }
        if let Some(done) = args.setup_completed {
            settings.setup_wizard_completed = done;
        }
        Ok(())
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveLocationArgs {
    path: String,
    /// The location to edit; none adds a new one.
    id: Option<Uuid>,
    name: String,
    /// As typed.
    latitude: String,
    longitude: String,
    /// Left out: found from the coordinates when they are new.
    time_zone_id: Option<String>,
    country_code: Option<String>,
    friday_mode: Option<FridayTimeMode>,
    fixed_friday_time: Option<String>,
    suppress_dhuhr_on_friday: Option<bool>,
    device_time_zone: Option<String>,
}

/// Keyboards type their own decimal mark and minus sign.
fn typed_number(raw: &str) -> String {
    raw.replace(',', ".").replace('\u{2212}', "-")
}

/// The zone of a point, and the country when the zone settles it.
fn zone_of(latitude: f64, longitude: f64, device: Option<&str>) -> (String, Option<String>) {
    let zone = guess_time_zone(None, latitude, longitude, device.unwrap_or("Etc/UTC"));
    let country = (zone == "Africa/Algiers").then(|| "DZ".to_string());
    (zone, country)
}

fn save_location(args: SaveLocationArgs) -> OpResult {
    changed(&args.path, |settings| {
        let old = match args.id {
            Some(id) => Some(
                settings
                    .locations
                    .iter()
                    .find(|l| l.id == id)
                    .ok_or_else(|| OpError::new("unknown_location"))?
                    .clone(),
            ),
            None => None,
        };
        let mut draft = old
            .as_ref()
            .map_or_else(LocationDraft::default, LocationDraft::from_profile);
        draft.name = args.name;
        draft.latitude = typed_number(&args.latitude);
        draft.longitude = typed_number(&args.longitude);
        if let Some(zone) = args.time_zone_id.as_deref() {
            draft.time_zone_id = zone.into();
        }
        if let Some(country) = args.country_code.as_deref() {
            draft.country_code = country.into();
        }
        draft.friday_mode = args.friday_mode.unwrap_or(draft.friday_mode);
        if let Some(time) = args.fixed_friday_time {
            draft.fixed_friday_time = time;
        }
        draft.suppress_dhuhr_on_friday = args
            .suppress_dhuhr_on_friday
            .unwrap_or(draft.suppress_dhuhr_on_friday);

        let mut profile = draft.validate().map_err(form_error)?;
        // The form shows six decimals: a longer stored value sent back is not a move.
        let moved = old.as_ref().is_none_or(|old| {
            (old.latitude - profile.latitude).abs() > 1e-5
                || (old.longitude - profile.longitude).abs() > 1e-5
        });
        if moved {
            let (zone, country) = zone_of(
                profile.latitude,
                profile.longitude,
                args.device_time_zone.as_deref(),
            );
            if args.time_zone_id.is_none() {
                profile.time_zone_id = zone;
            }
            if args.country_code.is_none() {
                profile.country_code = country;
            }
        }
        upsert_location(settings, args.id, profile);
        Ok(())
    })
}

fn form_error(error: LocationFormError) -> OpError {
    OpError::invalid_field(match error {
        LocationFormError::Name => "name",
        LocationFormError::Latitude => "latitude",
        LocationFormError::Longitude => "longitude",
        LocationFormError::TimeZone => "timeZone",
        LocationFormError::CountryCode => "countryCode",
        LocationFormError::FridayTime => "fridayTime",
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GpsArgs {
    path: String,
    latitude: f64,
    longitude: f64,
    device_time_zone: Option<String>,
    /// The name of the location, in the user's language.
    name: String,
}

/// Saves the phone's position over the earlier GPS location, or as a new one, and makes it
/// the active one.
fn use_gps(args: GpsArgs) -> OpResult {
    let (zone, country) = zone_of(
        args.latitude,
        args.longitude,
        args.device_time_zone.as_deref(),
    );
    let draft = LocationDraft {
        name: args.name,
        latitude: format!("{:.6}", args.latitude),
        longitude: format!("{:.6}", args.longitude),
        time_zone_id: zone,
        country_code: country.unwrap_or_default(),
        ..LocationDraft::default()
    };
    let mut profile = draft.validate().map_err(form_error)?;
    profile.source = LocationSource::Gps;
    changed(&args.path, |settings| {
        let earlier = settings
            .locations
            .iter()
            .find(|l| l.source == LocationSource::Gps)
            .map(|l| l.id);
        upsert_location(settings, earlier, profile);
        Ok(())
    })
}

#[derive(Deserialize)]
struct LocationArgs {
    path: String,
    id: Uuid,
}

fn select_location(args: LocationArgs) -> OpResult {
    changed(&args.path, |settings| {
        if !settings.locations.iter().any(|l| l.id == args.id) {
            return Err(OpError::new("unknown_location"));
        }
        settings.active_location_id = Some(args.id);
        Ok(())
    })
}

fn remove_location(args: LocationArgs) -> OpResult {
    changed(&args.path, |settings| {
        if settings.locations.len() == 1 && settings.locations[0].id == args.id {
            return Err(OpError::new("last_location"));
        }
        if !delete_location(settings, args.id) {
            return Err(OpError::new("unknown_location"));
        }
        Ok(())
    })
}
