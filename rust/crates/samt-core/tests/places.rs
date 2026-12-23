//! Place search: what a Nominatim answer becomes, which time zone it gets, how often it may
//! be asked, and what saving a picked place does.

use std::time::{Duration, Instant};

use chrono::{NaiveDate, Offset, TimeZone};
use chrono_tz::Tz;
use samt_core::places::{
    MAX_NAME_CHARS, MIN_REQUEST_INTERVAL, PlaceResult, RateLimiter, add_place, guess_time_zone,
    parse_search_response, short_name, system_time_zone_id,
};
use samt_core::{FridayTimeMode, LocationSource, SettingsJson};

const NORMAL: &str = include_str!("../../../../testdata/places/normal.json");
const EMPTY: &str = include_str!("../../../../testdata/places/empty.json");
const BROKEN: &str = include_str!("../../../../testdata/places/broken.json");
const BAD_COORDINATES: &str = include_str!("../../../../testdata/places/bad_coordinates.json");

const ZONE_TABLE: &str = include_str!("../../../../testdata/places/zone.tab");

/// Not in the table fixture, so a zone taken from the computer is easy to tell apart.
const SYSTEM_ZONE: &str = "Asia/Tokyo";

fn parse(body: &str) -> Vec<PlaceResult> {
    parse_search_response(body, SYSTEM_ZONE, ZONE_TABLE).unwrap()
}

fn zone_in(table: &str, country: Option<&str>, latitude: f64, longitude: f64) -> String {
    guess_time_zone(country, latitude, longitude, SYSTEM_ZONE, table)
}

fn zone(country: Option<&str>, latitude: f64, longitude: f64) -> String {
    zone_in(ZONE_TABLE, country, latitude, longitude)
}

#[test]
fn a_normal_answer_becomes_places() {
    let places = parse(NORMAL);
    assert_eq!(places.len(), 3);
    assert_eq!(
        places[0],
        PlaceResult {
            display_name: "وهران, دائرة وهران, ولاية وهران, 31000, الجزائر".into(),
            short_name: "وهران, الجزائر".into(),
            latitude: 35.697654,
            longitude: -0.633737,
            time_zone_id: "Africa/Algiers".into(),
            country_code: Some("DZ".into()),
        }
    );
    assert_eq!(places[1].time_zone_id, "Africa/Casablanca");
    assert_eq!(places[1].short_name, "الدار البيضاء, المغرب");
    assert_eq!(places[2].time_zone_id, "Europe/Paris");
    assert_eq!(places[2].short_name, "Paris, France");
}

#[test]
fn an_empty_answer_has_no_places() {
    assert!(parse(EMPTY).is_empty());
}

#[test]
fn an_answer_that_is_not_a_list_is_an_error() {
    for body in [BROKEN, "", "<html></html>", r#"{"error":"blocked"}"#] {
        assert!(
            parse_search_response(body, SYSTEM_ZONE, ZONE_TABLE).is_err(),
            "{body}"
        );
    }
}

#[test]
fn rows_without_usable_coordinates_are_dropped() {
    let places = parse(BAD_COORDINATES);
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].short_name, "الجزائر العاصمة, الجزائر");
    // `country_code` outside `address` is read too.
    assert_eq!(places[0].country_code.as_deref(), Some("DZ"));
}

#[test]
fn a_missing_name_shows_the_coordinates_and_digits_are_latin() {
    let places = parse(
        r#"[
            {"lat": "31.5", "lon": "-2.25", "display_name": "  "},
            {"lat": "31.5", "lon": "-2.25", "display_name": "حي ٥ جويلية, بشار",
             "address": {"country_code": "not a code"}}
        ]"#,
    );
    assert_eq!(places[0].display_name, "31.5000, -2.2500");
    assert_eq!(places[1].display_name, "حي 5 جويلية, بشار");
    assert_eq!(places[1].country_code, None);
}

#[test]
fn the_short_name_is_the_first_and_last_parts() {
    assert_eq!(short_name("Kennadsa"), "Kennadsa");
    assert_eq!(short_name("Kennadsa, Algeria"), "Kennadsa, Algeria");
    assert_eq!(
        short_name("Kennadsa, Béchar, 08000, Algeria"),
        "Kennadsa, Algeria"
    );
    assert_eq!(short_name("a,, b , c,"), "a, c");
}

#[test]
fn a_long_name_is_cut_by_characters() {
    let exact = "م".repeat(MAX_NAME_CHARS);
    assert_eq!(short_name(&exact), exact);

    let long = short_name(&format!("{}, x, الجزائر", "م".repeat(200)));
    assert_eq!(long.chars().count(), MAX_NAME_CHARS);
    assert!(long.ends_with('…'));
}

#[test]
fn a_country_with_one_zone_gets_it() {
    // Oran and Tindouf.
    assert_eq!(zone(Some("dz"), 35.6977, -0.6337), "Africa/Algiers");
    assert_eq!(zone(Some("DZ"), 27.6711, -8.1474), "Africa/Algiers");
    // Morocco wins over the box it shares with Algeria.
    assert_eq!(zone(Some("ma"), 34.0, -5.0), "Africa/Casablanca");
    assert_eq!(zone(Some("fr"), 43.2965, 5.3698), "Europe/Paris");
}

#[test]
fn southern_spain_does_not_get_the_algerian_clock() {
    // Seville, Malaga and Granada lie inside the Algeria box.
    let july = NaiveDate::from_ymd_opt(2026, 7, 1)
        .unwrap()
        .and_hms_opt(12, 0, 0)
        .unwrap();
    for (lat, lon) in [(37.3891, -5.9845), (36.7213, -4.4214), (37.1773, -3.5986)] {
        let found = zone(Some("es"), lat, lon);
        assert_ne!(found, "Africa/Algiers");
        let tz: Tz = found.parse().unwrap();
        let offset = tz.offset_from_utc_datetime(&july).fix();
        assert_eq!(offset.local_minus_utc(), 2 * 3600, "{found}");
    }
}

#[test]
fn a_country_with_several_zones_gets_the_one_with_the_nearest_city() {
    assert_eq!(zone(Some("es"), 40.4168, -3.7038), "Europe/Madrid");
    assert_eq!(zone(Some("es"), 28.4636, -16.2518), "Atlantic/Canary");
    assert_eq!(zone(Some("us"), 34.05, -118.24), "America/Los_Angeles");
    assert_eq!(zone(Some("us"), 42.36, -71.06), "America/New_York");
    // Across the antimeridian, Attu is next to Adak and not to the other side of the map.
    assert_eq!(zone(Some("us"), 52.9, 173.2), "America/Adak");

    // Oran, Missouri.
    let found = zone(Some("us"), 37.0856, -89.6562);
    assert!(
        ZONE_TABLE
            .lines()
            .any(|line| line.starts_with("US\t") && line.split('\t').nth(2) == Some(&found)),
        "{found}"
    );
}

#[test]
fn a_zone_the_prayer_engine_cannot_read_is_passed_over() {
    let table = "FR\t+4852+00220\tEurope/Nowhere\nFR\t+4342+00716\tEurope/Monaco\n";
    assert_eq!(zone_in(table, Some("fr"), 48.85, 2.35), "Europe/Monaco");
    let only_unknown = "FR\t+4852+00220\tEurope/Nowhere\n";
    assert_eq!(zone_in(only_unknown, Some("fr"), 48.85, 2.35), SYSTEM_ZONE);
}

#[test]
fn broken_table_rows_are_skipped() {
    let table = "# FR\t+4852+00220\tEurope/London\n\
                 FR\n\
                 FR\tnowhere\tEurope/London\n\
                 FR\t+48+002\tEurope/London\n\
                 FR\t+4é52+00220\tEurope/London\n\
                 FR\t+4852+00220\tEurope/Paris\n";
    assert_eq!(zone_in(table, Some("fr"), 48.85, 2.35), "Europe/Paris");
}

#[test]
fn seconds_in_the_table_coordinates_are_read() {
    // London and New York are written to the second.
    let table = "XX\t+513030-0000731\tEurope/London\nXX\t+404251-0740023\tAmerica/New_York\n";
    assert_eq!(zone_in(table, Some("xx"), 41.0, -73.0), "America/New_York");
    assert_eq!(zone_in(table, Some("xx"), 51.0, 0.0), "Europe/London");
}

#[test]
fn without_a_country_the_algeria_box_decides_then_the_system() {
    assert_eq!(zone(None, 36.75, 3.06), "Africa/Algiers");
    for (lat, lon) in [(18.9, -8.7), (37.5, 12.0)] {
        assert_eq!(zone(None, lat, lon), "Africa/Algiers");
    }
    for (lat, lon) in [(18.8, 0.0), (37.6, 0.0), (30.0, -8.8), (30.0, 12.1)] {
        assert_eq!(zone(None, lat, lon), SYSTEM_ZONE);
    }
}

#[test]
fn without_the_table_or_the_country_in_it_the_old_guess_is_made() {
    for table in ["", "FR\t+4852+00220\tEurope/Paris\n"] {
        assert_eq!(zone_in(table, Some("dz"), 0.0, 100.0), "Africa/Algiers");
        assert_eq!(zone_in(table, Some("ma"), 34.0, -5.0), "Africa/Casablanca");
        assert_eq!(zone_in(table, Some("xx"), 36.75, 3.06), "Africa/Algiers");
        assert_eq!(zone_in(table, Some("xx"), 51.5, -0.1), SYSTEM_ZONE);
    }
}

#[test]
fn the_system_zone_comes_from_tz_or_the_localtime_link() {
    let link = Some("../usr/share/zoneinfo/Africa/Algiers");
    assert_eq!(system_time_zone_id(None, link), "Africa/Algiers");
    assert_eq!(
        system_time_zone_id(Some(":Europe/Paris"), link),
        "Europe/Paris"
    );
    assert_eq!(
        system_time_zone_id(Some("/usr/share/zoneinfo/posix/Asia/Tokyo"), link),
        "Asia/Tokyo"
    );
    // A POSIX rule is not an id the engine knows.
    assert_eq!(
        system_time_zone_id(Some("XYZ-1ABC"), link),
        "Africa/Algiers"
    );
    assert_eq!(system_time_zone_id(Some(""), None), "Etc/UTC");
    assert_eq!(system_time_zone_id(None, Some("/etc/unknown")), "Etc/UTC");
}

#[test]
fn requests_start_at_least_an_interval_apart() {
    assert_eq!(MIN_REQUEST_INTERVAL, Duration::from_millis(1100));
    let start = Instant::now();
    let after = |ms| start + Duration::from_millis(ms);
    let mut limiter = RateLimiter::default();

    assert_eq!(limiter.reserve(start), Duration::ZERO);
    assert_eq!(limiter.reserve(after(100)), Duration::from_millis(1000));
    // Queued behind the second request, which starts at 1100.
    assert_eq!(limiter.reserve(after(200)), Duration::from_millis(2000));
    assert_eq!(limiter.reserve(after(10_000)), Duration::ZERO);
    assert_eq!(limiter.reserve(after(11_100)), Duration::ZERO);
}

#[test]
fn a_picked_place_is_saved_active_and_survives_the_settings_file() {
    let mut settings = SettingsJson::create_default();
    let before = settings.locations.len();
    let place = parse(NORMAL).remove(0);

    let id = add_place(&mut settings, &place).unwrap();

    let json = SettingsJson::serialize(&SettingsJson::normalize(settings)).unwrap();
    let reloaded = SettingsJson::deserialize(&json).unwrap();
    assert_eq!(reloaded.locations.len(), before + 1);
    assert_eq!(reloaded.active_location_id, Some(id));
    let saved = reloaded.get_active_location().unwrap();
    assert_eq!(saved.display_name, "وهران, الجزائر");
    assert_eq!(saved.latitude, 35.697654);
    assert_eq!(saved.longitude, -0.633737);
    assert_eq!(saved.time_zone_id, "Africa/Algiers");
    assert_eq!(saved.country_code.as_deref(), Some("DZ"));
    assert_eq!(saved.source, LocationSource::PlaceSearch);
    assert_eq!(saved.friday_time_mode, FridayTimeMode::FollowDhuhr);
    assert!(saved.suppress_dhuhr_notifications_on_friday);
}

#[test]
fn a_place_without_a_country_is_saved_without_one() {
    let mut settings = SettingsJson::create_default();
    let mut place = parse(NORMAL).remove(2);
    place.country_code = None;

    add_place(&mut settings, &place).unwrap();

    assert_eq!(settings.get_active_location().unwrap().country_code, None);
}
