//! Adhkar: opening the reader (or notifying), the clock reminders and the
//! queue after a prayer.

use std::sync::Arc;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta, Utc};
use samt_core::{AdhkarCatalog, AdhkarCollectionKind, AppSettings, PrayerEvent};

use super::{RuntimeController, SharedRuntime};
use crate::i18n;
use crate::notify;

pub(super) type AdhkarOpener = Arc<dyn Fn(AdhkarCollectionKind) + Send + Sync>;

impl RuntimeController {
    /// How to bring up the reader window; without one a notification is sent.
    pub fn set_adhkar_opener(&self, opener: AdhkarOpener) {
        let _ = self.adhkar_opener.set(opener);
    }

    /// Bring up the due readers; the after-prayer one goes last so it stays in front.
    pub(super) fn open_adhkar(&self, mut kinds: Vec<AdhkarCollectionKind>) {
        if kinds.is_empty() {
            return;
        }
        let settings = self.settings();
        if !settings.adhkar_reminders_enabled {
            return;
        }
        kinds.sort_by_key(|kind| *kind == AdhkarCollectionKind::AfterPrayer);
        for kind in kinds {
            match self.adhkar_opener.get() {
                Some(open) => open(kind),
                None => send_adhkar_notification(&settings.language, kind),
            }
        }
    }

    /// Queue the After-prayer Adhkar once per prayer and day.
    pub(super) fn queue_after_prayer_adhkar(
        &self,
        fire_at: DateTime<FixedOffset>,
        prayer: PrayerEvent,
        settings: &AppSettings,
        now_utc: DateTime<Utc>,
    ) {
        let key = format!("{}:{}", fire_at.date_naive(), prayer.as_str());
        let mut st = self.inner.lock().unwrap();
        if st.fired_after_prayer.insert(key) {
            let delay = settings.adhkar_after_prayer_delay_minutes.clamp(0, 180);
            st.flow.queue_adhkar(
                AdhkarCollectionKind::AfterPrayer,
                now_utc + TimeDelta::minutes(delay as i64),
            );
        }
    }
}

/// Scheduled Adhkar clock reminders. The caller holds the lock.
pub(super) fn queue_clock_adhkar(
    st: &mut SharedRuntime,
    today: NaiveDate,
    now_time: NaiveTime,
    now_utc: DateTime<Utc>,
) {
    if st.settings.adhkar_reminders_enabled {
        if st.settings.adhkar_morning_enabled
            && st.last_adhkar_morning != Some(today)
            && in_clock_window(now_time, &st.settings.adhkar_morning_time)
        {
            st.last_adhkar_morning = Some(today);
            st.flow.queue_adhkar(AdhkarCollectionKind::Morning, now_utc);
        }
        if st.settings.adhkar_evening_enabled
            && st.last_adhkar_evening != Some(today)
            && in_clock_window(now_time, &st.settings.adhkar_evening_time)
        {
            st.last_adhkar_evening = Some(today);
            st.flow.queue_adhkar(AdhkarCollectionKind::Evening, now_utc);
        }
        if st.settings.adhkar_sleep_enabled
            && st.last_adhkar_sleep != Some(today)
            && in_clock_window(now_time, &st.settings.adhkar_sleep_time)
        {
            st.last_adhkar_sleep = Some(today);
            st.flow.queue_adhkar(AdhkarCollectionKind::Sleep, now_utc);
        }
    }
}

fn in_clock_window(now: NaiveTime, raw_time: &str) -> bool {
    let trimmed = raw_time.trim();
    let parsed = NaiveTime::parse_from_str(trimmed, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%-H:%M"))
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M:%S"));
    let Ok(at) = parsed else { return false };
    let end = at + TimeDelta::minutes(2);
    if end > at {
        now >= at && now < end
    } else {
        now >= at || now < end
    }
}

fn send_adhkar_notification(lang: &str, kind: AdhkarCollectionKind) {
    let title = i18n::t(lang, "adhkar.notify_title");
    let body = i18n::t(lang, &AdhkarCatalog::get(kind).title_key);
    notify::send_notification(title, body, 1, 15_000);
}
