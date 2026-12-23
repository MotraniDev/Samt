//! What editing and delivery settings rely on in the core.

use chrono::{NaiveDate, TimeZone};
use samt_core::{
    CalendarReminderDelivery, SettingsJson, UserCalendarReminder, UserCalendarReminderPlanner,
};
use uuid::Uuid;

fn reminder(time: &str, repeat_count: i32, interval_minutes: i32) -> UserCalendarReminder {
    UserCalendarReminder {
        id: Uuid::from_u128(1),
        title: "t".into(),
        note: String::new(),
        civil_date: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
        time: time.into(),
        repeat_count,
        interval_minutes,
        enabled: true,
        google_event_id: None,
        local_updated_utc: None,
        last_synced_utc: None,
        extra: Default::default(),
    }
}

#[test]
fn delivery_flags_round_trip_the_windows_strings() {
    let cases = [
        (1, "WindowsNotification"),
        (2, "Sound"),
        (3, "WindowsNotification, Sound"),
        (4, "SilentWindow"),
        (5, "WindowsNotification, SilentWindow"),
        (6, "Sound, SilentWindow"),
        (7, "WindowsNotification, Sound, SilentWindow"),
    ];
    for (bits, windows) in cases {
        let mut settings = SettingsJson::create_default();
        settings.calendar_reminder_delivery = CalendarReminderDelivery::from_bits_truncate(bits);
        let json = SettingsJson::serialize(&SettingsJson::normalize(settings)).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["calendarReminderDelivery"], windows);
        let back = SettingsJson::deserialize(&json).unwrap();
        assert_eq!(back.calendar_reminder_delivery.bits(), bits);
    }
}

#[test]
fn no_delivery_channel_is_stored_as_notification() {
    let mut settings = SettingsJson::create_default();
    settings.calendar_reminder_delivery = CalendarReminderDelivery::NONE;
    assert_eq!(
        SettingsJson::normalize(settings).calendar_reminder_delivery,
        CalendarReminderDelivery::WINDOWS_NOTIFICATION
    );
}

#[test]
fn stored_reminders_are_clamped_and_keep_unknown_fields() {
    let mut settings = SettingsJson::create_default();
    let mut item = reminder("7:05", 99, -1);
    item.extra.insert("color".into(), "red".into());
    settings.user_calendar_reminders.push(item);

    let json = SettingsJson::serialize(&SettingsJson::normalize(settings)).unwrap();
    let back = SettingsJson::deserialize(&json).unwrap();
    let stored = &back.user_calendar_reminders[0];
    assert_eq!(stored.time, "07:05");
    assert_eq!((stored.repeat_count, stored.interval_minutes), (20, 5));
    assert_eq!(stored.extra["color"], "red");
}

/// The planned id names the reminder and the occurrence, not the time, so
/// whoever remembers fired ids must add the fire time to let an edit ring again.
#[test]
fn planned_ids_do_not_change_when_the_time_is_edited() {
    let tz = chrono_tz::Africa::Algiers;
    let now = tz
        .with_ymd_and_hms(2026, 12, 25, 8, 0, 0)
        .unwrap()
        .fixed_offset();
    let plan = |time: &str| {
        let mut settings = SettingsJson::create_default();
        settings.user_calendar_reminders.push(reminder(time, 2, 5));
        UserCalendarReminderPlanner::plan(now, &settings, tz)
    };
    let (before, after) = (plan("09:00"), plan("10:00"));
    assert_eq!(before.len(), 2);
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a.id, b.id);
        assert_ne!(a.fire_at, b.fire_at);
    }
}
