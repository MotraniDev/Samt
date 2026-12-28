//! `prayer.*`: methods, the Today screen's day, and tables of times.

use chrono::{DateTime, Datelike, NaiveDate, TimeDelta, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use samt_core::{
    AppSettings, CalculationMethods, HijriConverter, HijriDate, KnownLocations, LatinDigits,
    LocationProfile, PrayerEngine, PrayerEvent, PrayerSchedule, PrayerTimeline, TwilightKind,
    ramadan,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::reply::{self, OpError, OpResult};
use crate::store;

/// The longest table one request gives.
const MAX_DAYS: u32 = 400;

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    Some(match name {
        "methods" => Ok(methods()),
        "day" => reply::args(args).and_then(day),
        "times" => reply::args(args).and_then(times),
        _ => return None,
    })
}

fn methods() -> Value {
    CalculationMethods::all_presets()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "fajrAngle": p.fajr_angle_degrees,
                "ishaAngle": (p.isha.kind == TwilightKind::Angle).then_some(p.isha.angle_degrees),
                "ishaMinutes": (p.isha.kind == TwilightKind::MinutesAfter)
                    .then_some(p.isha.minutes_after),
            })
        })
        .collect()
}

/// The active location of the settings, with what is needed to calculate its days.
struct Calculator {
    settings: AppSettings,
    location: LocationProfile,
    zone: Tz,
}

impl Calculator {
    fn new(path: &str) -> Self {
        let settings = store::load(path);
        let location = settings
            .get_active_location()
            .cloned()
            .unwrap_or_else(KnownLocations::kennadsa);
        let zone = KnownLocations::resolve_timezone(
            &location.time_zone_id,
            location.country_code.as_deref(),
        );
        Self {
            settings,
            location,
            zone,
        }
    }

    fn schedule(&self, date: NaiveDate) -> PrayerSchedule {
        let profile = self.settings.get_active_calculation_profile();
        PrayerEngine::calculate(date, &self.location, &profile, Some(self.zone))
    }

    fn hijri(&self, date: NaiveDate) -> HijriDate {
        let offset = HijriConverter::clamp_day_offset(self.settings.hijri_day_offset);
        HijriConverter::from_gregorian(date, offset)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DayArgs {
    path: String,
    now_ms: Option<i64>,
}

fn day(args: DayArgs) -> OpResult {
    let now = match args.now_ms {
        Some(ms) => {
            DateTime::from_timestamp_millis(ms).ok_or_else(|| OpError::invalid_field("nowMs"))?
        }
        None => Utc::now(),
    };
    let calc = Calculator::new(&args.path);
    let now = now.with_timezone(&calc.zone).fixed_offset();
    let date = now.date_naive();
    let day = TimeDelta::days(1);
    let today = calc.schedule(date);
    let next = PrayerTimeline::get_next_with_tomorrow(&today, &calc.schedule(date + day), now);
    let previous =
        PrayerTimeline::get_previous_with_yesterday(&calc.schedule(date - day), &today, now);

    let offset = calc.settings.hijri_day_offset;
    let moment = |event: PrayerEvent, time: DateTime<chrono::FixedOffset>| {
        json!({
            "event": event.as_str(),
            "time": LatinDigits::time_hm(time),
            "epochMs": time.timestamp_millis(),
            "isIftar": ramadan::is_iftar(event, time.date_naive(), offset),
        })
    };

    let friday = date.weekday() == Weekday::Fri;
    let midday = if friday && today.jumuah().is_some() {
        PrayerEvent::Jumuah
    } else {
        PrayerEvent::Dhuhr
    };
    let shown = [
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        midday,
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
    ];
    let rows: Vec<Value> = shown
        .into_iter()
        .filter_map(|event| today.get(event).map(|time| (event, time)))
        .map(|(event, time)| {
            let mut row = moment(event, time);
            row["isNext"] = json!(next.is_some_and(|n| n.event == event && n.time == time));
            row["passed"] = json!(time <= now);
            row["adjustment"] = json!(calc.settings.get_minute_adjustment(event));
            row
        })
        .collect();

    let midnight_after = (date + day)
        .and_hms_opt(0, 0, 0)
        .and_then(|t| calc.zone.from_local_datetime(&t).earliest())
        // A zone that skips midnight for daylight saving starts its day an hour later.
        .or_else(|| {
            (date + day)
                .and_hms_opt(1, 0, 0)
                .and_then(|t| calc.zone.from_local_datetime(&t).earliest())
        })
        .ok_or_else(|| OpError::new("no start of the next day"))?;

    Ok(json!({
        "location": { "id": calc.location.id, "name": calc.location.display_name },
        "method": calc.settings.active_calculation_profile_id,
        "date": date_json(date),
        "hijri": calc.hijri(date),
        "isFriday": friday,
        "isRamadan": ramadan::is_ramadan(date, offset),
        "times": rows,
        "imsak": today.imsak().map(LatinDigits::time_hm),
        "midnight": today.midnight().map(LatinDigits::time_hm),
        "next": next.map(|n| moment(n.event, n.time)),
        "previous": previous.map(|(event, time)| moment(event, time)),
        "computedAtMs": now.timestamp_millis(),
        "dayEndsAtMs": midnight_after.timestamp_millis(),
    }))
}

fn date_json(date: NaiveDate) -> Value {
    json!({
        "year": date.year(),
        "month": date.month(),
        "day": date.day(),
        // 1 is Monday, 7 is Sunday.
        "weekday": date.weekday().number_from_monday(),
    })
}

#[derive(Deserialize)]
struct TimesArgs {
    path: String,
    /// `YYYY-MM-DD`, the first day.
    date: NaiveDate,
    #[serde(default = "one")]
    days: u32,
}

fn one() -> u32 {
    1
}

fn times(args: TimesArgs) -> OpResult {
    if !(1..=MAX_DAYS).contains(&args.days) {
        return Err(OpError::invalid_field("days"));
    }
    let calc = Calculator::new(&args.path);
    args.date
        .iter_days()
        .take(args.days as usize)
        .map(|date| {
            let times: Map<String, Value> = calc
                .schedule(date)
                .times
                .iter()
                .map(|(event, &time)| {
                    (
                        event.as_str().to_string(),
                        json!(LatinDigits::time_hm(time)),
                    )
                })
                .collect();
            Ok(json!({ "date": date_json(date), "hijri": calc.hijri(date), "times": times }))
        })
        .collect::<Result<Vec<_>, OpError>>()
        .map(Value::from)
}
