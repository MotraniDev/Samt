//! `alerts.get` and `alerts.update`: the alert choices of `settings.json`.

mod common;

use common::{Home, data, error_of};
use serde_json::{Value, json};

fn get(home: &Home) -> Value {
    data("alerts.get", json!({ "path": home.path() }))
}

fn update(home: &Home, mut change: Value) -> Value {
    change["path"] = json!(home.path());
    data("alerts.update", change)
}

fn refused(home: &Home, mut change: Value) -> String {
    change["path"] = json!(home.path());
    error_of("alerts.update", change)
}

fn file(home: &Home) -> Value {
    serde_json::from_str(&std::fs::read_to_string(home.path()).unwrap()).unwrap()
}

const FIVE: [&str; 5] = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];

#[test]
fn a_new_install_has_the_desktop_defaults() {
    let home = Home::new();
    let choices = get(&home);
    assert_eq!(
        choices["atPrayer"],
        json!({ "enabled": true, "prayers": FIVE, "sound": true, "banner": true })
    );
    assert_eq!(
        choices["before"],
        json!({
            "enabled": true, "prayers": FIVE, "sound": false, "banner": true,
            "minutes": 15, "prayerMinutes": { "Fajr": 30 },
        })
    );
    assert_eq!(choices["adhanSound"], "adhan-alaqsa");
    assert_eq!(choices["preAlertSound"], "phrase-takbir");
    assert_eq!(choices["volume"], 100);
    assert_eq!(choices["muted"], false);
    assert_eq!(choices["showMissed"], true);
    assert_eq!(
        choices["friday"],
        json!({ "fixedTime": null, "suppressDhuhr": true })
    );
    assert_eq!(
        choices["adhkar"],
        json!({
            "enabled": false, "morning": true, "morningTime": "06:00",
            "evening": true, "eveningTime": "17:00",
        })
    );
}

#[test]
fn a_prayer_can_be_switched_off_on_one_side_only() {
    let home = Home::new();
    update(
        &home,
        json!({ "atPrayer": { "prayers": { "Asr": false } } }),
    );
    let choices = get(&home);
    assert_eq!(
        choices["atPrayer"]["prayers"],
        json!(["Fajr", "Dhuhr", "Maghrib", "Isha"])
    );
    assert_eq!(choices["before"]["prayers"], json!(FIVE));

    update(&home, json!({ "atPrayer": { "prayers": { "Asr": true } } }));
    assert_eq!(get(&home)["atPrayer"]["prayers"], json!(FIVE));
}

#[test]
fn a_card_is_switched_off_and_on_again() {
    let home = Home::new();
    let off = update(&home, json!({ "before": { "enabled": false } }));
    assert_eq!(off["before"]["enabled"], false);
    assert_eq!(off["before"]["prayerMinutes"], json!({ "Fajr": 30 }));
    assert_eq!(off["atPrayer"]["enabled"], true);

    let on = update(&home, json!({ "before": { "enabled": true } }));
    assert_eq!(on["before"]["enabled"], true);
    assert_eq!(on["before"]["prayers"], json!(FIVE));
}

#[test]
fn minutes_before_the_prayer_and_the_fajr_exception() {
    let home = Home::new();
    let choices = update(&home, json!({ "before": { "minutes": 10 } }));
    assert_eq!(choices["before"]["minutes"], 10);
    assert_eq!(choices["before"]["prayerMinutes"], json!({ "Fajr": 30 }));

    let choices = update(
        &home,
        json!({ "before": { "prayerMinutes": { "Fajr": null, "Isha": 20 } } }),
    );
    assert_eq!(choices["before"]["prayerMinutes"], json!({ "Isha": 20 }));
    assert_eq!(get(&home)["before"], choices["before"]);
}

#[test]
fn channels_keep_the_desktop_bits() {
    let home = Home::new();
    update(&home, json!({ "atPrayer": { "sound": false } }));
    assert_eq!(get(&home)["atPrayer"]["sound"], false);
    assert_eq!(get(&home)["atPrayer"]["banner"], true);
    // The notification of the desktop stays on.
    assert_eq!(
        file(&home)["notificationRules"][0]["channels"],
        "WindowsToast, Overlay"
    );

    // With neither sound nor banner the alert is still a notification.
    let choices = update(&home, json!({ "atPrayer": { "banner": false } }));
    assert_eq!(choices["atPrayer"]["sound"], false);
    assert_eq!(choices["atPrayer"]["banner"], false);
    assert_eq!(choices["atPrayer"]["enabled"], true);
    assert_eq!(
        file(&home)["notificationRules"][0]["channels"],
        "WindowsToast"
    );
}

#[test]
fn sounds_volume_mute_and_missed_are_saved() {
    let home = Home::new();
    let choices = update(
        &home,
        json!({
            "adhanSound": "adhan-egypt",
            "preAlertSound": "soft-tone",
            "volume": 40,
            "muted": true,
            "showMissed": false,
        }),
    );
    assert_eq!(choices, get(&home));
    assert_eq!(choices["adhanSound"], "adhan-egypt");
    assert_eq!(choices["preAlertSound"], "soft-tone");
    assert_eq!(choices["volume"], 40);
    assert_eq!(choices["muted"], true);
    assert_eq!(choices["showMissed"], false);
    assert_eq!(file(&home)["adhanSoundId"], "adhan-egypt");
    assert_eq!(file(&home)["showMissedAlertOnResume"], false);
}

#[test]
fn friday_rules_belong_to_the_active_location() {
    let home = Home::new();
    let choices = update(
        &home,
        json!({ "friday": { "fixedTime": "13:15", "suppressDhuhr": false } }),
    );
    assert_eq!(
        choices["friday"],
        json!({ "fixedTime": "13:15", "suppressDhuhr": false })
    );
    let locations = file(&home)["locations"].clone();
    assert_eq!(locations[0]["fridayTimeMode"], "FixedTime");
    assert_eq!(locations[0]["fixedFridayLocalTime"], "13:15:00");
    assert_eq!(locations[1]["fridayTimeMode"], "FollowDhuhr");

    // An empty time follows Dhuhr again.
    let choices = update(&home, json!({ "friday": { "fixedTime": "" } }));
    assert_eq!(
        choices["friday"],
        json!({ "fixedTime": null, "suppressDhuhr": false })
    );
}

#[test]
fn adhkar_reminders_use_the_desktop_fields() {
    let home = Home::new();
    let choices = update(
        &home,
        json!({ "adhkar": { "enabled": true, "evening": false, "morningTime": "5:45" } }),
    );
    assert_eq!(
        choices["adhkar"],
        json!({
            "enabled": true, "morning": true, "morningTime": "05:45",
            "evening": false, "eveningTime": "17:00",
        })
    );
    assert_eq!(file(&home)["adhkarRemindersEnabled"], true);
    assert_eq!(file(&home)["adhkarMorningTime"], "05:45");
}

#[test]
fn a_refused_change_writes_nothing() {
    let home = Home::new();
    update(&home, json!({ "volume": 50 }));
    let before = file(&home);
    for (change, field) in [
        (json!({ "volume": 101 }), "volume"),
        (json!({ "adhanSound": "phrase-takbir" }), "adhanSound"),
        (json!({ "preAlertSound": "adhan-egypt" }), "preAlertSound"),
        (json!({ "before": { "minutes": 181 } }), "minutes"),
        (
            json!({ "before": { "prayerMinutes": { "Fajr": 0 } } }),
            "prayerMinutes",
        ),
        (
            json!({ "atPrayer": { "prayers": { "Sunrise": true } } }),
            "prayers",
        ),
        (json!({ "friday": { "fixedTime": "25:00" } }), "fridayTime"),
        (json!({ "adhkar": { "eveningTime": "soon" } }), "adhkarTime"),
        // The good half of a request is not saved either.
        (json!({ "muted": true, "volume": -1 }), "volume"),
    ] {
        assert_eq!(refused(&home, change), format!("invalid_field:{field}"));
    }
    assert_eq!(file(&home), before);
}

#[test]
fn a_change_of_sound_leaves_the_rules_of_the_file_alone() {
    let home = Home::new();
    update(&home, json!({ "volume": 90 }));
    let mut written = file(&home);
    written["notificationRules"][0]["windowsOnly"] = json!(7);
    written["googleCalendarLink"] = json!({ "a": 1 });
    std::fs::write(home.path(), written.to_string()).unwrap();

    update(&home, json!({ "adhanSound": "adhan-egypt" }));
    assert_eq!(
        file(&home)["notificationRules"],
        written["notificationRules"]
    );
    assert_eq!(file(&home)["googleCalendarLink"], json!({ "a": 1 }));

    // Editing the rules keeps what this app does not know about them.
    update(&home, json!({ "before": { "minutes": 20 } }));
    assert_eq!(file(&home)["notificationRules"][0]["windowsOnly"], 7);
}
