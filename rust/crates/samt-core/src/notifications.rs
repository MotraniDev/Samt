use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike, FixedOffset, TimeDelta, Weekday};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    NotificationChannel, NotificationEventKind, NotificationRule, PrayerEvent, PrayerSchedule,
};
use crate::formatting::LatinDigits;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannedNotificationKind {
    BeforePrayer = 0,
    PrayerStart = 1,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedNotification {
    pub id: String,
    pub fire_at: DateTime<FixedOffset>,
    pub kind: PlannedNotificationKind,
    pub prayer: PrayerEvent,
    pub channels: NotificationChannel,
    pub offset_minutes: Option<i32>,
}

impl PlannedNotification {
    pub fn fire_at_display_time(&self) -> String {
        LatinDigits::time_hm(self.fire_at)
    }
}

/// Pure notification planner matching `Samt.Core.Notifications.NotificationPlanner`.
pub struct NotificationPlanner;

impl NotificationPlanner {
    pub fn plan(
        schedule: &PrayerSchedule,
        rules: &[NotificationRule],
        now: DateTime<FixedOffset>,
        suppress_dhuhr_on_friday: bool,
    ) -> Vec<PlannedNotification> {
        let mut items: Vec<PlannedNotification> =
            Self::build(schedule, rules, suppress_dhuhr_on_friday)
                .into_iter()
                .filter(|n| n.fire_at > now)
                .collect();
        items.sort_by_key(|n| (n.fire_at, n.prayer));
        items
    }

    pub fn plan_missed(
        schedule: &PrayerSchedule,
        rules: &[NotificationRule],
        now: DateTime<FixedOffset>,
        since: DateTime<FixedOffset>,
        late_grace: Option<TimeDelta>,
        suppress_dhuhr_on_friday: bool,
    ) -> Vec<PlannedNotification> {
        let grace = late_grace.unwrap_or_else(|| TimeDelta::minutes(2));
        let upper = now - grace;
        if upper <= since {
            return Vec::new();
        }
        let mut items: Vec<PlannedNotification> =
            Self::build(schedule, rules, suppress_dhuhr_on_friday)
                .into_iter()
                .filter(|n| n.fire_at > since && n.fire_at <= upper)
                .collect();
        items.sort_by_key(|n| (n.fire_at, n.prayer));
        items
    }

    fn build(
        schedule: &PrayerSchedule,
        rules: &[NotificationRule],
        suppress_dhuhr_on_friday: bool,
    ) -> Vec<PlannedNotification> {
        let is_friday = schedule.date.weekday() == Weekday::Fri;
        let date_key = schedule.date.format("%Y%m%d").to_string();
        let mut results = Vec::new();

        for kind in [
            NotificationEventKind::BeforePrayer,
            NotificationEventKind::PrayerStart,
        ] {
            for logical_prayer in candidate_prayers(rules, kind) {
                let Some(effective_prayer) = remap_friday_prayer(
                    logical_prayer,
                    schedule,
                    is_friday,
                    suppress_dhuhr_on_friday,
                ) else {
                    continue;
                };
                let Some(&prayer_time) = schedule.times.get(&effective_prayer) else {
                    continue;
                };
                let Some(winner) = select_winning_rule(rules, kind, logical_prayer) else {
                    continue;
                };
                if !winner.enabled {
                    continue;
                }

                let (fire_at, offset, planned_kind) = match kind {
                    NotificationEventKind::BeforePrayer => {
                        let minutes = winner.offset_minutes.unwrap_or(0);
                        if minutes <= 0 {
                            continue;
                        }
                        (
                            prayer_time - TimeDelta::minutes(minutes as i64),
                            Some(minutes),
                            PlannedNotificationKind::BeforePrayer,
                        )
                    }
                    _ => (prayer_time, None, PlannedNotificationKind::PrayerStart),
                };

                let kind_name = match kind {
                    NotificationEventKind::BeforePrayer => "BeforePrayer",
                    NotificationEventKind::PrayerStart => "PrayerStart",
                    NotificationEventKind::Dhikr => "Dhikr",
                    NotificationEventKind::Friday => "Friday",
                };

                results.push(PlannedNotification {
                    id: format!(
                        "{date_key}-{}-{kind_name}-{}",
                        effective_prayer.as_str(),
                        offset.unwrap_or(0)
                    ),
                    fire_at,
                    kind: planned_kind,
                    prayer: effective_prayer,
                    channels: winner.channels,
                    offset_minutes: offset,
                });
            }
        }

        // Deduplicate by (kind, prayer), keeping earliest fire_at (matching GroupBy + OrderBy(FireAt).First()).
        let mut dedup: Vec<PlannedNotification> = Vec::new();
        for item in results {
            let key = (item.kind, item.prayer);
            if let Some(pos) = dedup.iter().position(|x| (x.kind, x.prayer) == key) {
                if item.fire_at < dedup[pos].fire_at {
                    dedup[pos] = item;
                }
            } else {
                dedup.push(item);
            }
        }
        dedup
    }
}

fn expand_targets(rule: &NotificationRule) -> Vec<PrayerEvent> {
    if !rule.target_prayers.is_empty() {
        rule.target_prayers.clone()
    } else {
        PrayerEvent::NOTIFIABLE_PRAYERS
            .iter()
            .copied()
            .filter(|&p| p != PrayerEvent::Jumuah)
            .collect()
    }
}

fn candidate_prayers(rules: &[NotificationRule], kind: NotificationEventKind) -> Vec<PrayerEvent> {
    let mut set = BTreeSet::new();
    for rule in rules.iter().filter(|r| r.kind == kind) {
        for p in expand_targets(rule) {
            set.insert(p);
        }
    }
    set.into_iter().collect()
}

fn specificity_score(rule: &NotificationRule) -> usize {
    if rule.target_prayers.is_empty() {
        usize::MAX
    } else {
        rule.target_prayers.len()
    }
}

fn select_winning_rule(
    rules: &[NotificationRule],
    kind: NotificationEventKind,
    logical_prayer: PrayerEvent,
) -> Option<&NotificationRule> {
    rules
        .iter()
        .filter(|r| r.kind == kind && expand_targets(r).contains(&logical_prayer))
        .min_by_key(|r| (specificity_score(r), r.id))
}

fn remap_friday_prayer(
    prayer: PrayerEvent,
    schedule: &PrayerSchedule,
    is_friday: bool,
    suppress_dhuhr_on_friday: bool,
) -> Option<PrayerEvent> {
    if prayer == PrayerEvent::Jumuah {
        return if is_friday && schedule.times.contains_key(&PrayerEvent::Jumuah) {
            Some(PrayerEvent::Jumuah)
        } else {
            None
        };
    }
    if prayer == PrayerEvent::Dhuhr
        && is_friday
        && suppress_dhuhr_on_friday
        && schedule.times.contains_key(&PrayerEvent::Jumuah)
    {
        return Some(PrayerEvent::Jumuah);
    }
    Some(prayer)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRulesUiModel {
    pub general_before_minutes: i32,
    pub before_alerts_enabled: bool,
    pub start_alerts_enabled: bool,
    pub before_channels: NotificationChannel,
    pub start_channels: NotificationChannel,
    pub before_enabled_prayers: BTreeSet<PrayerEvent>,
    pub start_enabled_prayers: BTreeSet<PrayerEvent>,
    pub before_exceptions: BTreeMap<PrayerEvent, Option<i32>>,
}

impl Default for NotificationRulesUiModel {
    fn default() -> Self {
        Self {
            general_before_minutes: 15,
            before_alerts_enabled: true,
            start_alerts_enabled: true,
            before_channels: NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY),
            start_channels: NotificationChannel::ALL,
            before_enabled_prayers: PrayerEvent::FIVE_DAILY.into_iter().collect(),
            start_enabled_prayers: PrayerEvent::FIVE_DAILY.into_iter().collect(),
            before_exceptions: BTreeMap::new(),
        }
    }
}

/// Composer matching `Samt.Core.Notifications.NotificationRulesComposer` with identical stable GUIDs.
pub struct NotificationRulesComposer;

impl NotificationRulesComposer {
    pub fn prayer_start_rule_id() -> Uuid {
        Uuid::parse_str("b1111111-1111-4111-8111-111111111111").unwrap()
    }

    pub fn before_general_rule_id() -> Uuid {
        Uuid::parse_str("b2222222-2222-4222-8222-222222222222").unwrap()
    }

    pub fn before_exception_id(prayer: PrayerEvent) -> Uuid {
        let s = match prayer {
            PrayerEvent::Fajr => "c1000001-0001-4001-8001-000000000001",
            PrayerEvent::Dhuhr => "c1000002-0002-4002-8002-000000000002",
            PrayerEvent::Asr => "c1000003-0003-4003-8003-000000000003",
            PrayerEvent::Maghrib => "c1000004-0004-4004-8004-000000000004",
            PrayerEvent::Isha => "c1000005-0005-4005-8005-000000000005",
            _ => "c1000000-0000-4000-8000-000000000000",
        };
        Uuid::parse_str(s).unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compose(
        general_before_minutes: i32,
        before_exceptions: &BTreeMap<PrayerEvent, Option<i32>>,
        before_enabled_prayers: &BTreeSet<PrayerEvent>,
        start_enabled_prayers: &BTreeSet<PrayerEvent>,
        before_channels: NotificationChannel,
        start_channels: NotificationChannel,
        before_alerts_enabled: bool,
        start_alerts_enabled: bool,
    ) -> Vec<NotificationRule> {
        let general_min = general_before_minutes.max(0);
        let mut list = Vec::new();

        let start_targets: Vec<PrayerEvent> = PrayerEvent::FIVE_DAILY
            .into_iter()
            .filter(|p| start_enabled_prayers.contains(p))
            .collect();
        list.push(NotificationRule {
            id: Self::prayer_start_rule_id(),
            kind: NotificationEventKind::PrayerStart,
            target_prayers: start_targets.clone(),
            offset_minutes: None,
            channels: start_channels,
            enabled: start_alerts_enabled && !start_targets.is_empty(),
            audio: None,
            overlay: None,
            extra: BTreeMap::new(),
        });

        let before_targets: Vec<PrayerEvent> = PrayerEvent::FIVE_DAILY
            .into_iter()
            .filter(|p| before_enabled_prayers.contains(p))
            .collect();
        list.push(NotificationRule {
            id: Self::before_general_rule_id(),
            kind: NotificationEventKind::BeforePrayer,
            target_prayers: before_targets.clone(),
            offset_minutes: Some(general_min),
            channels: before_channels,
            enabled: before_alerts_enabled && !before_targets.is_empty() && general_min > 0,
            audio: None,
            overlay: None,
            extra: BTreeMap::new(),
        });

        for prayer in PrayerEvent::FIVE_DAILY {
            let Some(&override_min) = before_exceptions.get(&prayer) else {
                continue;
            };
            list.push(NotificationRule {
                id: Self::before_exception_id(prayer),
                kind: NotificationEventKind::BeforePrayer,
                target_prayers: vec![prayer],
                offset_minutes: Some(override_min.unwrap_or(0)),
                channels: before_channels,
                enabled: override_min.is_some_and(|m| m > 0),
                audio: None,
                overlay: None,
                extra: BTreeMap::new(),
            });
        }

        list
    }

    pub fn parse(rules: &[NotificationRule]) -> NotificationRulesUiModel {
        let start = rules
            .iter()
            .find(|r| r.id == Self::prayer_start_rule_id())
            .or_else(|| {
                rules
                    .iter()
                    .find(|r| r.kind == NotificationEventKind::PrayerStart)
            });
        let general = rules
            .iter()
            .find(|r| r.id == Self::before_general_rule_id())
            .or_else(|| {
                rules.iter().find(|r| {
                    r.kind == NotificationEventKind::BeforePrayer && r.target_prayers.len() != 1
                })
            });

        let general_before_minutes = general
            .and_then(|r| r.offset_minutes)
            .filter(|&m| m > 0)
            .unwrap_or(15);

        let mut model = NotificationRulesUiModel {
            general_before_minutes,
            before_alerts_enabled: general.map(|r| r.enabled).unwrap_or(true),
            start_alerts_enabled: start.map(|r| r.enabled).unwrap_or(true),
            before_channels: general.map(|r| r.channels).unwrap_or_else(|| {
                NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY)
            }),
            start_channels: start
                .map(|r| r.channels)
                .unwrap_or(NotificationChannel::ALL),
            before_enabled_prayers: general
                .filter(|r| !r.target_prayers.is_empty())
                .map(|r| r.target_prayers.iter().copied().collect())
                .unwrap_or_else(|| PrayerEvent::FIVE_DAILY.into_iter().collect()),
            start_enabled_prayers: start
                .filter(|r| !r.target_prayers.is_empty())
                .map(|r| r.target_prayers.iter().copied().collect())
                .unwrap_or_else(|| PrayerEvent::FIVE_DAILY.into_iter().collect()),
            before_exceptions: BTreeMap::new(),
        };

        for prayer in PrayerEvent::FIVE_DAILY {
            let ex = rules.iter().find(|r| {
                r.id == Self::before_exception_id(prayer)
                    || (r.kind == NotificationEventKind::BeforePrayer
                        && r.target_prayers.len() == 1
                        && r.target_prayers[0] == prayer
                        && r.id != Self::before_general_rule_id())
            });
            let Some(ex) = ex else { continue };
            if !ex.enabled {
                model.before_exceptions.insert(prayer, None);
                model.before_enabled_prayers.remove(&prayer);
            } else if let Some(m) = ex.offset_minutes
                && m > 0
                && m != model.general_before_minutes
            {
                model.before_exceptions.insert(prayer, Some(m));
            }
        }

        model
    }
}
