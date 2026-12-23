//! The location editor: validation, saving, deleting, and what a fixed Friday time does.

use chrono::{NaiveDate, NaiveTime};
use samt_core::location_form::{
    LocationDraft, LocationFormError, delete_location, upsert_location,
};
use samt_core::{
    AppSettings, FridayTimeMode, KnownLocations, LocationSource, NotificationPlanner,
    PlannedNotification, PlannedNotificationKind, PrayerEngine, PrayerEvent, PrayerSchedule,
    PrayerTimeline, SettingsJson,
};
use uuid::Uuid;

fn draft() -> LocationDraft {
    LocationDraft {
        name: "Tlemcen".into(),
        latitude: "34.8828".into(),
        longitude: "-1.3167".into(),
        ..LocationDraft::default()
    }
}

fn friday_draft() -> LocationDraft {
    LocationDraft {
        friday_mode: FridayTimeMode::FixedTime,
        fixed_friday_time: "13:30".into(),
        ..draft()
    }
}

/// Settings after adding `draft`, passed through `settings.json` as a restart would.
fn saved(draft: &LocationDraft) -> AppSettings {
    let mut settings = SettingsJson::create_default();
    upsert_location(&mut settings, None, draft.validate().unwrap());
    let json = SettingsJson::serialize(&SettingsJson::normalize(settings)).unwrap();
    SettingsJson::deserialize(&json).unwrap()
}

fn schedule(settings: &AppSettings, date: NaiveDate) -> PrayerSchedule {
    let location = settings.get_active_location().unwrap();
    let tz =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    PrayerEngine::calculate(
        date,
        location,
        &settings.get_active_calculation_profile(),
        Some(tz),
    )
}

fn friday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()
}

fn thursday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()
}

fn hm(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

/// Every adhan alert of the day, planned from just before it.
fn starts(settings: &AppSettings, date: NaiveDate) -> Vec<PlannedNotification> {
    let location = settings.get_active_location().unwrap();
    let sched = schedule(settings, date);
    let before_day = sched.get(PrayerEvent::Fajr).unwrap() - chrono::TimeDelta::hours(2);
    NotificationPlanner::plan(
        &sched,
        &settings.notification_rules,
        before_day,
        location.suppress_dhuhr_notifications_on_friday,
    )
    .into_iter()
    .filter(|n| n.kind == PlannedNotificationKind::PrayerStart)
    .collect()
}

#[test]
fn fixed_friday_time_is_in_the_schedule_on_a_friday_only() {
    let settings = saved(&friday_draft());
    let sched = schedule(&settings, friday());
    assert_eq!(sched.get(PrayerEvent::Jumuah).unwrap().time(), hm(13, 30));
    assert_ne!(sched.get(PrayerEvent::Dhuhr).unwrap().time(), hm(13, 30));
    assert!(
        schedule(&settings, thursday())
            .get(PrayerEvent::Jumuah)
            .is_none()
    );

    let eleven = sched.get(PrayerEvent::Sunrise).unwrap();
    let next = PrayerTimeline::get_next(&sched, eleven).unwrap();
    assert_eq!(next.event, PrayerEvent::Jumuah);
    assert_eq!(next.time.time(), hm(13, 30));
}

#[test]
fn following_dhuhr_puts_jumuah_at_dhuhr() {
    let settings = saved(&draft());
    let sched = schedule(&settings, friday());
    assert_eq!(
        sched.get(PrayerEvent::Jumuah),
        sched.get(PrayerEvent::Dhuhr)
    );
}

#[test]
fn dhuhr_alert_is_replaced_by_jumuah_on_friday_when_suppressed() {
    let settings = saved(&friday_draft());
    let day = starts(&settings, friday());
    assert!(day.iter().all(|n| n.prayer != PrayerEvent::Dhuhr));
    let jumuah = day
        .iter()
        .find(|n| n.prayer == PrayerEvent::Jumuah)
        .unwrap();
    assert_eq!(jumuah.fire_at.time(), hm(13, 30));
    assert!(
        starts(&settings, thursday())
            .iter()
            .any(|n| n.prayer == PrayerEvent::Dhuhr)
    );
}

#[test]
fn dhuhr_alert_stays_on_friday_when_not_suppressed() {
    let settings = saved(&LocationDraft {
        suppress_dhuhr_on_friday: false,
        ..friday_draft()
    });
    let day = starts(&settings, friday());
    let dhuhr = day.iter().find(|n| n.prayer == PrayerEvent::Dhuhr).unwrap();
    assert_eq!(
        Some(dhuhr.fire_at),
        schedule(&settings, friday()).get(PrayerEvent::Dhuhr)
    );
}

#[test]
fn a_new_location_is_manual_active_and_carries_its_country() {
    let settings = saved(&friday_draft());
    let added = settings.get_active_location().unwrap();
    assert_eq!(added.display_name, "Tlemcen");
    assert_eq!(added.source, LocationSource::Manual);
    assert_eq!(added.country_code.as_deref(), Some("DZ"));
    assert_eq!(added.friday_time_mode, FridayTimeMode::FixedTime);
    assert_eq!(added.fixed_friday_local_time, Some(hm(13, 30)));
    assert!(added.suppress_dhuhr_notifications_on_friday);
    assert_eq!(
        settings.locations.len(),
        SettingsJson::create_default().locations.len() + 1
    );
}

#[test]
fn settings_json_keeps_the_windows_shape() {
    let settings = saved(&friday_draft());
    let json: serde_json::Value =
        serde_json::from_str(&SettingsJson::serialize(&settings).unwrap()).unwrap();
    let added = json["locations"].as_array().unwrap().last().unwrap();
    assert_eq!(added["fridayTimeMode"], "FixedTime");
    assert_eq!(added["fixedFridayLocalTime"], "13:30:00");
    assert_eq!(added["suppressDhuhrNotificationsOnFriday"], true);
    assert_eq!(added["countryCode"], "DZ");
    assert_eq!(added["source"], "Manual");
}

#[test]
fn editing_updates_in_place_and_keeps_what_the_form_does_not_show() {
    let mut settings = SettingsJson::create_default();
    let kennadsa = settings.locations[0].id;
    settings.locations[0].altitude_meters = Some(700.0);
    settings.locations[0]
        .extra
        .insert("future".into(), serde_json::json!(1));
    settings.active_location_id = Some(settings.locations[2].id);
    let count = settings.locations.len();

    let mut edit = LocationDraft::from_profile(&settings.locations[0]);
    edit.name = "Home".into();
    let id = upsert_location(&mut settings, Some(kennadsa), edit.validate().unwrap());

    assert_eq!(id, kennadsa);
    assert_eq!(settings.locations.len(), count);
    let loc = &settings.locations[0];
    assert_eq!(loc.id, kennadsa);
    assert_eq!(loc.display_name, "Home");
    assert_eq!(loc.source, LocationSource::Manual);
    assert_eq!(loc.altitude_meters, Some(700.0));
    assert_eq!(loc.extra["future"], 1);
    assert_eq!(settings.active_location_id, Some(kennadsa));
}

#[test]
fn saving_an_unchanged_location_keeps_its_values() {
    let mut original = KnownLocations::kennadsa();
    original.friday_time_mode = FridayTimeMode::FixedTime;
    original.fixed_friday_local_time = Some(hm(12, 45));
    original.suppress_dhuhr_notifications_on_friday = false;

    let form = LocationDraft::from_profile(&original);
    assert_eq!(form.latitude, "31.5569");
    assert_eq!(form.longitude, "-2.4181");
    assert_eq!(form.fixed_friday_time, "12:45");

    let mut again = form.validate().unwrap();
    again.id = original.id;
    again.source = original.source;
    assert_eq!(again, original);
}

#[test]
fn a_location_without_a_country_or_friday_time_loads_with_blank_and_default() {
    let mut old = KnownLocations::kennadsa();
    old.country_code = None;
    let form = LocationDraft::from_profile(&old);
    assert_eq!(form.country_code, "");
    assert_eq!(form.fixed_friday_time, "13:00");
    assert_eq!(form.validate().unwrap().country_code, None);
}

#[test]
fn an_edit_of_a_location_that_is_gone_adds_it() {
    let mut settings = SettingsJson::create_default();
    let count = settings.locations.len();
    let gone = Uuid::new_v4();
    let id = upsert_location(&mut settings, Some(gone), draft().validate().unwrap());
    assert_ne!(id, gone);
    assert_eq!(settings.locations.len(), count + 1);
    assert_eq!(settings.active_location_id, Some(id));
}

#[test]
fn any_location_can_be_deleted_except_the_last() {
    let mut settings = SettingsJson::create_default();
    let ids: Vec<Uuid> = settings.locations.iter().map(|l| l.id).collect();
    settings.active_location_id = Some(ids[1]);

    // Not the active one: the choice stays.
    assert!(delete_location(&mut settings, ids[0]));
    assert_eq!(settings.active_location_id, Some(ids[1]));
    // The active one: another takes its place.
    assert!(delete_location(&mut settings, ids[1]));
    assert_eq!(settings.active_location_id, Some(ids[2]));
    assert!(!delete_location(&mut settings, Uuid::new_v4()));

    assert!(delete_location(&mut settings, ids[3]));
    assert!(!delete_location(&mut settings, ids[2]));
    assert_eq!(settings.locations.len(), 1);
}

fn error_of(change: impl FnOnce(&mut LocationDraft)) -> Option<LocationFormError> {
    let mut form = friday_draft();
    change(&mut form);
    form.validate().err()
}

#[test]
fn bad_fields_are_refused() {
    use LocationFormError as E;
    assert_eq!(error_of(|_| {}), None);
    assert_eq!(error_of(|f| f.name = "  ".into()), Some(E::Name));
    for bad in ["", "90.1", "-91", "nan", "inf", "31,5", "north"] {
        assert_eq!(
            error_of(|f| f.latitude = bad.into()),
            Some(E::Latitude),
            "{bad}"
        );
    }
    for bad in ["", "180.5", "-181", "NaN"] {
        assert_eq!(
            error_of(|f| f.longitude = bad.into()),
            Some(E::Longitude),
            "{bad}"
        );
    }
    for bad in ["", "Africa/Nowhere", "Mars Standard Time", "Algiers"] {
        assert_eq!(
            error_of(|f| f.time_zone_id = bad.into()),
            Some(E::TimeZone),
            "{bad}"
        );
    }
    for bad in ["", "25:00", "13:60", "13h30", "1330", "13"] {
        assert_eq!(
            error_of(|f| f.fixed_friday_time = bad.into()),
            Some(E::FridayTime),
            "{bad}"
        );
    }
    for bad in ["D", "DZA", "1Z"] {
        assert_eq!(
            error_of(|f| f.country_code = bad.into()),
            Some(E::CountryCode),
            "{bad}"
        );
    }
}

#[test]
fn good_fields_are_accepted() {
    for zone in [
        "Africa/Algiers",
        "UTC",
        "W. Central Africa Standard Time",
        "Arab Standard Time",
    ] {
        assert_eq!(error_of(|f| f.time_zone_id = zone.into()), None, "{zone}");
    }
    let form = LocationDraft {
        name: " Oran ".into(),
        latitude: "٣٥.٧".into(),
        longitude: " -0.63 ".into(),
        country_code: " dz ".into(),
        fixed_friday_time: "۹:۰۵".into(),
        ..friday_draft()
    };
    let loc = form.validate().unwrap();
    assert_eq!(loc.display_name, "Oran");
    assert_eq!(loc.latitude, 35.7);
    assert_eq!(loc.longitude, -0.63);
    assert_eq!(loc.country_code.as_deref(), Some("DZ"));
    assert_eq!(loc.fixed_friday_local_time, Some(hm(9, 5)));
}

#[test]
fn the_friday_time_is_ignored_when_following_dhuhr() {
    let form = LocationDraft {
        fixed_friday_time: "nonsense".into(),
        ..draft()
    };
    assert_eq!(form.validate().unwrap().fixed_friday_local_time, None);
}

#[test]
fn an_arabic_decimal_mark_is_read_in_coordinates() {
    let typed = LocationDraft {
        latitude: "٣١٫٥٥٦٩".into(),
        longitude: "-٢٫٤١٨١".into(),
        ..draft()
    };
    let profile = typed.validate().unwrap();
    assert_eq!(profile.latitude, 31.5569);
    assert_eq!(profile.longitude, -2.4181);
}
