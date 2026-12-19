use std::collections::HashMap;

use samt_core::LatinDigits;
use zbus::blocking::Connection;
use zbus::zvariant::Value;

/// Send a desktop notification via `org.freedesktop.Notifications.Notify`.
/// Fails softly when session D-Bus is unavailable (e.g. headless snapshots).
pub fn send_notification(summary: &str, body: &str, urgency: u8, timeout_ms: i32) {
    let summary = LatinDigits::ensure_latin(summary);
    let body = LatinDigits::ensure_latin(body);

    let Ok(conn) = Connection::session() else {
        eprintln!("samt-linux: session D-Bus unavailable; skipped notification: {summary}");
        return;
    };

    let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
    hints.insert("urgency", Value::U8(urgency));

    let actions: Vec<&str> = Vec::new();
    let res = conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "SAMT",
            0u32,
            "samt",
            summary.as_str(),
            body.as_str(),
            actions,
            hints,
            timeout_ms,
        ),
    );

    if let Err(err) = res {
        eprintln!("samt-linux: D-Bus notification failed ({err})");
    }
}

pub fn send_prayer_alert(title: &str, body: &str, is_prayer_start: bool) {
    let urgency = if is_prayer_start { 2 } else { 1 };
    let timeout_ms = if is_prayer_start { 15_000 } else { 10_000 };
    send_notification(title, body, urgency, timeout_ms);
}

pub fn send_missed_summary(title: &str, lines: &[String]) {
    let body = lines.join("\n");
    send_notification(title, &body, 1, 15_000);
}
