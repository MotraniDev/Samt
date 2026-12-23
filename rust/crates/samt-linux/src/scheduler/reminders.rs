//! Special-day and user calendar reminders: collected under the lock, sent
//! after it is released.

use std::collections::HashSet;
use std::time::Instant;

use chrono::{DateTime, FixedOffset, TimeDelta};
use chrono_tz::Tz;
use samt_core::{
    AppSettings, BuiltInSoundIds, CalendarReminderDelivery, LatinDigits,
    PlannedUserCalendarReminder, SpecialDayReminderPlanner, UserCalendarReminderPlanner,
};
use uuid::Uuid;

use super::{RuntimeController, SharedRuntime};
use crate::audio::AudioController;
use crate::i18n;
use crate::notify;
use crate::popup::{self, ReminderCard};

/// Reminders found by one tick, waiting to be sent.
#[derive(Default)]
pub(super) struct DueReminders {
    /// Title and body.
    special: Vec<(String, String)>,
    user: Vec<UserDue>,
}

struct UserDue {
    reminder_id: Uuid,
    title: String,
    note: String,
    /// The reminder's local time, `HH:MM`.
    time: String,
    /// It fell due while the computer was suspended.
    missed: bool,
    /// The settings of the moment it was found.
    settings: AppSettings,
}

impl UserDue {
    fn new(item: PlannedUserCalendarReminder, missed: bool, settings: &AppSettings) -> Self {
        Self {
            reminder_id: item.reminder_id,
            title: item.title,
            note: item.note,
            time: LatinDigits::time_hm(item.fire_at),
            missed,
            settings: settings.clone(),
        }
    }
}

/// What marks a user reminder as fired today. It includes the time, so a
/// reminder moved later the same day rings again.
fn fired_key(item: &PlannedUserCalendarReminder) -> String {
    format!("{}-{}", item.id, item.fire_at.format("%H%M"))
}

/// Mark the reminders that fell due while suspended. The caller holds the lock.
pub(super) fn collect_missed(
    st: &mut SharedRuntime,
    now_fixed: DateTime<FixedOffset>,
    prev_fixed: DateTime<FixedOffset>,
    tz: Tz,
    due: &mut DueReminders,
) {
    let grace = TimeDelta::minutes(2);
    for item in SpecialDayReminderPlanner::plan_missed(
        now_fixed,
        prev_fixed,
        &st.settings,
        tz,
        Some(grace),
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
    // Only the latest repeat of each reminder is worth telling.
    let mut latest: Vec<PlannedUserCalendarReminder> = Vec::new();
    for item in UserCalendarReminderPlanner::plan_missed(
        now_fixed,
        prev_fixed,
        &st.settings,
        tz,
        Some(grace),
    ) {
        if st.fired_ids.insert(fired_key(&item)) {
            latest.retain(|other| other.reminder_id != item.reminder_id);
            latest.push(item);
        }
    }
    // Under Mute these are still told: `deliver` only keeps them quiet.
    due.user.extend(
        latest
            .into_iter()
            .map(|item| UserDue::new(item, true, &st.settings)),
    );
    // Those due within the grace period are on time, not missed.
    collect_due(st, prev_fixed.max(now_fixed - grace), now_fixed, tz, due);
}

/// The reminders due now. The caller holds the lock.
///
/// The planners list the civil day of the time they are given, so a window that opens before
/// midnight would never reach a 00:00 reminder: the day of `now_fixed` is listed too, and
/// `fired_ids` drops what both lists name.
pub(super) fn collect_due(
    st: &mut SharedRuntime,
    window_start: DateTime<FixedOffset>,
    now_fixed: DateTime<FixedOffset>,
    tz: Tz,
    due: &mut DueReminders,
) {
    let no_grace = Some(TimeDelta::zero());
    // Special-day reminders (sibling planner, toast-only). Mute holds them back.
    if !st.muted {
        let mut items = SpecialDayReminderPlanner::plan(window_start, &st.settings, tz, None);
        items.extend(SpecialDayReminderPlanner::plan_missed(
            now_fixed,
            window_start,
            &st.settings,
            tz,
            no_grace,
            None,
        ));
        for item in items {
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
    }

    // User calendar reminders.
    let mut items = UserCalendarReminderPlanner::plan(window_start, &st.settings, tz);
    items.extend(UserCalendarReminderPlanner::plan_missed(
        now_fixed,
        window_start,
        &st.settings,
        tz,
        no_grace,
    ));
    for item in items {
        if item.fire_at <= now_fixed && st.fired_ids.insert(fired_key(&item)) {
            due.user.push(UserDue::new(item, false, &st.settings));
        }
    }
}

/// Where reminders go: the desktop, or a recorder in tests.
trait Outlet {
    fn notify(&mut self, title: &str, body: &str);
    fn chime(&mut self, settings: &AppSettings);
    fn popup(&mut self, card: ReminderCard);
}

/// A user reminder's notification text, as on Windows: the note and the time.
fn body_of(note: &str, time: &str) -> String {
    if note.is_empty() {
        time.to_string()
    } else {
        format!("{note} · {time}")
    }
}

/// Send each reminder the ways its settings ask for. `muted` is the global
/// Mute; `alert_sounding` means an Adhan (or its pre-alert) is being heard.
fn deliver(due: DueReminders, muted: bool, alert_sounding: bool, out: &mut impl Outlet) {
    for (title, body) in due.special {
        out.notify(&title, &body);
    }
    let mut chimed = false;
    for reminder in due.user {
        let body = body_of(&reminder.note, &reminder.time);
        // Catching up after sleep is one quiet notification, never a late chime.
        if reminder.missed {
            out.notify(&reminder.title, &body);
            continue;
        }

        let mut delivery = reminder.settings.calendar_reminder_delivery;
        if delivery == CalendarReminderDelivery::NONE {
            delivery = CalendarReminderDelivery::WINDOWS_NOTIFICATION;
        }
        let window = delivery.contains(CalendarReminderDelivery::SILENT_WINDOW);
        let mut toast = delivery.contains(CalendarReminderDelivery::WINDOWS_NOTIFICATION);
        if delivery.contains(CalendarReminderDelivery::SOUND) {
            let silent = reminder.settings.pre_alert_sound_id == BuiltInSoundIds::SILENT;
            if silent || muted || alert_sounding {
                // Sound was the only way: don't lose the reminder.
                toast |= !window;
            } else if !chimed {
                out.chime(&reminder.settings);
                chimed = true;
            }
        }
        if toast {
            out.notify(&reminder.title, &body);
        }
        if window {
            out.popup(ReminderCard {
                reminder_id: reminder.reminder_id,
                title: reminder.title,
                note: reminder.note,
                time_label: reminder.time,
                notified: toast,
            });
        }
    }
}

fn send(title: &str, body: &str) {
    notify::send_notification(title, body, 1, 15_000);
}

struct Desktop<'a> {
    audio: &'a AudioController,
    cards: Vec<ReminderCard>,
}

impl Outlet for Desktop<'_> {
    fn notify(&mut self, title: &str, body: &str) {
        send(title, body);
    }

    fn chime(&mut self, settings: &AppSettings) {
        self.audio
            .play_sound_id(&settings.pre_alert_sound_id, settings);
    }

    fn popup(&mut self, card: ReminderCard) {
        self.cards.push(card);
    }
}

impl RuntimeController {
    /// Send what was collected and keep the pop-up's clock. Called once a
    /// second, without the lock held.
    pub(super) fn deliver_reminders(&self, due: DueReminders) {
        let (muted, playback) = {
            let st = self.inner.lock().unwrap();
            (st.muted, st.alert_playback)
        };
        let alert_sounding = playback.is_some_and(|id| self.audio.is_playing(id));
        let mut desktop = Desktop {
            audio: &self.audio,
            cards: Vec::new(),
        };
        deliver(due, muted, alert_sounding, &mut desktop);
        let cards = desktop.cards;

        if cards.is_empty() && popup::is_idle() {
            return;
        }
        let (language, theme, saved) = {
            let st = self.inner.lock().unwrap();
            let saved: HashSet<Uuid> = st
                .settings
                .user_calendar_reminders
                .iter()
                .map(|r| r.id)
                .collect();
            (
                st.settings.language.clone(),
                st.settings.theme.clone(),
                saved,
            )
        };
        let look = popup::Look::resolve(&language, &theme);
        for card in popup::refresh(&self.popup, look, cards, &saved, Instant::now()) {
            if !card.notified {
                send(&card.title, &body_of(&card.note, &card.time_label));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, TimeZone, Utc};
    use samt_core::{
        KnownLocations, PrayerEngine, PrayerEvent, SettingsJson, UserCalendarReminder,
    };

    use super::super::{TickDue, collect_tick};
    use super::*;

    const TZ: Tz = chrono_tz::Africa::Algiers;
    const NOTIFY: CalendarReminderDelivery = CalendarReminderDelivery::WINDOWS_NOTIFICATION;
    const SOUND: CalendarReminderDelivery = CalendarReminderDelivery::SOUND;
    const WINDOW: CalendarReminderDelivery = CalendarReminderDelivery::SILENT_WINDOW;

    #[derive(Default)]
    struct Recorder {
        notified: Vec<(String, String)>,
        chimes: Vec<String>,
        cards: Vec<ReminderCard>,
    }

    impl Outlet for Recorder {
        fn notify(&mut self, title: &str, body: &str) {
            self.notified.push((title.into(), body.into()));
        }
        fn chime(&mut self, settings: &AppSettings) {
            self.chimes.push(settings.pre_alert_sound_id.clone());
        }
        fn popup(&mut self, card: ReminderCard) {
            self.cards.push(card);
        }
    }

    fn settings(delivery: CalendarReminderDelivery) -> AppSettings {
        let mut settings = SettingsJson::create_default();
        settings.calendar_reminder_delivery = delivery;
        settings.special_day_reminders_enabled = false;
        settings
    }

    fn due(delivery: CalendarReminderDelivery, titles: &[&str]) -> DueReminders {
        let settings = settings(delivery);
        DueReminders {
            special: Vec::new(),
            user: titles
                .iter()
                .map(|title| UserDue {
                    reminder_id: Uuid::nil(),
                    title: title.to_string(),
                    note: "note".into(),
                    time: "09:00".into(),
                    missed: false,
                    settings: settings.clone(),
                })
                .collect(),
        }
    }

    fn sent(due: DueReminders, muted: bool, alert_sounding: bool) -> Recorder {
        let mut out = Recorder::default();
        deliver(due, muted, alert_sounding, &mut out);
        out
    }

    /// Notifications, chimes and pop-ups.
    fn counts(out: &Recorder) -> (usize, usize, usize) {
        (out.notified.len(), out.chimes.len(), out.cards.len())
    }

    #[test]
    fn each_flag_combination_is_honoured() {
        let none = CalendarReminderDelivery::NONE;
        for (delivery, expected) in [
            (none, (1, 0, 0)),
            (NOTIFY, (1, 0, 0)),
            (SOUND, (0, 1, 0)),
            (WINDOW, (0, 0, 1)),
            (NOTIFY.union(SOUND), (1, 1, 0)),
            (NOTIFY.union(WINDOW), (1, 0, 1)),
            (SOUND.union(WINDOW), (0, 1, 1)),
            (CalendarReminderDelivery::ALL_KNOWN, (1, 1, 1)),
        ] {
            let out = sent(due(delivery, &["a"]), false, false);
            assert_eq!(counts(&out), expected, "{delivery:?}");
        }
    }

    #[test]
    fn what_is_sent_names_the_reminder_and_its_time() {
        let out = sent(due(NOTIFY.union(WINDOW), &["a"]), false, false);
        assert_eq!(
            out.notified,
            [("a".to_string(), "note · 09:00".to_string())]
        );
        assert_eq!(
            out.cards,
            [ReminderCard {
                reminder_id: Uuid::nil(),
                title: "a".into(),
                note: "note".into(),
                time_label: "09:00".into(),
                notified: true,
            }]
        );
    }

    #[test]
    fn a_reminder_without_a_note_shows_its_time() {
        let mut reminders = due(NOTIFY, &["a"]);
        reminders.user[0].note.clear();
        let out = sent(reminders, false, false);
        assert_eq!(out.notified[0].1, "09:00");
    }

    #[test]
    fn no_chime_over_an_adhan_or_while_muted() {
        for (muted, alert_sounding) in [(false, true), (true, false)] {
            let all = CalendarReminderDelivery::ALL_KNOWN;
            let out = sent(due(all, &["a"]), muted, alert_sounding);
            assert_eq!(counts(&out), (1, 0, 1));

            let out = sent(due(SOUND.union(WINDOW), &["a"]), muted, alert_sounding);
            assert_eq!(counts(&out), (0, 0, 1));

            // Sound alone would leave nothing: a notification stands in.
            let out = sent(due(SOUND, &["a"]), muted, alert_sounding);
            assert_eq!(counts(&out), (1, 0, 0));
        }
    }

    #[test]
    fn the_silent_sound_is_never_played() {
        let mut reminders = due(SOUND, &["a"]);
        reminders.user[0].settings.pre_alert_sound_id = BuiltInSoundIds::SILENT.into();
        // Playing it would stop whatever else is being heard.
        let out = sent(reminders, false, false);
        assert_eq!(counts(&out), (1, 0, 0));
    }

    #[test]
    fn reminders_due_together_chime_once_and_keep_their_order() {
        let out = sent(
            due(CalendarReminderDelivery::ALL_KNOWN, &["a", "b", "c"]),
            false,
            false,
        );
        assert_eq!(counts(&out), (3, 1, 3));
        let titles: Vec<&str> = out.cards.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["a", "b", "c"]);
    }

    #[test]
    fn special_days_stay_notification_only() {
        let reminders = DueReminders {
            special: vec![("today".into(), "Ashura".into())],
            user: Vec::new(),
        };
        let out = sent(reminders, false, false);
        assert_eq!(counts(&out), (1, 0, 0));
    }

    fn runtime(settings: AppSettings) -> SharedRuntime {
        SharedRuntime::new(settings)
    }

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()
    }

    fn at(hour: u32, minute: u32, second: u32) -> DateTime<FixedOffset> {
        TZ.from_local_datetime(&date().and_hms_opt(hour, minute, second).unwrap())
            .unwrap()
            .fixed_offset()
    }

    fn reminder(time: &str, repeat_count: i32) -> UserCalendarReminder {
        UserCalendarReminder {
            id: Uuid::from_u128(7),
            title: "doctor".into(),
            note: String::new(),
            civil_date: date(),
            time: time.into(),
            repeat_count,
            interval_minutes: 5,
            enabled: true,
            google_event_id: None,
            local_updated_utc: None,
            last_synced_utc: None,
            extra: Default::default(),
        }
    }

    fn with_reminder(time: &str, repeat_count: i32) -> SharedRuntime {
        let mut settings = settings(NOTIFY);
        settings
            .user_calendar_reminders
            .push(reminder(time, repeat_count));
        runtime(settings)
    }

    fn times(due: &DueReminders) -> Vec<(&str, bool)> {
        due.user
            .iter()
            .map(|r| (r.time.as_str(), r.missed))
            .collect()
    }

    fn found(
        st: &mut SharedRuntime,
        from: DateTime<FixedOffset>,
        to: DateTime<FixedOffset>,
    ) -> DueReminders {
        let mut due = DueReminders::default();
        collect_due(st, from, to, TZ, &mut due);
        due
    }

    fn resumed(
        st: &mut SharedRuntime,
        slept_at: DateTime<FixedOffset>,
        woke_at: DateTime<FixedOffset>,
    ) -> DueReminders {
        let mut due = DueReminders::default();
        collect_missed(st, woke_at, slept_at, TZ, &mut due);
        due
    }

    #[test]
    fn a_reminder_and_its_repeat_each_fire_once() {
        let mut st = with_reminder("10:00", 2);
        let first = found(&mut st, at(9, 59, 59), at(10, 0, 0));
        assert_eq!(times(&first), [("10:00", false)]);
        assert!(found(&mut st, at(9, 59, 59), at(10, 0, 1)).user.is_empty());
        let second = found(&mut st, at(10, 4, 59), at(10, 5, 0));
        assert_eq!(times(&second), [("10:05", false)]);
    }

    #[test]
    fn a_reminder_moved_later_the_same_day_fires_again() {
        let mut st = with_reminder("10:00", 1);
        assert_eq!(found(&mut st, at(9, 59, 59), at(10, 0, 0)).user.len(), 1);
        st.settings.user_calendar_reminders[0].time = "10:30".into();
        let moved = found(&mut st, at(10, 29, 59), at(10, 30, 0));
        assert_eq!(times(&moved), [("10:30", false)]);
    }

    #[test]
    fn changing_only_the_title_or_note_does_not_ring_again() {
        let mut st = with_reminder("10:00", 1);
        assert_eq!(found(&mut st, at(9, 59, 59), at(10, 0, 0)).user.len(), 1);
        st.settings.user_calendar_reminders[0].title = "dentist".into();
        st.settings.user_calendar_reminders[0].note = "new note".into();
        assert!(found(&mut st, at(9, 59, 59), at(10, 0, 1)).user.is_empty());
        // Nor after a resume that looks back over the same time.
        assert!(resumed(&mut st, at(9, 0, 0), at(11, 0, 0)).user.is_empty());
    }

    #[test]
    fn a_moved_reminder_missed_during_sleep_is_told_again() {
        let mut st = with_reminder("10:00", 1);
        assert_eq!(found(&mut st, at(9, 59, 59), at(10, 0, 0)).user.len(), 1);
        st.settings.user_calendar_reminders[0].time = "10:30".into();
        let due = resumed(&mut st, at(10, 10, 0), at(11, 0, 0));
        assert_eq!(times(&due), [("10:30", true)]);
    }

    #[test]
    fn after_sleep_a_repeating_reminder_is_told_once() {
        let mut st = with_reminder("10:00", 4);
        let due = resumed(&mut st, at(9, 0, 0), at(11, 0, 0));
        assert_eq!(times(&due), [("10:15", true)]);
        assert_eq!(counts(&sent(due, false, false)), (1, 0, 0));
        assert!(resumed(&mut st, at(9, 0, 0), at(11, 0, 1)).user.is_empty());
    }

    #[test]
    fn a_reminder_due_just_before_waking_is_delivered_as_on_time() {
        let mut st = with_reminder("10:00", 1);
        let due = resumed(&mut st, at(9, 0, 0), at(10, 1, 0));
        assert_eq!(times(&due), [("10:00", false)]);
    }

    fn on(month: u32, day: u32, hour: u32, minute: u32, second: u32) -> DateTime<FixedOffset> {
        let date = NaiveDate::from_ymd_opt(2026, month, day).unwrap();
        TZ.from_local_datetime(&date.and_hms_opt(hour, minute, second).unwrap())
            .unwrap()
            .fixed_offset()
    }

    /// One scheduler tick at `to`, the last one having run at `from`; `ran_for` is the
    /// time the computer was awake in between.
    fn ticked(
        st: &mut SharedRuntime,
        from: DateTime<FixedOffset>,
        to: DateTime<FixedOffset>,
        ran_for: TimeDelta,
    ) -> TickDue {
        let now = Instant::now();
        st.last_wall_utc = from.with_timezone(&Utc);
        st.last_mono = now - ran_for.to_std().unwrap();
        collect_tick(st, to.with_timezone(&Utc), now)
    }

    fn awake(
        st: &mut SharedRuntime,
        from: DateTime<FixedOffset>,
        to: DateTime<FixedOffset>,
    ) -> TickDue {
        ticked(st, from, to, to - from)
    }

    fn after_suspend(
        st: &mut SharedRuntime,
        from: DateTime<FixedOffset>,
        to: DateTime<FixedOffset>,
    ) -> TickDue {
        ticked(st, from, to, TimeDelta::seconds(1))
    }

    #[test]
    fn the_global_mute_silences_a_reminder_without_dropping_it() {
        let mut st = with_reminder("10:00", 1);
        st.muted = true;
        let due = awake(&mut st, at(9, 59, 59), at(10, 0, 0)).reminders;
        assert_eq!(times(&due), [("10:00", false)]);
        assert_eq!(counts(&sent(due, true, false)), (1, 0, 0));
    }

    #[test]
    fn a_reminder_missed_under_the_global_mute_is_still_told() {
        let mut st = with_reminder("10:00", 1);
        st.muted = true;
        let due = after_suspend(&mut st, at(9, 0, 0), at(11, 0, 0)).reminders;
        assert_eq!(times(&due), [("10:00", true)]);
        assert_eq!(counts(&sent(due, true, false)), (1, 0, 0));
    }

    #[test]
    fn the_global_mute_still_holds_back_prayers_and_special_days() {
        // 1 November is a national holiday, told at 09:00.
        let mut settings = settings(NOTIFY);
        settings.special_day_reminders_enabled = true;
        settings.special_day_country_set_enabled = true;
        let location = KnownLocations::kennadsa();
        let dhuhr = PrayerEngine::calculate(
            NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            &location,
            &settings.get_active_calculation_profile(),
            Some(TZ),
        )
        .times[&PrayerEvent::Dhuhr];
        let second = TimeDelta::seconds(1);

        for muted in [true, false] {
            let fresh = || {
                let mut st = runtime(settings.clone());
                st.muted = muted;
                st
            };
            let heard = !muted;

            let tick = awake(&mut fresh(), dhuhr - second, dhuhr);
            assert_eq!(!tick.alerts.is_empty(), heard, "prayer");
            let tick = awake(&mut fresh(), on(11, 1, 8, 59, 59), on(11, 1, 9, 0, 0));
            assert_eq!(!tick.reminders.special.is_empty(), heard, "special day");
            let tick = after_suspend(&mut fresh(), on(11, 1, 8, 0, 0), on(11, 1, 23, 0, 0));
            assert_eq!(tick.missed.is_some(), heard, "missed prayers");
            assert_eq!(!tick.reminders.special.is_empty(), heard, "missed day");
        }
    }

    /// A reminder at `time` on 20 December, the day after [`date`].
    fn tomorrow_reminder(time: &str) -> SharedRuntime {
        let mut st = with_reminder(time, 1);
        st.settings.user_calendar_reminders[0].civil_date = date().succ_opt().unwrap();
        st
    }

    #[test]
    fn a_reminder_at_midnight_rings_on_the_first_tick_of_the_day() {
        let millis = TimeDelta::milliseconds(400);
        for late in [TimeDelta::zero(), millis] {
            let mut st = tomorrow_reminder("00:00");
            let midnight = on(12, 20, 0, 0, 0) + late;
            let due = awake(&mut st, at(23, 59, 59) + late, midnight).reminders;
            assert_eq!(times(&due), [("00:00", false)]);
            let next = awake(&mut st, midnight, midnight + TimeDelta::seconds(1));
            assert!(next.reminders.user.is_empty(), "rang twice");
        }
    }

    #[test]
    fn a_reminder_at_midnight_is_told_after_a_suspend_across_it() {
        for woke in [on(12, 20, 0, 0, 30), on(12, 20, 7, 0, 0)] {
            let mut st = tomorrow_reminder("00:00");
            let due = after_suspend(&mut st, at(22, 0, 0), woke).reminders;
            assert_eq!(due.user.len(), 1, "{woke}");
            let next = awake(&mut st, woke, woke + TimeDelta::seconds(1));
            assert!(next.reminders.user.is_empty(), "rang twice");
        }
    }

    #[test]
    fn a_late_evening_reminder_does_not_ring_again_after_midnight() {
        let mut st = with_reminder("23:59", 1);
        let first = awake(&mut st, at(23, 58, 59), at(23, 59, 0)).reminders;
        assert_eq!(times(&first), [("23:59", false)]);
        let midnight = awake(&mut st, at(23, 59, 59), on(12, 20, 0, 0, 0));
        assert!(midnight.reminders.user.is_empty());
    }

    #[test]
    fn a_slow_tick_over_midnight_finds_both_days_once() {
        let mut st = tomorrow_reminder("00:00");
        let mut evening = reminder("23:59", 1);
        evening.id = Uuid::from_u128(8);
        st.settings.user_calendar_reminders.push(evening);

        let due = awake(&mut st, at(23, 58, 45), on(12, 20, 0, 0, 15)).reminders;
        assert_eq!(times(&due), [("23:59", false), ("00:00", false)]);
    }

    #[test]
    fn a_special_day_told_at_midnight_is_told() {
        let mut settings = settings(NOTIFY);
        settings.special_day_reminders_enabled = true;
        settings.special_day_country_set_enabled = true;
        settings.special_day_reminder_time = "00:00".into();
        let mut st = runtime(settings);
        let midnight = on(11, 1, 0, 0, 0);
        let due = awake(&mut st, on(10, 31, 23, 59, 59), midnight).reminders;
        assert_eq!(due.special.len(), 1);
        let next = awake(&mut st, midnight, midnight + TimeDelta::seconds(1));
        assert!(next.reminders.special.is_empty(), "told twice");
    }
}
