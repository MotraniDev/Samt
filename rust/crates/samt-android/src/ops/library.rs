//! `library.*`: the Adhkar collections and reader, the Hijri month and the Qibla.
//!
//! Reading progress and the text size are Android's own, so they live in `adhkar.json`
//! next to `settings.json`, which keeps the desktop schema.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use samt_core::{
    AdhkarAutoAdvance, AdhkarBasmala, AdhkarCatalog, AdhkarCollection, AdhkarCollectionKind,
    AdhkarItem, AdhkarLibraryGroup, AdhkarReadingSession, AppSettings, CalendarCountryResolver,
    HijriConverter, KnownLocations, LatinDigits, LocationProfile, QiblaCalculator,
    SpecialDayResolver, SpecialDaySource,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::backup::Refusal;
use crate::reply::{self, OpError, OpResult};
use crate::store;

const DEFAULT_TEXT_STEP: u8 = 2;
const MAX_TEXT_STEP: u8 = 5;
/// A reading started before midnight goes on after it, if it was not left for this long.
const OVERNIGHT_MS: i64 = 2 * 60 * 60 * 1000;
/// The last Hijri year a month can be asked for.
const MAX_HIJRI_YEAR: i32 = 9000;

pub(crate) fn run(name: &str, args: Value) -> Option<OpResult> {
    Some(match name {
        "adhkar" => reply::args(args).and_then(adhkar),
        "reader" => reply::args(args).and_then(reader),
        "count" => reply::args(args).and_then(count),
        "finishItem" => reply::args(args).and_then(finish_item),
        "seek" => reply::args(args).and_then(seek),
        "reset" => reply::args(args).and_then(reset),
        "setTextStep" => reply::args(args).and_then(set_text_step),
        "setAutoAdvance" => reply::args(args).and_then(set_auto_advance),
        "month" => reply::args(args).and_then(month),
        "qibla" => reply::args(args).and_then(qibla),
        _ => return None,
    })
}

// ---- what the phone remembers of the reading ----

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Shelf {
    text_step: Option<u8>,
    /// By collection slug.
    progress: BTreeMap<String, Progress>,
}

impl Shelf {
    fn text_step(&self) -> u8 {
        self.text_step
            .unwrap_or(DEFAULT_TEXT_STEP)
            .min(MAX_TEXT_STEP)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// The day of the location the reading belongs to.
    day: NaiveDate,
    touched_ms: i64,
    index: usize,
    counts: BTreeMap<String, i32>,
}

/// One writer at a time.
static SHELF: Mutex<()> = Mutex::new(());

pub(super) const SHELF_FILE: &str = "adhkar.json";

fn shelf_file(settings_path: &str) -> PathBuf {
    PathBuf::from(settings_path).with_file_name(SHELF_FILE)
}

/// Whether a text of a backup can become `adhkar.json`.
pub(super) fn check_shelf(text: &str) -> Result<(), Refusal> {
    // An object: serde would also read a struct from a list.
    let object: serde_json::Map<String, Value> =
        serde_json::from_str(text).map_err(|_| Refusal::Damaged)?;
    serde_json::from_value::<Shelf>(Value::Object(object))
        .map(drop)
        .map_err(|_| Refusal::Damaged)
}

/// A missing or damaged file is an empty one: only a day's counting and the text size
/// are in it.
fn load_shelf(settings_path: &str) -> Shelf {
    std::fs::read(shelf_file(settings_path))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn update_shelf<T>(
    settings_path: &str,
    change: impl FnOnce(&mut Shelf) -> T,
) -> Result<T, OpError> {
    let _writing = SHELF.lock().unwrap_or_else(PoisonError::into_inner);
    let mut shelf = load_shelf(settings_path);
    let result = change(&mut shelf);
    let file = shelf_file(settings_path);
    let part = file.with_extension("part");
    std::fs::write(&part, serde_json::to_vec(&shelf)?)?;
    std::fs::rename(&part, &file)?;
    Ok(result)
}

// ---- the moment of a request ----

/// Where and when: the active location of the settings and its civil day.
struct Here {
    settings: AppSettings,
    location: LocationProfile,
    now_ms: i64,
    today: NaiveDate,
}

impl Here {
    fn new(path: &str, now_ms: Option<i64>) -> Result<Self, OpError> {
        let now = match now_ms {
            Some(ms) => DateTime::from_timestamp_millis(ms)
                .ok_or_else(|| OpError::invalid_field("nowMs"))?,
            None => Utc::now(),
        };
        let settings = store::load(path);
        let location = settings
            .get_active_location()
            .cloned()
            .unwrap_or_else(KnownLocations::kennadsa);
        let zone = KnownLocations::resolve_timezone(
            &location.time_zone_id,
            location.country_code.as_deref(),
        );
        Ok(Self {
            settings,
            location,
            now_ms: now.timestamp_millis(),
            today: now.with_timezone(&zone).date_naive(),
        })
    }

    /// Whether a kept reading is still the one in hand.
    fn current(&self, progress: &Progress) -> bool {
        progress.day == self.today
            || self.now_ms.abs_diff(progress.touched_ms) < OVERNIGHT_MS.unsigned_abs()
    }
}

// ---- Adhkar ----

fn collection_of(slug: &str) -> Result<&'static AdhkarCollection, OpError> {
    AdhkarCollectionKind::parse_slug(slug)
        .map(AdhkarCatalog::get)
        .ok_or_else(|| OpError::new("unknown_collection"))
}

/// A kept reading of one collection, under the counting rules of `samt-core`.
struct Reading {
    collection: &'static AdhkarCollection,
    session: AdhkarReadingSession,
    index: usize,
}

impl Reading {
    fn of(here: &Here, shelf: &Shelf, collection: &'static AdhkarCollection) -> Self {
        let kept = shelf
            .progress
            .get(collection.kind.slug())
            .filter(|p| here.current(p));
        let mut session = AdhkarReadingSession::new();
        session.bind(collection.kind, true);
        for item in &collection.items {
            let count = kept
                .and_then(|p| p.counts.get(&item.id))
                .copied()
                .unwrap_or(0);
            for _ in 0..count.min(AdhkarReadingSession::get_target(item)) {
                session.increment(item);
            }
        }
        let last = collection.items.len().saturating_sub(1);
        Self {
            collection,
            session,
            index: kept.map_or(0, |p| p.index.min(last)),
        }
    }

    fn keep(&self, here: &Here, shelf: &mut Shelf) {
        let counts = self
            .collection
            .items
            .iter()
            .map(|item| (item.id.clone(), self.session.get_count(&item.id)))
            .filter(|&(_, count)| count > 0)
            .collect();
        shelf.progress.insert(
            self.collection.kind.slug().into(),
            Progress {
                day: here.today,
                touched_ms: here.now_ms,
                index: self.index,
                counts,
            },
        );
    }

    fn complete(&self) -> bool {
        self.session.completed_item_count() == self.collection.items.len()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryArgs {
    path: String,
    now_ms: Option<i64>,
}

fn adhkar(args: LibraryArgs) -> OpResult {
    let here = Here::new(&args.path, args.now_ms)?;
    let shelf = load_shelf(&args.path);
    let groups: Vec<Value> = AdhkarLibraryGroup::ALL
        .into_iter()
        .map(|group| {
            let collections: Vec<Value> = AdhkarCatalog::by_group(group)
                .into_iter()
                .map(|c| {
                    json!({
                        "slug": c.kind.slug(),
                        "items": c.items.len(),
                        "done": Reading::of(&here, &shelf, c).session.completed_item_count(),
                    })
                })
                .collect();
            let key = group.i18n_key().rsplit('.').next();
            json!({ "key": key, "collections": collections })
        })
        .collect();
    Ok(json!({ "groups": groups }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CollectionArgs {
    path: String,
    now_ms: Option<i64>,
    slug: String,
}

fn item_view(item: &AdhkarItem, session: &AdhkarReadingSession) -> Value {
    let body = LatinDigits::ensure_latin(AdhkarBasmala::body_arabic(item));
    // The end-of-ayah mark overlaps the letters in Noto Naskh: such texts read in Amiri.
    let quranic = AdhkarBasmala::shows_basmala(item) || body.contains('\u{06DD}');
    json!({
        "id": item.id,
        "body": body,
        "istiadhah": AdhkarBasmala::shows_istiadhah(item)
            .then_some(AdhkarBasmala::ISTIADHAH_CHROME_TEXT),
        "basmala": AdhkarBasmala::shows_basmala(item).then_some(AdhkarBasmala::CHROME_TEXT),
        "quranic": quranic,
        "benefit": item.benefit_text.as_deref().map(LatinDigits::ensure_latin),
        "reference": item.reference.as_deref().map(LatinDigits::ensure_latin),
        "target": AdhkarReadingSession::get_target(item),
        "count": session.get_count(&item.id),
    })
}

fn reader(args: CollectionArgs) -> OpResult {
    let collection = collection_of(&args.slug)?;
    let here = Here::new(&args.path, args.now_ms)?;
    let shelf = load_shelf(&args.path);
    let reading = Reading::of(&here, &shelf, collection);
    let items: Vec<Value> = collection
        .items
        .iter()
        .map(|item| item_view(item, &reading.session))
        .collect();
    Ok(json!({
        "slug": collection.kind.slug(),
        "items": items,
        "index": reading.index,
        "complete": reading.complete(),
        "autoAdvance": here.settings.adhkar_auto_advance_enabled,
        "textStep": shelf.text_step(),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemArgs {
    path: String,
    now_ms: Option<i64>,
    slug: String,
    item_id: String,
}

/// Applies `change` to one item and answers with where the reading stands.
fn counted(args: ItemArgs, change: fn(&mut AdhkarReadingSession, &AdhkarItem)) -> OpResult {
    let collection = collection_of(&args.slug)?;
    let index = collection
        .items
        .iter()
        .position(|item| item.id == args.item_id)
        .ok_or_else(|| OpError::new("unknown_item"))?;
    let item = &collection.items[index];
    let here = Here::new(&args.path, args.now_ms)?;
    update_shelf(&args.path, |shelf| {
        let mut reading = Reading::of(&here, shelf, collection);
        let item_was_done = reading.session.is_item_complete(item);
        let was_complete = reading.complete();
        change(&mut reading.session, item);
        reading.index = index;
        reading.keep(&here, shelf);

        let advance = !item_was_done
            && AdhkarAutoAdvance::should_advance(
                here.settings.adhkar_auto_advance_enabled,
                reading.session.is_item_complete(item),
                index,
                collection.items.len(),
            );
        json!({
            "count": reading.session.get_count(&item.id),
            "advanceTo": advance.then_some(index + 1),
            "complete": reading.complete(),
            "completedNow": reading.complete() && !was_complete,
        })
    })
}

fn count(args: ItemArgs) -> OpResult {
    counted(args, |session, item| {
        session.increment(item);
    })
}

fn finish_item(args: ItemArgs) -> OpResult {
    counted(args, AdhkarReadingSession::mark_complete)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeekArgs {
    path: String,
    now_ms: Option<i64>,
    slug: String,
    index: usize,
}

/// Remembers the item on screen.
fn seek(args: SeekArgs) -> OpResult {
    let collection = collection_of(&args.slug)?;
    let here = Here::new(&args.path, args.now_ms)?;
    update_shelf(&args.path, |shelf| {
        let mut reading = Reading::of(&here, shelf, collection);
        reading.index = args.index.min(collection.items.len().saturating_sub(1));
        reading.keep(&here, shelf);
        json!({ "index": reading.index })
    })
}

fn reset(args: CollectionArgs) -> OpResult {
    let collection = collection_of(&args.slug)?;
    update_shelf(&args.path, |shelf| {
        shelf.progress.remove(collection.kind.slug());
        json!({ "index": 0 })
    })
}

#[derive(Deserialize)]
struct TextStepArgs {
    path: String,
    step: u8,
}

fn set_text_step(args: TextStepArgs) -> OpResult {
    update_shelf(&args.path, |shelf| {
        shelf.text_step = Some(args.step.min(MAX_TEXT_STEP));
        json!({ "textStep": shelf.text_step() })
    })
}

#[derive(Deserialize)]
struct AutoAdvanceArgs {
    path: String,
    enabled: bool,
}

fn set_auto_advance(args: AutoAdvanceArgs) -> OpResult {
    store::update(&args.path, |settings| {
        settings.adhkar_auto_advance_enabled = args.enabled;
        Ok(())
    })?;
    Ok(json!({ "autoAdvance": args.enabled }))
}

// ---- Hijri calendar ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MonthArgs {
    path: String,
    now_ms: Option<i64>,
    /// Left out with `month`: the month of today.
    year: Option<i32>,
    month: Option<i32>,
}

fn civil_json(date: NaiveDate) -> Value {
    json!({
        "year": date.year(),
        "month": date.month(),
        "day": date.day(),
        // 1 is Monday, 7 is Sunday.
        "weekday": date.weekday().number_from_monday(),
    })
}

/// A Hijri month with its civil dates and special days, under the user's day offset.
fn month(args: MonthArgs) -> OpResult {
    let here = Here::new(&args.path, args.now_ms)?;
    let offset = HijriConverter::clamp_day_offset(here.settings.hijri_day_offset);
    let today = HijriConverter::from_gregorian(here.today, offset);
    let year = args.year.unwrap_or(today.year);
    let month = args.month.unwrap_or(today.month);
    if !(1..=MAX_HIJRI_YEAR).contains(&year) {
        return Err(OpError::invalid_field("year"));
    }
    if !(1..=12).contains(&month) {
        return Err(OpError::invalid_field("month"));
    }
    let country = CalendarCountryResolver::resolve(
        here.settings.calendar_country_override.as_deref(),
        here.location.country_code.as_deref(),
    );
    let cells: Vec<Value> =
        SpecialDayResolver::for_hijri_month(year, month, offset, Some(&country))
            .into_iter()
            .map(|cell| {
                let special: Vec<Value> = cell
                    .special_day
                    .iter()
                    .flat_map(|day| &day.definitions)
                    .map(|definition| {
                        json!({
                            "id": definition.id,
                            "source": match definition.source {
                                SpecialDaySource::Islamic => "islamic",
                                SpecialDaySource::Country => "country",
                            },
                            "commonlyObserved": definition.is_commonly_observed,
                        })
                    })
                    .collect();
                json!({
                    "day": cell.hijri.day,
                    "date": civil_json(cell.civil_date),
                    "today": cell.civil_date == here.today,
                    "special": special,
                })
            })
            .collect();
    let step = |delta: i32| {
        let months = year * 12 + (month - 1) + delta;
        json!({ "year": months.div_euclid(12), "month": months.rem_euclid(12) + 1 })
    };
    Ok(json!({
        "year": year,
        "month": month,
        "offset": offset,
        "previous": step(-1),
        "next": step(1),
        "cells": cells,
    }))
}

// ---- Qibla ----

fn qibla(args: LibraryArgs) -> OpResult {
    let location = Here::new(&args.path, args.now_ms)?.location;
    let info = QiblaCalculator::calculate(location.latitude, location.longitude);
    Ok(json!({
        "location": location.display_name,
        "latitude": location.latitude,
        "longitude": location.longitude,
        "bearing": info.bearing_degrees,
        "distanceKm": info.distance_km,
        "octant": QiblaCalculator::compass_octant_key(info.bearing_degrees),
        "atKaaba": info.is_at_kaaba,
    }))
}
