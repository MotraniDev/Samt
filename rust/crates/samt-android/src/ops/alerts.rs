//! `alerts.*`: the alert choices of `settings.json`, edited with the desktop rules of
//! `samt-core`, and the alerts they plan.
//!
//! Android has no overlay window, so the desktop channels read as: `Audio` is the sound,
//! `Overlay` is the banner over other apps, and every alert is a notification.

use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use samt_core::alert_rules::{
    AlertCard, AlertChoices, AlertSide, MAX_MINUTES, disable_orphan_exceptions,
};
use samt_core::{
    AppSettings, BuiltInSoundIds, FridayTimeMode, KnownLocations, LatinDigits, NotificationChannel,
    NotificationPlanner, PlannedNotification, PlannedNotificationKind, PrayerEngine, PrayerEvent,
    SettingsJson, ramadan,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::reply::{self, OpError, OpResult};
use crate::store;

/// The sounds the app carries or makes, for each use.
const ADHAN_SOUNDS: [&str; 6] = [
    BuiltInSoundIds::ADHAN_ALAQSA,
    BuiltInSoundIds::ADHAN_EGYPT,
    BuiltInSoundIds::ADHAN_ABDUL_BASIT,
    BuiltInSoundIds::ADHAN_ABDUL_GHAFFAR,
    BuiltInSoundIds::ADHAN_ABDUL_HAKAM,
    BuiltInSoundIds::SILENT,
];
const PRE_ALERT_SOUNDS: [&str; 4] = [
    BuiltInSoundIds::TAKBIR,
    BuiltInSoundIds::HAYYA_ALA_SALAH,
    BuiltInSoundIds::SOFT_TONE,
    BuiltInSoundIds::SILENT,
];

/// The key of `settings.json` for what only Android has. The desktop apps keep it.
const EXTRA_KEY: &str = "androidAlerts";

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    Some(match name {
        "get" => reply::args(args).map(get),
        "update" => reply::args(args).and_then(update),
        "plan" => reply::args(args).and_then(plan),
        _ => return None,
    })
}

/// Volume and mute: the desktop keeps neither in the file.
#[derive(Clone, Copy)]
struct Phone {
    volume: i64,
    muted: bool,
}

impl Phone {
    fn of(settings: &AppSettings) -> Self {
        let kept = settings.extra.get(EXTRA_KEY);
        Self {
            volume: kept
                .and_then(|v| v.get("volume"))
                .and_then(Value::as_i64)
                .map_or(100, |v| v.clamp(0, 100)),
            muted: kept
                .and_then(|v| v.get("muted"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    fn keep(self, settings: &mut AppSettings) {
        settings.extra.insert(
            EXTRA_KEY.into(),
            json!({ "volume": self.volume, "muted": self.muted }),
        );
    }
}

/// The rules the planner follows: a switched-off card cancels its prayers' own rows.
fn rules_of(settings: &AppSettings) -> Vec<samt_core::NotificationRule> {
    disable_orphan_exceptions(settings.notification_rules.clone())
}

/// A stored sound the phone does not have, such as a file added on the desktop, plays
/// as the usual one.
fn known_sound<'a>(stored: &'a str, list: &[&str], usual: &'a str) -> &'a str {
    if list.contains(&stored) {
        stored
    } else {
        usual
    }
}

fn adhan_of(settings: &AppSettings) -> &str {
    known_sound(
        &settings.adhan_sound_id,
        &ADHAN_SOUNDS,
        BuiltInSoundIds::ADHAN_ALAQSA,
    )
}

fn pre_alert_of(settings: &AppSettings) -> &str {
    known_sound(
        &settings.pre_alert_sound_id,
        &PRE_ALERT_SOUNDS,
        BuiltInSoundIds::TAKBIR,
    )
}

fn card_view(card: &AlertCard) -> Value {
    json!({
        "enabled": card.is_on(),
        "prayers": card.prayers.iter().map(|p| p.as_str()).collect::<Vec<_>>(),
        "sound": card.channels.contains(NotificationChannel::AUDIO),
        "banner": card.channels.contains(NotificationChannel::OVERLAY),
    })
}

fn view(settings: &AppSettings) -> Value {
    let choices = AlertChoices::load(&rules_of(settings));
    let phone = Phone::of(settings);
    let mut before = card_view(&choices.before);
    before["minutes"] = json!(choices.general_minutes);
    before["prayerMinutes"] = json!(
        choices
            .prayer_minutes
            .iter()
            .map(|(prayer, &minutes)| (prayer.as_str(), minutes))
            .collect::<BTreeMap<_, _>>()
    );
    let location = settings.get_active_location();
    json!({
        "atPrayer": card_view(&choices.at_prayer),
        "before": before,
        "adhanSound": adhan_of(settings),
        "preAlertSound": pre_alert_of(settings),
        "volume": phone.volume,
        "muted": phone.muted,
        "showMissed": settings.show_missed_alert_on_resume,
        "friday": {
            "fixedTime": location
                .filter(|l| l.friday_time_mode == FridayTimeMode::FixedTime)
                .and_then(|l| l.fixed_friday_local_time)
                .map(|t| t.format("%H:%M").to_string()),
            "suppressDhuhr": location.is_none_or(|l| l.suppress_dhuhr_notifications_on_friday),
        },
        "adhkar": {
            "enabled": settings.adhkar_reminders_enabled,
            "morning": settings.adhkar_morning_enabled,
            "morningTime": settings.adhkar_morning_time,
            "evening": settings.adhkar_evening_enabled,
            "eveningTime": settings.adhkar_evening_time,
        },
    })
}

#[derive(Deserialize)]
struct PathArgs {
    path: String,
}

fn get(args: PathArgs) -> Value {
    view(&store::load(&args.path))
}

/// What one card is asked to change.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CardArgs {
    enabled: Option<bool>,
    /// Prayer to on or off. Prayers not named keep their state.
    prayers: Option<BTreeMap<String, bool>>,
    sound: Option<bool>,
    banner: Option<bool>,
    /// Before the prayer only: the minutes of every prayer without its own.
    minutes: Option<i32>,
    /// Before the prayer only: `null` returns a prayer to the general minutes.
    prayer_minutes: Option<BTreeMap<String, Option<i32>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FridayArgs {
    /// `HH:mm`, or empty to follow Dhuhr.
    fixed_time: Option<String>,
    suppress_dhuhr: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdhkarArgs {
    enabled: Option<bool>,
    morning: Option<bool>,
    morning_time: Option<String>,
    evening: Option<bool>,
    evening_time: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateArgs {
    path: String,
    at_prayer: Option<CardArgs>,
    before: Option<CardArgs>,
    adhan_sound: Option<String>,
    pre_alert_sound: Option<String>,
    volume: Option<i64>,
    muted: Option<bool>,
    show_missed: Option<bool>,
    friday: Option<FridayArgs>,
    adhkar: Option<AdhkarArgs>,
}

fn update(args: UpdateArgs) -> OpResult {
    let (settings, ()) = store::update(&args.path, |settings| {
        if args.at_prayer.is_some() || args.before.is_some() {
            let mut choices = AlertChoices::load(&rules_of(settings));
            if let Some(card) = &args.at_prayer {
                change_card(&mut choices, AlertSide::AtPrayer, card)?;
            }
            if let Some(card) = &args.before {
                change_card(&mut choices, AlertSide::BeforePrayer, card)?;
            }
            settings.notification_rules = choices.save(&settings.notification_rules);
        }
        if let Some(sound) = args.adhan_sound {
            settings.adhan_sound_id = listed(sound, &ADHAN_SOUNDS, "adhanSound")?;
        }
        if let Some(sound) = args.pre_alert_sound {
            settings.pre_alert_sound_id = listed(sound, &PRE_ALERT_SOUNDS, "preAlertSound")?;
        }
        if args.volume.is_some() || args.muted.is_some() {
            let mut phone = Phone::of(settings);
            if let Some(volume) = args.volume {
                if !(0..=100).contains(&volume) {
                    return Err(OpError::invalid_field("volume"));
                }
                phone.volume = volume;
            }
            phone.muted = args.muted.unwrap_or(phone.muted);
            phone.keep(settings);
        }
        if let Some(show) = args.show_missed {
            settings.show_missed_alert_on_resume = show;
        }
        if let Some(friday) = args.friday {
            change_friday(settings, friday)?;
        }
        if let Some(adhkar) = args.adhkar {
            change_adhkar(settings, adhkar)?;
        }
        Ok(())
    })?;
    Ok(view(&settings))
}

fn listed(value: String, list: &[&str], field: &str) -> Result<String, OpError> {
    list.contains(&value.as_str())
        .then_some(value)
        .ok_or_else(|| OpError::invalid_field(field))
}

fn daily_prayer(name: &str, field: &str) -> Result<PrayerEvent, OpError> {
    PrayerEvent::parse_ignore_case(name)
        .filter(|p| PrayerEvent::FIVE_DAILY.contains(p))
        .ok_or_else(|| OpError::invalid_field(field))
}

fn card_of(choices: &mut AlertChoices, side: AlertSide) -> &mut AlertCard {
    match side {
        AlertSide::AtPrayer => &mut choices.at_prayer,
        AlertSide::BeforePrayer => &mut choices.before,
    }
}

fn change_card(
    choices: &mut AlertChoices,
    side: AlertSide,
    args: &CardArgs,
) -> Result<(), OpError> {
    for (name, &on) in args.prayers.iter().flatten() {
        let prayer = daily_prayer(name, "prayers")?;
        if card_of(choices, side).prayers.contains(&prayer) != on {
            choices.toggle_prayer(side, prayer);
        }
    }
    if let Some(enabled) = args.enabled
        && card_of(choices, side).is_on() != enabled
    {
        choices.toggle_card(side);
    }
    for (wanted, channel) in [
        (args.sound, NotificationChannel::AUDIO),
        (args.banner, NotificationChannel::OVERLAY),
    ] {
        let Some(wanted) = wanted else { continue };
        let channels = &mut card_of(choices, side).channels;
        let changed = if wanted {
            channels.union(channel)
        } else {
            channels.remove(channel)
        };
        // Not `toggle_channel`: its fallback would bring the sound back.
        *channels = if changed.is_empty() {
            NotificationChannel::WINDOWS_TOAST
        } else {
            changed
        };
    }
    if let Some(minutes) = args.minutes {
        if !(0..=MAX_MINUTES).contains(&minutes) {
            return Err(OpError::invalid_field("minutes"));
        }
        choices.set_general_minutes(minutes);
    }
    for (name, &minutes) in args.prayer_minutes.iter().flatten() {
        let prayer = daily_prayer(name, "prayerMinutes")?;
        if minutes.is_some_and(|m| !(1..=MAX_MINUTES).contains(&m)) {
            return Err(OpError::invalid_field("prayerMinutes"));
        }
        choices.set_prayer_minutes(prayer, minutes);
    }
    Ok(())
}

fn clock(value: &str, field: &str) -> Result<NaiveTime, OpError> {
    NaiveTime::parse_from_str(value.trim(), "%H:%M").map_err(|_| OpError::invalid_field(field))
}

fn change_friday(settings: &mut AppSettings, args: FridayArgs) -> Result<(), OpError> {
    let id = settings.get_active_location().map(|l| l.id);
    let location = settings
        .locations
        .iter_mut()
        .find(|l| Some(l.id) == id)
        .ok_or_else(|| OpError::new("unknown_location"))?;
    if let Some(time) = args.fixed_time {
        if time.trim().is_empty() {
            location.friday_time_mode = FridayTimeMode::FollowDhuhr;
            location.fixed_friday_local_time = None;
        } else {
            location.fixed_friday_local_time = Some(clock(&time, "fridayTime")?);
            location.friday_time_mode = FridayTimeMode::FixedTime;
        }
    }
    if let Some(suppress) = args.suppress_dhuhr {
        location.suppress_dhuhr_notifications_on_friday = suppress;
    }
    Ok(())
}

fn change_adhkar(settings: &mut AppSettings, args: AdhkarArgs) -> Result<(), OpError> {
    let time = |value: String| -> Result<String, OpError> {
        clock(&value, "adhkarTime")?;
        Ok(SettingsJson::normalize_clock_time(Some(&value), "00:00"))
    };
    if let Some(enabled) = args.enabled {
        settings.adhkar_reminders_enabled = enabled;
    }
    if let Some(on) = args.morning {
        settings.adhkar_morning_enabled = on;
    }
    if let Some(value) = args.morning_time {
        settings.adhkar_morning_time = time(value)?;
    }
    if let Some(on) = args.evening {
        settings.adhkar_evening_enabled = on;
    }
    if let Some(value) = args.evening_time {
        settings.adhkar_evening_time = time(value)?;
    }
    Ok(())
}

/// The days after today one plan looks at, unless asked otherwise, and at most.
const DEFAULT_DAYS: u32 = 3;
const MAX_DAYS: u32 = 14;
/// How far back `sinceMs` reaches.
const MAX_LOOK_BACK: TimeDelta = TimeDelta::days(2);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanArgs {
    path: String,
    now_ms: Option<i64>,
    /// Alerts after this moment; left out, only those after now.
    since_ms: Option<i64>,
    /// How many days to plan, today being the first.
    days: Option<u32>,
}

/// One alert, before it is written as JSON.
struct Alert {
    key: String,
    at: DateTime<FixedOffset>,
    what: What,
}

enum What {
    Prayer {
        planned: PlannedNotification,
        iftar: bool,
    },
    Adhkar(&'static str),
}

fn moment(ms: i64, field: &str) -> Result<DateTime<Utc>, OpError> {
    DateTime::from_timestamp_millis(ms).ok_or_else(|| OpError::invalid_field(field))
}

fn plan(args: PlanArgs) -> OpResult {
    let now = match args.now_ms {
        Some(ms) => moment(ms, "nowMs")?,
        None => Utc::now(),
    };
    let since = match args.since_ms {
        Some(ms) => moment(ms.max(0), "sinceMs")?.clamp(now - MAX_LOOK_BACK, now),
        None => now,
    };
    let days = args.days.unwrap_or(DEFAULT_DAYS);
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(OpError::invalid_field("days"));
    }

    let settings = store::load(&args.path);
    let location = settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let zone =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    let since = since.with_timezone(&zone).fixed_offset();
    let first = since.date_naive();
    let last = now.with_timezone(&zone).date_naive() + TimeDelta::days(i64::from(days) - 1);

    let mut found = Vec::new();
    // Nothing rings until the user has chosen a place and said yes to the first run.
    if settings.setup_wizard_completed {
        let profile = settings.get_active_calculation_profile();
        let rules = rules_of(&settings);
        for date in first.iter_days().take_while(|date| *date <= last) {
            let schedule = PrayerEngine::calculate(date, &location, &profile, Some(zone));
            for planned in NotificationPlanner::plan(
                &schedule,
                &rules,
                since,
                location.suppress_dhuhr_notifications_on_friday,
            ) {
                // The Friday time can be moved the same day and must then ring again.
                let key = if planned.prayer == PrayerEvent::Jumuah {
                    format!("{}-{}", planned.id, planned.fire_at.format("%H%M"))
                } else {
                    planned.id.clone()
                };
                found.push(Alert {
                    key,
                    at: planned.fire_at,
                    what: What::Prayer {
                        iftar: ramadan::is_iftar(planned.prayer, date, settings.hijri_day_offset),
                        planned,
                    },
                });
            }
            found.extend(
                adhkar_of(&settings, date, zone)
                    .into_iter()
                    .filter(|a| a.at > since),
            );
        }
    }
    found.sort_by_key(|alert| alert.at);

    let phone = Phone::of(&settings);
    let alerts: Vec<Value> = found
        .iter()
        .map(|alert| alert_json(alert, &settings, phone))
        .collect();
    Ok(json!({
        "alerts": alerts,
        "location": location.display_name,
        "language": settings.language,
        "volume": phone.volume,
        "muted": phone.muted,
        "showMissed": settings.show_missed_alert_on_resume,
    }))
}

fn adhkar_of(settings: &AppSettings, date: NaiveDate, zone: Tz) -> Vec<Alert> {
    if !settings.adhkar_reminders_enabled {
        return Vec::new();
    }
    [
        (
            "morning",
            settings.adhkar_morning_enabled,
            &settings.adhkar_morning_time,
        ),
        (
            "evening",
            settings.adhkar_evening_enabled,
            &settings.adhkar_evening_time,
        ),
    ]
    .into_iter()
    .filter(|(_, on, _)| *on)
    .filter_map(|(collection, _, time)| {
        let time = clock(time, "adhkarTime").ok()?;
        // A time skipped by daylight saving has no reminder that day.
        let at = zone.from_local_datetime(&date.and_time(time)).earliest()?;
        Some(Alert {
            key: format!("{}-adhkar-{collection}", date.format("%Y%m%d")),
            at: at.fixed_offset(),
            what: What::Adhkar(collection),
        })
    })
    .collect()
}

fn alert_json(alert: &Alert, settings: &AppSettings, phone: Phone) -> Value {
    let base = json!({
        "key": alert.key,
        "atMs": alert.at.timestamp_millis(),
        "quiet": phone.muted,
    });
    let rest = match &alert.what {
        What::Adhkar(collection) => json!({
            "kind": "adhkar",
            "prayer": null,
            "collection": collection,
            "prayerAtMs": null,
            "prayerTime": null,
            "minutes": null,
            "sound": null,
            "banner": false,
            "isIftar": false,
        }),
        What::Prayer { planned, iftar } => {
            let starts = planned.kind == PlannedNotificationKind::PrayerStart;
            let prayer_at = planned.fire_at
                + TimeDelta::minutes(i64::from(planned.offset_minutes.unwrap_or(0)));
            let chosen = if starts {
                adhan_of(settings)
            } else {
                pre_alert_of(settings)
            };
            let heard = !phone.muted
                && phone.volume > 0
                && chosen != BuiltInSoundIds::SILENT
                && planned.channels.contains(NotificationChannel::AUDIO);
            json!({
                "kind": if starts { "prayer" } else { "before" },
                "prayer": planned.prayer.as_str(),
                "collection": null,
                "prayerAtMs": prayer_at.timestamp_millis(),
                "prayerTime": LatinDigits::time_hm(prayer_at),
                "minutes": planned.offset_minutes,
                "sound": heard.then_some(chosen),
                "banner": !phone.muted && planned.channels.contains(NotificationChannel::OVERLAY),
                "isIftar": iftar,
            })
        }
    };
    let (Value::Object(mut all), Value::Object(rest)) = (base, rest) else {
        unreachable!("both are objects")
    };
    all.extend(rest);
    Value::Object(all)
}
