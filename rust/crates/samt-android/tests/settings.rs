//! `settings.*`: the desktop JSON schema, edited without losing what Android does not show.

mod common;

use common::{Home, data, error_of};
use serde_json::{Value, json};

#[test]
fn a_new_install_has_defaults_and_is_not_set_up() {
    let home = Home::new();
    let view = data("settings.get", json!({ "path": home.path() }));
    assert_eq!(view["setupCompleted"], false);
    assert_eq!(view["language"], "ar");
    assert_eq!(view["theme"], "system");
    assert_eq!(view["method"], "algeria");
    assert_eq!(view["asrMadhab"], "Standard");
    assert_eq!(view["hijriDayOffset"], 0);
    assert_eq!(view["locations"].as_array().unwrap().len(), 4);
    assert_eq!(view["activeLocationId"], view["locations"][0]["id"]);
}

#[test]
fn an_update_is_kept() {
    let home = Home::new();
    data(
        "settings.update",
        json!({ "path": home.path(), "language": "fr", "theme": "light",
                "setupCompleted": true, "hijriDayOffset": -2,
                "adjustments": { "Fajr": 2, "Isha": -5 } }),
    );
    let view = data("settings.get", json!({ "path": home.path() }));
    assert_eq!(view["language"], "fr");
    assert_eq!(view["theme"], "light");
    assert_eq!(view["setupCompleted"], true);
    assert_eq!(view["hijriDayOffset"], -2);
    assert_eq!(view["adjustments"], json!({ "Fajr": 2, "Isha": -5 }));
}

#[test]
fn unknown_desktop_fields_survive_a_change() {
    let home = Home::new();
    let desktop = json!({
        "schemaVersion": 1,
        "language": "es",
        "theme": "ramadan",
        "googleCalendarLink": { "enabled": true, "account": "x" },
        "somethingNew": [1, 2, 3],
        "locations": [{
            "id": "b1111111-1111-4111-8111-111111111111", "displayName": "Office",
            "latitude": 36.7, "longitude": 3.0,
            "timeZoneId": "W. Central Africa Standard Time", "countryCode": "DZ",
            "windowsOnly": "kept"
        }]
    });
    std::fs::write(home.path(), desktop.to_string()).unwrap();

    data(
        "settings.update",
        json!({ "path": home.path(), "hijriDayOffset": 1 }),
    );
    data(
        "settings.saveLocation",
        json!({ "path": home.path(), "id": "b1111111-1111-4111-8111-111111111111",
                "name": "Office 2", "latitude": "36.7", "longitude": "3.0",
                "timeZoneId": "W. Central Africa Standard Time", "countryCode": "DZ" }),
    );

    let file: Value = serde_json::from_str(&std::fs::read_to_string(home.path()).unwrap()).unwrap();
    assert_eq!(file["googleCalendarLink"], desktop["googleCalendarLink"]);
    assert_eq!(file["somethingNew"], desktop["somethingNew"]);
    assert_eq!(file["locations"][0]["windowsOnly"], "kept");
    assert_eq!(file["locations"][0]["displayName"], "Office 2");
    assert_eq!(file["language"], "es");
    assert_eq!(file["theme"], "ramadan");
}

#[test]
fn typed_coordinates_accept_arabic_digits_and_comma_and_find_the_time_zone() {
    let home = Home::new();
    let view = data(
        "settings.saveLocation",
        json!({ "path": home.path(), "name": "  تلمسان ", "latitude": "٣٤٫٨٨",
                "longitude": "-1,31" }),
    );
    let added = &view["locations"][4];
    assert_eq!(added["name"], "تلمسان");
    assert_eq!(added["latitude"], 34.88);
    assert_eq!(added["longitude"], -1.31);
    assert_eq!(added["timeZoneId"], "Africa/Algiers");
    assert_eq!(added["source"], "Manual");
    assert_eq!(view["activeLocationId"], added["id"]);
}

#[test]
fn bad_fields_are_refused_by_name_and_nothing_is_written() {
    let home = Home::new();
    for (field, args) in [
        (
            "latitude",
            json!({ "name": "a", "latitude": "91", "longitude": "1" }),
        ),
        (
            "longitude",
            json!({ "name": "a", "latitude": "1", "longitude": "abc" }),
        ),
        (
            "name",
            json!({ "name": " ", "latitude": "1", "longitude": "1" }),
        ),
    ] {
        let mut args = args;
        args["path"] = json!(home.path());
        assert_eq!(
            error_of("settings.saveLocation", args),
            format!("invalid_field:{field}")
        );
    }
    for (field, args) in [
        ("method", json!({ "method": "moon" })),
        ("theme", json!({ "theme": "pink" })),
        ("language", json!({ "language": "xx" })),
        ("asrMadhab", json!({ "asrMadhab": "Other" })),
        ("hijriDayOffset", json!({ "hijriDayOffset": 9 })),
        ("adjustments", json!({ "adjustments": { "Fajr": 500 } })),
        ("adjustments", json!({ "adjustments": { "Lunch": 1 } })),
    ] {
        let mut args = args;
        args["path"] = json!(home.path());
        assert_eq!(
            error_of("settings.update", args),
            format!("invalid_field:{field}")
        );
    }
    assert!(!std::path::Path::new(&home.path()).exists());
}

#[test]
fn gps_keeps_one_location_and_updates_it() {
    let home = Home::new();
    let first = data(
        "settings.useGps",
        json!({ "path": home.path(), "latitude": 31.62, "longitude": -2.22,
                "deviceTimeZone": "Europe/Paris", "name": "موقعي" }),
    );
    let second = data(
        "settings.useGps",
        json!({ "path": home.path(), "latitude": 35.70, "longitude": -0.63,
                "deviceTimeZone": "Europe/Paris", "name": "My location" }),
    );
    assert_eq!(first["locations"].as_array().unwrap().len(), 5);
    assert_eq!(second["locations"].as_array().unwrap().len(), 5);
    let gps = &second["locations"][4];
    assert_eq!(gps["source"], "Gps");
    assert_eq!(gps["name"], "My location");
    // The zone of the coordinates, not of the phone.
    assert_eq!(gps["timeZoneId"], "Africa/Algiers");
    assert_eq!(second["activeLocationId"], gps["id"]);
}

#[test]
fn locations_can_be_chosen_and_deleted_but_not_the_last_one() {
    let home = Home::new();
    let view = data("settings.get", json!({ "path": home.path() }));
    let ids: Vec<String> = view["locations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_string())
        .collect();
    let view = data(
        "settings.selectLocation",
        json!({ "path": home.path(), "id": ids[2] }),
    );
    assert_eq!(view["activeLocationId"], ids[2].as_str());
    for id in &ids[..3] {
        data(
            "settings.deleteLocation",
            json!({ "path": home.path(), "id": id }),
        );
    }
    assert_eq!(
        error_of(
            "settings.deleteLocation",
            json!({ "path": home.path(), "id": ids[3] })
        ),
        "last_location"
    );
    assert_eq!(
        error_of(
            "settings.selectLocation",
            json!({ "path": home.path(), "id": ids[0] })
        ),
        "unknown_location"
    );
}

#[test]
fn renaming_a_location_keeps_its_zone_and_country() {
    let home = Home::new();
    let added = data(
        "settings.saveLocation",
        json!({ "path": home.path(), "name": "Paris", "latitude": "48.8566123456",
                "longitude": "2.3522", "countryCode": "FR" }),
    )["locations"][4]
        .clone();
    assert_eq!(added["timeZoneId"], "Europe/Paris");
    let renamed = data(
        "settings.saveLocation",
        json!({ "path": home.path(), "id": added["id"], "name": "Home",
                "latitude": "48.856612", "longitude": "2.3522" }),
    )["locations"][4]
        .clone();
    assert_eq!(renamed["countryCode"], "FR");
    assert_eq!(renamed["timeZoneId"], "Europe/Paris");
}
