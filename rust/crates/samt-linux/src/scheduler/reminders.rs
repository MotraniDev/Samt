//! Special-day and user calendar reminders: collected under the lock, sent
//! after it is released.

use chrono::{DateTime, FixedOffset, TimeDelta};
use chrono_tz::Tz;
use samt_core::{
    AppSettings, CalendarReminderDelivery, SpecialDayReminderPlanner, UserCalendarReminderPlanner,
};

use super::{RuntimeController, SharedRuntime};
use crate::i18n;
use crate::notify;

/// Reminders found by one tick, waiting to be sent.
#[derive(Default)]
pub(super) struct DueReminders {
    /// Title and body.
    special: Vec<(String, String)>,
    /// Title, note, whether to chime, and the settings of that moment.
    user: Vec<(String, String, bool, AppSettings)>,
}

/// Mark the reminders that fell due while suspended. The caller holds the lock.
pub(super) fn collect_missed(
    st: &mut SharedRuntime,
    now_fixed: DateTime<FixedOffset>,
    prev_fixed: DateTime<FixedOffset>,
    tz: Tz,
    due: &mut DueReminders,
) {
    for item in SpecialDayReminderPlanner::plan_missed(
        now_fixed,
        prev_fixed,
        &st.settings,
        tz,
        Some(TimeDelta::minutes(2)),
        None,
    ) {
        if st.fired_ids.insert(item.id) && !st.muted {
            let names: Vec<&str> = item
                .display_keys
                .iter()
                .map(|k| i18n::t(&st.settings.language, k))
                .collect();
            due.special.push((
                i18n::t(&st.settings.language, "notify.special_title").to_string(),
                names.join(" · "),
            ));
        }
    }
    for item in UserCalendarReminderPlanner::plan_missed(
        now_fixed,
        prev_fixed,
        &st.settings,
        tz,
        Some(TimeDelta::minutes(2)),
    ) {
        if st.fired_ids.insert(item.id) && !st.muted {
            due.user
                .push((item.title, item.note, false, st.settings.clone()));
        }
    }
}

/// The reminders due now. The caller holds the lock.
pub(super) fn collect_due(
    st: &mut SharedRuntime,
    window_start: DateTime<FixedOffset>,
    now_fixed: DateTime<FixedOffset>,
    tz: Tz,
    due: &mut DueReminders,
) {
    // Special-day reminders (sibling planner, toast-only).
    for item in SpecialDayReminderPlanner::plan(window_start, &st.settings, tz, None) {
        if item.fire_at <= now_fixed && st.fired_ids.insert(item.id) {
            let names: Vec<&str> = item
                .display_keys
                .iter()
                .map(|k| i18n::t(&st.settings.language, k))
                .collect();
            due.special.push((
                i18n::t(&st.settings.language, "notify.special_title").to_string(),
                names.join(" · "),
            ));
        }
    }

    // User calendar reminders.
    let play_sound = st
        .settings
        .calendar_reminder_delivery
        .contains(CalendarReminderDelivery::SOUND);
    for item in UserCalendarReminderPlanner::plan(window_start, &st.settings, tz) {
        if item.fire_at <= now_fixed && st.fired_ids.insert(item.id) {
            due.user
                .push((item.title, item.note, play_sound, st.settings.clone()));
        }
    }
}

impl RuntimeController {
    /// Send what was collected. Must be called without the lock held.
    pub(super) fn deliver_reminders(&self, due: DueReminders) {
        for (title, body) in due.special {
            notify::send_notification(&title, &body, 1, 15_000);
        }
        for (title, note, play_sound, settings) in due.user {
            let body = if note.is_empty() {
                i18n::t(&settings.language, "notify.user_reminder_title").to_string()
            } else {
                note
            };
            notify::send_notification(&title, &body, 1, 15_000);
            // A reminder chime never talks over an Adhan.
            if play_sound && self.inner.lock().unwrap().alert_playback.is_none() {
                self.audio
                    .play_sound_id(&settings.pre_alert_sound_id, &settings);
            }
        }
    }
}
