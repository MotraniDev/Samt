//! Editing semantics of the alert rules (Phase 1, task A).
//!
//! [`AlertChoices`] is what the two alert cards show and edit. It is read from
//! and written to the rule list that [`NotificationRulesComposer`] composes,
//! with the same rule ids as Windows.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::{NotificationChannel, NotificationEventKind, NotificationRule, PrayerEvent};
use crate::notifications::NotificationRulesComposer;

/// Longest reminder before a prayer, as on Windows.
pub const MAX_MINUTES: i32 = 180;
const MINUTE_STEP: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertSide {
    AtPrayer,
    BeforePrayer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertCard {
    pub enabled: bool,
    pub channels: NotificationChannel,
    pub prayers: BTreeSet<PrayerEvent>,
}

impl AlertCard {
    /// A card with no prayer chosen is off, whatever its switch says.
    pub fn is_on(&self) -> bool {
        self.enabled && !self.prayers.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertChoices {
    pub at_prayer: AlertCard,
    pub before: AlertCard,
    /// Minutes before every prayer without its own; 0 reminds only those with.
    pub general_minutes: i32,
    /// Prayers with their own minutes (1 to [`MAX_MINUTES`]).
    pub prayer_minutes: BTreeMap<PrayerEvent, i32>,
}

impl AlertChoices {
    pub fn load(rules: &[NotificationRule]) -> Self {
        let model = NotificationRulesComposer::parse(rules);
        // Rules are found as the composer finds them: by id, else by shape.
        let start_id = NotificationRulesComposer::prayer_start_rule_id();
        let general_id = NotificationRulesComposer::before_general_rule_id();
        let start = rules.iter().find(|r| r.id == start_id).or_else(|| {
            rules
                .iter()
                .find(|r| r.kind == NotificationEventKind::PrayerStart)
        });
        let general = general_before_rule(rules);
        // The composer reads an empty list back as all five.
        let emptied = |r: Option<&NotificationRule>| {
            r.is_some_and(|r| !r.enabled && r.target_prayers.is_empty())
        };

        let at_prayer = AlertCard {
            enabled: model.start_alerts_enabled,
            channels: model.start_channels,
            prayers: if emptied(start) {
                BTreeSet::new()
            } else {
                model.start_enabled_prayers
            },
        };

        let mut prayers: BTreeSet<PrayerEvent> = match general {
            _ if emptied(general) => BTreeSet::new(),
            Some(r) if !r.target_prayers.is_empty() => r.target_prayers.iter().copied().collect(),
            _ => PrayerEvent::FIVE_DAILY.into_iter().collect(),
        };
        let card_off = !model.before_alerts_enabled;
        let mut prayer_minutes = BTreeMap::new();
        for prayer in PrayerEvent::FIVE_DAILY {
            let id = NotificationRulesComposer::before_exception_id(prayer);
            let own = rules.iter().find(|r| {
                r.id == id
                    || (r.kind == NotificationEventKind::BeforePrayer
                        && r.target_prayers == [prayer]
                        && r.id != general_id)
            });
            let Some(own) = own else { continue };
            let minutes = own.offset_minutes.unwrap_or(0);
            // Switching the card off disables the row but keeps its minutes.
            let kept = card_off && prayers.contains(&prayer);
            if minutes > 0 && (own.enabled || kept) {
                prayers.insert(prayer);
                prayer_minutes.insert(prayer, minutes.min(MAX_MINUTES));
            } else if !own.enabled {
                prayers.remove(&prayer);
            }
        }

        Self {
            at_prayer,
            before: AlertCard {
                enabled: model.before_alerts_enabled,
                channels: model.before_channels,
                prayers,
            },
            general_minutes: general
                .and_then(|r| r.offset_minutes)
                .unwrap_or(model.general_before_minutes)
                .clamp(0, MAX_MINUTES),
            prayer_minutes,
        }
    }

    /// The rules for these choices. Fields this app does not know are carried
    /// over from the `previous` rule with the same id.
    pub fn save(&self, previous: &[NotificationRule]) -> Vec<NotificationRule> {
        let exceptions: BTreeMap<PrayerEvent, Option<i32>> = PrayerEvent::FIVE_DAILY
            .into_iter()
            .filter_map(|prayer| {
                if self.before.prayers.contains(&prayer) {
                    self.prayer_minutes.get(&prayer).map(|&m| (prayer, Some(m)))
                } else {
                    Some((prayer, None))
                }
            })
            .collect();
        // A general rule naming one prayer would tie with that prayer's own row
        // and win by id. Naming all five avoids it; the other four are cancelled
        // by their own rows.
        let general_targets = if self.before.prayers.len() == 1 {
            PrayerEvent::FIVE_DAILY.into_iter().collect()
        } else {
            self.before.prayers.clone()
        };
        let mut rules = NotificationRulesComposer::compose(
            self.general_minutes,
            &exceptions,
            &general_targets,
            &self.at_prayer.prayers,
            self.before.channels,
            self.at_prayer.channels,
            self.before.enabled,
            self.at_prayer.enabled,
        );

        let general_id = NotificationRulesComposer::before_general_rule_id();
        let start_id = NotificationRulesComposer::prayer_start_rule_id();
        for rule in &mut rules {
            if rule.id == general_id {
                // The composer disables the rule at 0 minutes, which would read
                // back as the card being off. The planner skips 0 anyway.
                rule.enabled = self.before.is_on();
            } else if rule.id != start_id && !self.before.enabled {
                // A prayer's own rule outranks the general one, so it has to be
                // disabled too or it would still remind with the card off.
                rule.enabled = false;
            }
            if let Some(old) = previous.iter().find(|r| r.id == rule.id) {
                rule.extra = old.extra.clone();
                rule.audio = old.audio.clone();
                rule.overlay = old.overlay.clone();
            }
        }
        rules
    }

    fn card_mut(&mut self, side: AlertSide) -> &mut AlertCard {
        match side {
            AlertSide::AtPrayer => &mut self.at_prayer,
            AlertSide::BeforePrayer => &mut self.before,
        }
    }

    /// Switch a card off, or on. Switching on a card without prayers chooses all.
    pub fn toggle_card(&mut self, side: AlertSide) {
        let card = self.card_mut(side);
        card.enabled = !card.is_on();
        if card.enabled && card.prayers.is_empty() {
            card.prayers = PrayerEvent::FIVE_DAILY.into_iter().collect();
        }
    }

    /// Removing the last channel falls back to a default, as Windows does.
    pub fn toggle_channel(&mut self, side: AlertSide, channel: NotificationChannel) {
        let fallback = match side {
            AlertSide::AtPrayer => NotificationChannel::ALL,
            AlertSide::BeforePrayer => NotificationChannel::WINDOWS_TOAST,
        };
        let card = self.card_mut(side);
        card.channels = NotificationChannel(card.channels.bits() ^ channel.bits());
        if card.channels.is_empty() {
            card.channels = fallback;
        }
    }

    /// Choosing a first prayer switches the card on; a prayer switched off
    /// before loses its own minutes.
    pub fn toggle_prayer(&mut self, side: AlertSide, prayer: PrayerEvent) {
        let card = self.card_mut(side);
        if card.prayers.remove(&prayer) {
            if side == AlertSide::BeforePrayer {
                self.prayer_minutes.remove(&prayer);
            }
        } else {
            card.enabled |= card.prayers.is_empty();
            card.prayers.insert(prayer);
        }
    }

    pub fn set_general_minutes(&mut self, minutes: i32) {
        self.general_minutes = minutes.clamp(0, MAX_MINUTES);
    }

    /// `None`, or the general value, means "same as general". Changing the
    /// general value later leaves a prayer's own minutes alone.
    pub fn set_prayer_minutes(&mut self, prayer: PrayerEvent, minutes: Option<i32>) {
        match minutes.map(|m| m.clamp(1, MAX_MINUTES)) {
            Some(m) if m != self.general_minutes => self.prayer_minutes.insert(prayer, m),
            _ => self.prayer_minutes.remove(&prayer),
        };
    }
}

/// The next multiple of five above or below `minutes`, within `min..=180`.
pub fn step_minutes(minutes: i32, up: bool, min: i32) -> i32 {
    let next = if up {
        (minutes / MINUTE_STEP + 1) * MINUTE_STEP
    } else {
        (minutes - 1) / MINUTE_STEP * MINUTE_STEP
    };
    next.clamp(min, MAX_MINUTES)
}

/// Disables prayers' own pre-alert rows left on under a switched-off general
/// rule, as Windows and earlier Linux builds saved them: the card reads off, so
/// they must not fire. Their minutes are kept for switching it on again.
pub fn disable_orphan_exceptions(mut rules: Vec<NotificationRule>) -> Vec<NotificationRule> {
    let Some((general_id, false)) = general_before_rule(&rules).map(|r| (r.id, r.enabled)) else {
        return rules;
    };
    for rule in &mut rules {
        if rule.kind == NotificationEventKind::BeforePrayer
            && rule.id != general_id
            && rule.target_prayers.len() == 1
        {
            rule.enabled = false;
        }
    }
    rules
}

/// The general pre-alert rule, found as the composer finds it: by id, else by
/// shape.
fn general_before_rule(rules: &[NotificationRule]) -> Option<&NotificationRule> {
    let id = NotificationRulesComposer::before_general_rule_id();
    rules.iter().find(|r| r.id == id).or_else(|| {
        rules
            .iter()
            .find(|r| r.kind == NotificationEventKind::BeforePrayer && r.target_prayers.len() != 1)
    })
}
