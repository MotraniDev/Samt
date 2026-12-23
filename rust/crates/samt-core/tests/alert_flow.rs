//! Behaviour of an Adhan alert and the Adhkar that follow it, driven by an injected clock.

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use samt_core::{AdhkarCollectionKind, AlertFlow};

fn t(seconds: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap() + TimeDelta::seconds(seconds)
}

fn secs(s: i64) -> TimeDelta {
    TimeDelta::seconds(s)
}

const AFTER_PRAYER: AdhkarCollectionKind = AdhkarCollectionKind::AfterPrayer;

#[test]
fn alert_stays_until_audio_ends_plus_hold() {
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));

    let step = flow.tick(t(200), true);
    assert!(
        !step.close_alert,
        "a 3 minute adhan must not be cut at 60 s"
    );

    assert!(
        !flow.tick(t(210), false).close_alert,
        "hold starts at audio end"
    );
    assert!(!flow.tick(t(214), false).close_alert);
    assert!(flow.tick(t(215), false).close_alert);
    assert!(!flow.alert_active());
}

#[test]
fn alert_without_audio_closes_after_its_own_hold() {
    let mut flow = AlertFlow::default();
    flow.start_silent_alert(t(0), secs(60));

    assert!(!flow.tick(t(59), false).close_alert);
    assert!(flow.tick(t(60), false).close_alert);
}

#[test]
fn stuck_audio_is_closed_by_the_safety_timeout() {
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));

    assert!(!flow.tick(t(20 * 60 - 1), true).close_alert);
    assert!(flow.tick(t(20 * 60), true).close_alert);
}

#[test]
fn adhkar_wait_for_the_adhan_to_finish() {
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));
    flow.queue_adhkar(AFTER_PRAYER, t(0));

    assert!(flow.tick(t(100), true).open_adhkar.is_empty());
    assert!(flow.tick(t(190), false).open_adhkar.is_empty());
    assert_eq!(flow.tick(t(195), false).open_adhkar, vec![AFTER_PRAYER]);
    assert!(
        flow.tick(t(196), false).open_adhkar.is_empty(),
        "opens once"
    );
}

#[test]
fn stop_opens_the_adhkar_at_once() {
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));
    flow.queue_adhkar(AFTER_PRAYER, t(0));

    let step = flow.dismiss(t(20));

    assert!(step.close_alert);
    assert_eq!(step.open_adhkar, vec![AFTER_PRAYER]);
}

#[test]
fn delayed_adhkar_open_at_the_later_of_delay_and_audio_end() {
    // Delay longer than the adhan: the delay wins, even after Stop.
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));
    flow.queue_adhkar(AFTER_PRAYER, t(600));
    assert!(flow.dismiss(t(20)).open_adhkar.is_empty());
    assert!(flow.tick(t(599), false).open_adhkar.is_empty());
    assert_eq!(flow.tick(t(600), false).open_adhkar, vec![AFTER_PRAYER]);

    // Delay shorter than the adhan: the adhan wins.
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));
    flow.queue_adhkar(AFTER_PRAYER, t(60));
    assert!(flow.tick(t(60), true).open_adhkar.is_empty());
    assert!(flow.tick(t(190), false).open_adhkar.is_empty());
    assert_eq!(flow.tick(t(195), false).open_adhkar, vec![AFTER_PRAYER]);
}

#[test]
fn adhkar_open_immediately_when_there_is_no_alert() {
    let mut flow = AlertFlow::default();
    flow.queue_adhkar(AdhkarCollectionKind::Morning, t(0));

    assert_eq!(
        flow.tick(t(0), false).open_adhkar,
        vec![AdhkarCollectionKind::Morning]
    );
}

#[test]
fn abandoning_after_suspend_drops_the_alert_and_its_adhkar() {
    let mut flow = AlertFlow::default();
    flow.start_audio_alert(t(0), secs(5));
    flow.queue_adhkar(AFTER_PRAYER, t(0));

    flow.queue_adhkar(AdhkarCollectionKind::Evening, t(7200));

    assert!(flow.abandon(t(3600)));

    assert!(!flow.alert_active());
    assert!(flow.tick(t(3600), false).open_adhkar.is_empty());
    assert_eq!(
        flow.tick(t(7200), false).open_adhkar,
        vec![AdhkarCollectionKind::Evening],
        "still in the future, so kept"
    );
}
