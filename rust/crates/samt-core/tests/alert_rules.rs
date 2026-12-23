//! Editing the alert rules as the Alerts cards do: every edit is saved to the
//! rule list and read back, then checked against what the planner would fire.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, FixedOffset, NaiveDate, TimeZone};
use samt_core::alert_rules::{AlertChoices, AlertSide, disable_orphan_exceptions, step_minutes};
use samt_core::{
    AppSettings, AudioProfile, AudioSource, NotificationChannel, NotificationPlanner,
    NotificationRule, NotificationRulesComposer, PlannedNotification, PlannedNotificationKind,
    PrayerEvent, PrayerSchedule, SettingsJson, SettingsStore,
};
use serde_json::json;
use uuid::Uuid;

use AlertSide::{AtPrayer, BeforePrayer};
use PrayerEvent::{Asr, Dhuhr, Fajr, Isha, Maghrib};

fn defaults() -> Vec<NotificationRule> {
    SettingsJson::create_default_notification_rules()
}

/// One edit, saved and read back, as the UI does on every press.
fn edit(rules: &mut Vec<NotificationRule>, change: impl FnOnce(&mut AlertChoices)) -> AlertChoices {
    let mut choices = AlertChoices::load(rules);
    change(&mut choices);
    *rules = choices.save(rules);
    AlertChoices::load(rules)
}

fn set(prayers: &[PrayerEvent]) -> BTreeSet<PrayerEvent> {
    prayers.iter().copied().collect()
}

fn at(hour: u32, minute: u32) -> DateTime<FixedOffset> {
    FixedOffset::east_opt(3600)
        .unwrap()
        .with_ymd_and_hms(2026, 1, 15, hour, minute, 0)
        .unwrap()
}

/// Everything that would fire on a Thursday with these rules.
fn planned(rules: &[NotificationRule]) -> Vec<PlannedNotification> {
    let times: BTreeMap<_, _> = [
        (Fajr, at(6, 0)),
        (Dhuhr, at(13, 0)),
        (Asr, at(16, 0)),
        (Maghrib, at(18, 30)),
        (Isha, at(20, 0)),
    ]
    .into();
    let schedule = PrayerSchedule {
        date: NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        location_id: Uuid::nil(),
        calculation_profile_id: "algeria".into(),
        time_zone_id: "Africa/Algiers".into(),
        raw_times: times.clone(),
        times,
    };
    NotificationPlanner::plan(&schedule, rules, at(0, 0), true)
}

fn fire_times(
    rules: &[NotificationRule],
    kind: PlannedNotificationKind,
) -> Vec<(PrayerEvent, DateTime<FixedOffset>)> {
    planned(rules)
        .into_iter()
        .filter(|n| n.kind == kind)
        .map(|n| (n.prayer, n.fire_at))
        .collect()
}

fn before_fires(rules: &[NotificationRule], prayer: PrayerEvent) -> Option<DateTime<FixedOffset>> {
    fire_times(rules, PlannedNotificationKind::BeforePrayer)
        .into_iter()
        .find(|(p, _)| *p == prayer)
        .map(|(_, t)| t)
}

fn exception(rules: &[NotificationRule], prayer: PrayerEvent) -> Option<&NotificationRule> {
    let id = NotificationRulesComposer::before_exception_id(prayer);
    rules.iter().find(|r| r.id == id)
}

#[test]
fn default_rules_load_and_save_unchanged() {
    let choices = AlertChoices::load(&defaults());

    assert!(choices.at_prayer.is_on());
    assert!(choices.before.is_on());
    assert_eq!(choices.at_prayer.channels, NotificationChannel::ALL);
    assert_eq!(
        choices.before.channels,
        NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::OVERLAY)
    );
    assert_eq!(choices.general_minutes, 15);
    assert_eq!(choices.prayer_minutes, BTreeMap::from([(Fajr, 30)]));
    assert_eq!(choices.save(&defaults()), defaults());
}

#[test]
fn a_switched_off_prayer_is_cancelled_and_stays_off() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| {
        c.toggle_prayer(BeforePrayer, Asr);
        c.toggle_prayer(AtPrayer, Maghrib);
    });

    assert_eq!(choices.before.prayers, set(&[Fajr, Dhuhr, Maghrib, Isha]));
    assert_eq!(choices.at_prayer.prayers, set(&[Fajr, Dhuhr, Asr, Isha]));
    let cancel = exception(&rules, Asr).expect("a cancelling exception");
    assert!(!cancel.enabled);
    assert_eq!(cancel.offset_minutes, Some(0));
    assert_eq!(before_fires(&rules, Asr), None);
    assert_eq!(before_fires(&rules, Maghrib), Some(at(18, 15)));
    let starts: Vec<_> = fire_times(&rules, PlannedNotificationKind::PrayerStart)
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(starts, vec![Fajr, Dhuhr, Asr, Isha]);
}

#[test]
fn minutes_of_a_prayer_override_the_general_ones() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| c.set_prayer_minutes(Maghrib, Some(20)));

    assert_eq!(choices.prayer_minutes.get(&Maghrib), Some(&20));
    assert_eq!(before_fires(&rules, Maghrib), Some(at(18, 10)));
    assert_eq!(before_fires(&rules, Isha), Some(at(19, 45)));
}

#[test]
fn no_exception_for_empty_minutes_or_the_general_value() {
    let mut rules = defaults();
    edit(&mut rules, |c| c.set_prayer_minutes(Maghrib, Some(20)));

    edit(&mut rules, |c| {
        c.set_prayer_minutes(Maghrib, None);
        c.set_prayer_minutes(Fajr, Some(15));
    });

    assert!(exception(&rules, Maghrib).is_none());
    assert!(exception(&rules, Fajr).is_none());
    assert_eq!(before_fires(&rules, Fajr), Some(at(5, 45)));
}

#[test]
fn minutes_stay_within_their_limits() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| {
        c.set_general_minutes(999);
        c.set_prayer_minutes(Asr, Some(0));
        c.set_prayer_minutes(Isha, Some(500));
    });

    assert_eq!(choices.general_minutes, 180);
    assert_eq!(choices.prayer_minutes.get(&Asr), Some(&1));
    // Isha is capped to the general value, so it needs no row of its own.
    assert_eq!(choices.prayer_minutes.get(&Isha), None);
}

#[test]
fn changing_the_general_minutes_keeps_the_prayer_ones() {
    let mut rules = defaults();

    // Passes through the Fajr value on the way up.
    edit(&mut rules, |c| c.set_general_minutes(30));
    let choices = edit(&mut rules, |c| c.set_general_minutes(35));

    assert_eq!(choices.prayer_minutes.get(&Fajr), Some(&30));
    assert_eq!(before_fires(&rules, Fajr), Some(at(5, 30)));
    assert_eq!(before_fires(&rules, Dhuhr), Some(at(12, 25)));
}

#[test]
fn zero_general_minutes_leaves_only_the_prayers_with_their_own() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| c.set_general_minutes(0));

    assert_eq!(choices.general_minutes, 0);
    assert!(choices.before.is_on());
    assert_eq!(
        fire_times(&rules, PlannedNotificationKind::BeforePrayer),
        vec![(Fajr, at(5, 30))]
    );
}

#[test]
fn switching_a_card_off_silences_it_and_on_again_keeps_the_choices() {
    let mut rules = defaults();
    edit(&mut rules, |c| {
        c.toggle_prayer(BeforePrayer, Asr);
        c.toggle_prayer(AtPrayer, Dhuhr);
        c.set_prayer_minutes(Maghrib, Some(20));
    });
    let chosen = AlertChoices::load(&rules);

    let off = edit(&mut rules, |c| {
        c.toggle_card(BeforePrayer);
        c.toggle_card(AtPrayer);
    });

    assert!(!off.before.is_on());
    assert!(!off.at_prayer.is_on());
    // Fajr and Maghrib have their own minutes and must be silent too.
    assert_eq!(planned(&rules), Vec::new());
    assert_eq!(off.before.prayers, chosen.before.prayers);
    assert_eq!(off.at_prayer.prayers, chosen.at_prayer.prayers);
    assert_eq!(off.prayer_minutes, chosen.prayer_minutes);

    let on = edit(&mut rules, |c| {
        c.toggle_card(BeforePrayer);
        c.toggle_card(AtPrayer);
    });

    assert_eq!(on, chosen);
    assert_eq!(before_fires(&rules, Maghrib), Some(at(18, 10)));
}

#[test]
fn a_card_with_no_prayer_reads_off() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| {
        for prayer in PrayerEvent::FIVE_DAILY {
            c.toggle_prayer(AtPrayer, prayer);
            c.toggle_prayer(BeforePrayer, prayer);
        }
    });

    assert!(!choices.at_prayer.is_on());
    assert!(!choices.before.is_on());
    assert_eq!(choices.at_prayer.prayers, BTreeSet::new());
    assert_eq!(choices.before.prayers, BTreeSet::new());
    assert_eq!(planned(&rules), Vec::new());
}

#[test]
fn an_empty_card_switches_on_with_all_five_or_with_the_prayer_picked() {
    let mut rules = defaults();
    edit(&mut rules, |c| {
        for prayer in PrayerEvent::FIVE_DAILY {
            c.toggle_prayer(AtPrayer, prayer);
            c.toggle_prayer(BeforePrayer, prayer);
        }
    });

    let choices = edit(&mut rules, |c| {
        c.toggle_card(AtPrayer);
        c.toggle_prayer(BeforePrayer, Fajr);
    });

    assert!(choices.at_prayer.is_on());
    assert_eq!(choices.at_prayer.prayers, set(&PrayerEvent::FIVE_DAILY));
    assert!(choices.before.is_on());
    assert_eq!(choices.before.prayers, set(&[Fajr]));
}

#[test]
fn a_card_keeps_at_least_one_channel() {
    let mut rules = defaults();

    let choices = edit(&mut rules, |c| {
        c.toggle_channel(BeforePrayer, NotificationChannel::AUDIO);
        c.toggle_channel(BeforePrayer, NotificationChannel::OVERLAY);
        c.toggle_channel(AtPrayer, NotificationChannel::OVERLAY);
    });

    assert_eq!(
        choices.before.channels,
        NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::AUDIO)
    );
    assert_eq!(
        choices.at_prayer.channels,
        NotificationChannel::WINDOWS_TOAST.union(NotificationChannel::AUDIO)
    );
    // An override fires on the same channels as the general rule.
    assert_eq!(
        exception(&rules, Fajr).unwrap().channels,
        choices.before.channels
    );

    // As on Windows, emptying the list falls back to a default.
    let choices = edit(&mut rules, |c| {
        c.toggle_channel(BeforePrayer, NotificationChannel::WINDOWS_TOAST);
        c.toggle_channel(BeforePrayer, NotificationChannel::AUDIO);
        c.toggle_channel(AtPrayer, NotificationChannel::WINDOWS_TOAST);
        c.toggle_channel(AtPrayer, NotificationChannel::AUDIO);
    });

    assert_eq!(choices.before.channels, NotificationChannel::WINDOWS_TOAST);
    assert_eq!(choices.at_prayer.channels, NotificationChannel::ALL);
}

#[test]
fn unknown_fields_of_a_rule_survive_an_edit() {
    let mut rules = defaults();
    rules[0].extra.insert("fromTheFuture".into(), json!(7));

    edit(&mut rules, |c| c.toggle_card(AtPrayer));

    assert_eq!(rules[0].extra.get("fromTheFuture"), Some(&json!(7)));
}

#[test]
fn minute_steps_go_by_five() {
    assert_eq!(step_minutes(15, true, 0), 20);
    assert_eq!(step_minutes(15, false, 0), 10);
    assert_eq!(step_minutes(7, true, 1), 10);
    assert_eq!(step_minutes(7, false, 1), 5);
    assert_eq!(step_minutes(5, false, 1), 1);
    assert_eq!(step_minutes(5, false, 0), 0);
    assert_eq!(step_minutes(0, false, 0), 0);
    assert_eq!(step_minutes(1, true, 1), 5);
    assert_eq!(step_minutes(180, true, 0), 180);
}

#[test]
fn rules_with_other_ids_are_read_as_the_composer_reads_them() {
    let mut rules = defaults();
    for rule in &mut rules {
        rule.id = Uuid::new_v4();
    }
    rules[1].target_prayers = vec![Fajr, Asr];

    let choices = AlertChoices::load(&rules);

    assert_eq!(choices.before.prayers, set(&[Fajr, Asr]));
    assert_eq!(choices.prayer_minutes, BTreeMap::from([(Fajr, 30)]));
}

/// Fajr is the only prayer of the pre-alert card, with 30 minutes of its own.
fn only_fajr_at_30(general: i32) -> Vec<NotificationRule> {
    let mut rules = defaults();
    edit(&mut rules, |c| {
        c.set_general_minutes(general);
        for prayer in [Dhuhr, Asr, Maghrib, Isha] {
            c.toggle_prayer(BeforePrayer, prayer);
        }
        c.set_prayer_minutes(Fajr, Some(30));
    });
    rules
}

#[test]
fn a_single_chosen_prayer_keeps_its_own_minutes() {
    for general in [15, 0] {
        let rules = only_fajr_at_30(general);
        let choices = AlertChoices::load(&rules);
        assert_eq!(choices.before.prayers, set(&[Fajr]), "general {general}");
        assert_eq!(choices.prayer_minutes, [(Fajr, 30)].into());
        assert_eq!(choices.general_minutes, general);
        assert_eq!(
            fire_times(&rules, PlannedNotificationKind::BeforePrayer),
            [(Fajr, at(5, 30))],
            "general {general}"
        );
    }
}

#[test]
fn a_single_chosen_prayer_survives_the_card_going_off_and_on() {
    let mut rules = only_fajr_at_30(15);
    edit(&mut rules, |c| c.toggle_card(BeforePrayer));
    assert!(fire_times(&rules, PlannedNotificationKind::BeforePrayer).is_empty());

    let on = edit(&mut rules, |c| c.toggle_card(BeforePrayer));
    assert_eq!(on.before.prayers, set(&[Fajr]));
    assert_eq!(before_fires(&rules, Fajr), Some(at(5, 30)));
    assert_eq!(before_fires(&rules, Asr), None);
}

#[test]
fn rows_left_on_under_a_switched_off_general_rule_are_disabled() {
    // As Windows and the previous Linux build left them: the general rule is
    // off, Fajr's own row is still on, so the card reads off while it fires.
    let mut rules = defaults();
    let general_id = NotificationRulesComposer::before_general_rule_id();
    rules
        .iter_mut()
        .find(|r| r.id == general_id)
        .unwrap()
        .enabled = false;
    assert!(!AlertChoices::load(&rules).before.is_on());
    assert_eq!(before_fires(&rules, Fajr), Some(at(5, 30)));

    let mut rules = disable_orphan_exceptions(rules);

    assert!(fire_times(&rules, PlannedNotificationKind::BeforePrayer).is_empty());
    assert_eq!(
        fire_times(&rules, PlannedNotificationKind::PrayerStart).len(),
        5
    );
    let choices = AlertChoices::load(&rules);
    assert_eq!(choices.prayer_minutes, [(Fajr, 30)].into());
    edit(&mut rules, |c| c.toggle_card(BeforePrayer));
    assert_eq!(before_fires(&rules, Fajr), Some(at(5, 30)));
}

#[test]
fn rules_saved_here_never_need_that_repair() {
    let chosen: [&[PrayerEvent]; 4] = [&[], &[Fajr], &[Asr, Isha], &PrayerEvent::FIVE_DAILY];
    for general in [0, 15] {
        for prayers in chosen {
            for enabled in [true, false] {
                let mut choices = AlertChoices::load(&defaults());
                choices.general_minutes = general;
                choices.before.enabled = enabled;
                choices.before.prayers = set(prayers);
                let saved = choices.save(&defaults());
                assert_eq!(
                    disable_orphan_exceptions(saved.clone()),
                    saved,
                    "general {general}, {prayers:?}, enabled {enabled}"
                );
            }
        }
    }
    assert_eq!(disable_orphan_exceptions(defaults()), defaults());
}

/// Both cards on "Desktop Notification" only.
fn notification_only() -> AppSettings {
    let mut settings = SettingsJson::create_default();
    edit(&mut settings.notification_rules, |c| {
        c.toggle_channel(AtPrayer, NotificationChannel::OVERLAY);
        c.toggle_channel(AtPrayer, NotificationChannel::AUDIO);
        c.toggle_channel(BeforePrayer, NotificationChannel::OVERLAY);
    });
    settings
}

fn channels(settings: &AppSettings) -> (NotificationChannel, NotificationChannel) {
    let choices = AlertChoices::load(&settings.notification_rules);
    (choices.at_prayer.channels, choices.before.channels)
}

const TOAST: NotificationChannel = NotificationChannel::WINDOWS_TOAST;

#[test]
fn notification_only_survives_save_and_reload() {
    let dir = std::env::temp_dir().join(format!("samt-toast-only-{}", std::process::id()));
    let store = SettingsStore::new(dir.join("settings.json"));

    store.save(&notification_only()).unwrap();
    let loaded = store.load_or_default();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(channels(&loaded), (TOAST, TOAST));
}

#[test]
fn toast_only_rules_are_upgraded_only_in_a_legacy_file() {
    let audio = |source, sound_id: Option<&str>| AudioProfile {
        source,
        sound_id: sound_id.map(Into::into),
        ..Default::default()
    };
    let loaded = |default_audio| {
        let settings = AppSettings {
            default_audio,
            ..notification_only()
        };
        let json = SettingsJson::serialize(&settings).unwrap();
        channels(&SettingsJson::deserialize(&json).unwrap())
    };
    let upgraded = (
        NotificationChannel::ALL,
        TOAST.union(NotificationChannel::OVERLAY),
    );

    assert_eq!(loaded(audio(AudioSource::WindowsDefault, None)), upgraded);
    assert_eq!(loaded(audio(AudioSource::Bundled, None)), upgraded);
    assert_eq!(
        loaded(audio(AudioSource::Bundled, Some("takbir"))),
        (TOAST, TOAST)
    );
    assert_eq!(loaded(SettingsJson::create_default_audio()), (TOAST, TOAST));
}
