//! Lifecycle of an Adhan alert and of the Adhkar readers waiting on it.
//!
//! Pure state: the caller supplies the clock and says whether the alert's audio
//! is still playing, then carries out the returned [`FlowStep`].

use chrono::{DateTime, TimeDelta, Utc};

use crate::adhkar::AdhkarCollectionKind;

/// Safety net for audio that never reports its end (corrupt file, stuck device).
pub const ALERT_SAFETY_TIMEOUT: TimeDelta = TimeDelta::minutes(20);

#[derive(Clone, Copy, Debug)]
enum Waiting {
    /// Stays while audio plays, then `hold` after it ends.
    Audio {
        hold: TimeDelta,
        ended_at: Option<DateTime<Utc>>,
    },
    /// No audio: stays for `hold` from the start.
    Silent { hold: TimeDelta },
}

#[derive(Clone, Copy, Debug)]
struct Alert {
    started_at: DateTime<Utc>,
    waiting: Waiting,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowStep {
    /// The active alert is over: hide the overlay and stop its audio.
    pub close_alert: bool,
    /// Readers to open now.
    pub open_adhkar: Vec<AdhkarCollectionKind>,
}

#[derive(Clone, Debug, Default)]
pub struct AlertFlow {
    alert: Option<Alert>,
    queued: Vec<(AdhkarCollectionKind, DateTime<Utc>)>,
}

impl AlertFlow {
    pub fn start_audio_alert(&mut self, now: DateTime<Utc>, post_audio_hold: TimeDelta) {
        self.alert = Some(Alert {
            started_at: now,
            waiting: Waiting::Audio {
                hold: post_audio_hold,
                ended_at: None,
            },
        });
    }

    pub fn start_silent_alert(&mut self, now: DateTime<Utc>, hold: TimeDelta) {
        self.alert = Some(Alert {
            started_at: now,
            waiting: Waiting::Silent { hold },
        });
    }

    /// Open `kind` once `not_before` has passed and no alert is active.
    pub fn queue_adhkar(&mut self, kind: AdhkarCollectionKind, not_before: DateTime<Utc>) {
        self.queued.retain(|(queued, _)| *queued != kind);
        self.queued.push((kind, not_before));
    }

    pub fn alert_active(&self) -> bool {
        self.alert.is_some()
    }

    /// Advance to `now`. `audio_playing` refers to the active alert's own audio.
    pub fn tick(&mut self, now: DateTime<Utc>, audio_playing: bool) -> FlowStep {
        let mut close_alert = false;
        if let Some(alert) = &mut self.alert {
            close_alert = now - alert.started_at >= ALERT_SAFETY_TIMEOUT
                || match &mut alert.waiting {
                    Waiting::Silent { hold } => now - alert.started_at >= *hold,
                    Waiting::Audio { hold, ended_at } => {
                        if !audio_playing && ended_at.is_none() {
                            *ended_at = Some(now);
                        }
                        ended_at.is_some_and(|ended| now - ended >= *hold)
                    }
                };
        }
        if close_alert {
            self.alert = None;
        }
        FlowStep {
            close_alert,
            open_adhkar: self.take_due(now),
        }
    }

    /// The user pressed Stop.
    pub fn dismiss(&mut self, now: DateTime<Utc>) -> FlowStep {
        FlowStep {
            close_alert: self.alert.take().is_some(),
            open_adhkar: self.take_due(now),
        }
    }

    /// The clock jumped (suspend/resume): drop the alert without opening anything
    /// stale. Adhkar still scheduled in the future are kept.
    pub fn abandon(&mut self, now: DateTime<Utc>) -> bool {
        self.queued.retain(|(_, not_before)| *not_before > now);
        self.alert.take().is_some()
    }

    fn take_due(&mut self, now: DateTime<Utc>) -> Vec<AdhkarCollectionKind> {
        if self.alert.is_some() {
            return Vec::new();
        }
        let mut due = Vec::new();
        self.queued.retain(|(kind, not_before)| {
            let ready = now >= *not_before;
            if ready {
                due.push(*kind);
            }
            !ready
        });
        due
    }
}
