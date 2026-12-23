use std::{mem, thread};

use chrono::NaiveTime;
use rune::{Align, El, TextEdit, TextStyle, col, edit_access, text, text_input};
use samt_core::location_form::{
    LocationDraft, LocationFormError, delete_location, upsert_location,
};
use samt_core::places::{PlaceResult, add_place, parse_search_response};
use samt_core::{
    AsrMadhab, CalculationMethods, CalculationProfile, FridayTimeMode, LocationProfile,
    PrayerEvent, TwilightKind,
};
use uuid::Uuid;

use crate::i18n;
use crate::places::{SearchFailed, search_online};
use crate::rtl::{Direction, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{danger_button, pill_button, rewrite_typed, section_card, small_stepper};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SearchStatus {
    /// Nothing asked yet, or the results are showing.
    #[default]
    Idle,
    Searching,
    NoResults,
    Failed,
}

/// The city search card.
struct PlaceSearch {
    query: TextEdit,
    status: SearchStatus,
    results: Vec<PlaceResult>,
}

impl Default for PlaceSearch {
    fn default() -> Self {
        Self {
            query: TextEdit::new(String::new()),
            status: SearchStatus::Idle,
            results: Vec::new(),
        }
    }
}

impl PlaceSearch {
    fn finish(&mut self, outcome: Result<Vec<PlaceResult>, SearchFailed>) {
        (self.status, self.results) = match outcome {
            Ok(results) if results.is_empty() => (SearchStatus::NoResults, results),
            Ok(results) => (SearchStatus::Idle, results),
            Err(SearchFailed) => (SearchStatus::Failed, Vec::new()),
        };
    }
}

/// The add / edit location form.
pub(crate) struct LocationForm {
    /// Whether the calculation method list is open.
    pub(crate) methods_open: bool,
    /// The saved location being edited; `None` while adding.
    editing: Option<Uuid>,
    name: TextEdit,
    lat: TextEdit,
    lon: TextEdit,
    tz: TextEdit,
    country: TextEdit,
    friday_time: TextEdit,
    friday_mode: FridayTimeMode,
    suppress_dhuhr: bool,
    /// The outcome of the last Save.
    status: Option<Result<(), LocationFormError>>,
    search: PlaceSearch,
}

impl Default for LocationForm {
    fn default() -> Self {
        Self::new(None, LocationDraft::default())
    }
}

impl LocationForm {
    fn new(editing: Option<Uuid>, draft: LocationDraft) -> Self {
        Self {
            methods_open: false,
            editing,
            name: TextEdit::new(draft.name),
            lat: TextEdit::new(draft.latitude),
            lon: TextEdit::new(draft.longitude),
            tz: TextEdit::new(draft.time_zone_id),
            country: TextEdit::new(draft.country_code),
            friday_time: TextEdit::new(draft.fixed_friday_time),
            friday_mode: draft.friday_mode,
            suppress_dhuhr: draft.suppress_dhuhr_on_friday,
            status: None,
            search: PlaceSearch::default(),
        }
    }

    /// Puts another location in the fields; the search card keeps its state.
    fn show(&mut self, mut next: LocationForm) {
        next.search = mem::take(&mut self.search);
        *self = next;
    }

    fn edit(location: &LocationProfile) -> Self {
        Self::new(Some(location.id), LocationDraft::from_profile(location))
    }

    fn draft(&self) -> LocationDraft {
        LocationDraft {
            name: self.name.text.clone(),
            latitude: self.lat.text.clone(),
            longitude: self.lon.text.clone(),
            time_zone_id: self.tz.text.clone(),
            country_code: self.country.text.clone(),
            friday_mode: self.friday_mode,
            fixed_friday_time: self.friday_time.text.clone(),
            suppress_dhuhr_on_friday: self.suppress_dhuhr,
        }
    }
}

/// Snapshot scene `location_edit`: a saved location with a fixed Friday time, in the form.
pub(crate) fn scene_edit(s: &mut State) {
    s.tab = Tab::Locations;
    let Some(location) = s.settings.locations.first_mut() else {
        return;
    };
    location.friday_time_mode = FridayTimeMode::FixedTime;
    location.fixed_friday_local_time = NaiveTime::from_hms_opt(13, 30, 0);
    s.loc_form = LocationForm::edit(location);
}

fn error_key(error: LocationFormError) -> &'static str {
    match error {
        LocationFormError::Name => "locations.error_name",
        LocationFormError::Latitude => "locations.error_latitude",
        LocationFormError::Longitude => "locations.error_longitude",
        LocationFormError::TimeZone => "locations.error_timezone",
        LocationFormError::CountryCode => "locations.error_country",
        LocationFormError::FridayTime => "locations.error_friday_time",
    }
}

fn save_form(s: &mut State) {
    let profile = match s.loc_form.draft().validate() {
        Ok(profile) => profile,
        Err(error) => {
            s.loc_form.status = Some(Err(error));
            return;
        }
    };
    let editing = s.loc_form.editing;
    let mut saved = None;
    s.mutate_settings(|cfg| saved = Some(upsert_location(cfg, editing, profile)));
    // As on Windows, the form stays on what was just saved.
    if let Some(location) = s.settings.locations.iter().find(|l| Some(l.id) == saved) {
        s.loc_form.show(LocationForm::edit(location));
        s.loc_form.status = Some(Ok(()));
    }
}

/// Run on every change of a form field.
fn typed(form: &mut LocationForm, key: &str, field: fn(&mut LocationForm) -> &mut TextEdit) {
    // In a coordinate the Arabic decimal mark is the decimal point.
    let change: fn(&str) -> String = if matches!(key, "add/lat" | "add/lon") {
        |text| ensure_latin_digits(text).replace('\u{066B}', ".")
    } else {
        ensure_latin_digits
    };
    rewrite_typed(field(form), change);
    form.status = None;
}

fn form_input(
    s: &State,
    p: Palette,
    key: &'static str,
    field: fn(&mut LocationForm) -> &mut TextEdit,
    edit: &TextEdit,
    placeholder: &str,
) -> El {
    // Work around Rune placing single-line Align::End placeholders past the right edge when empty
    // (runtime/paint/content.rs computes rest_origin from empty layout.full_width() == 0).
    let align = if s.dir().is_rtl() && !edit.text.is_empty() {
        Align::End
    } else {
        Align::Start
    };
    text_input(edit, TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(19.0))
        .key(key)
        .single_line()
        .w_full()
        .px(12.0)
        .py(7.0)
        .radius(9.0)
        .fill(p.bg_top.alpha(0.65))
        .border(1.0, p.hairline)
        .color(p.ivory)
        .align(align)
        .placeholder(placeholder, p.ivory_muted.alpha(0.6))
        .on_edit(edit_access(move |s: &mut State| field(&mut s.loc_form)))
        .on_input_change(move |s: &mut State, _tx| typed(&mut s.loc_form, key, field))
}

fn form_label(label: &str, p: Palette) -> El {
    text(ensure_latin_digits(label))
        .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(16.0))
        .color(p.ivory_muted)
}

fn labeled(label: &str, input: El, dir: Direction, p: Palette) -> El {
    align_start(col().w_full().gap(3.0), dir)
        .child(form_label(label, p))
        .child(input)
}

fn form_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let form = &s.loc_form;
    let title = if form.editing.is_some() {
        "locations.edit_title"
    } else {
        "locations.add_title"
    };
    let input = |key, field, edit: &TextEdit, placeholder: &str| {
        form_input(s, p, key, field, edit, placeholder)
    };

    let coordinates = logical_row(
        dir,
        [
            labeled(
                i18n::t(lang, "locations.latitude"),
                input("add/lat", |f| &mut f.lat, &form.lat, "31.5569"),
                dir,
                p,
            )
            .grow(1.0),
            labeled(
                i18n::t(lang, "locations.longitude"),
                input("add/lon", |f| &mut f.lon, &form.lon, "-2.4181"),
                dir,
                p,
            )
            .grow(1.0),
        ],
    )
    .w_full()
    .gap(8.0);

    let mode_pill = |key: &'static str, label: &str, mode: FridayTimeMode| {
        pill_button(
            key,
            i18n::t(lang, label),
            form.friday_mode == mode,
            p,
            move |s: &mut State| {
                s.loc_form.friday_mode = mode;
                s.loc_form.status = None;
            },
        )
    };

    let mut card = section_card(i18n::t(lang, title), dir, p)
        .child(labeled(
            i18n::t(lang, "locations.name"),
            input(
                "add/name",
                |f| &mut f.name,
                &form.name,
                i18n::t(lang, "locations.name_placeholder"),
            ),
            dir,
            p,
        ))
        .child(coordinates)
        .child(labeled(
            i18n::t(lang, "locations.timezone"),
            input("add/tz", |f| &mut f.tz, &form.tz, "Africa/Algiers"),
            dir,
            p,
        ))
        .child(labeled(
            i18n::t(lang, "locations.country"),
            input("add/country", |f| &mut f.country, &form.country, "DZ"),
            dir,
            p,
        ))
        .child(form_label(i18n::t(lang, "locations.friday"), p))
        .child(
            logical_row(
                dir,
                [
                    mode_pill(
                        "add/friday_follow",
                        "locations.friday_follow",
                        FridayTimeMode::FollowDhuhr,
                    ),
                    mode_pill(
                        "add/friday_fixed",
                        "locations.friday_fixed",
                        FridayTimeMode::FixedTime,
                    ),
                ],
            )
            .gap(6.0),
        );

    if form.friday_mode == FridayTimeMode::FixedTime {
        card = card.child(labeled(
            i18n::t(lang, "locations.fixed_friday_time"),
            input(
                "add/friday_time",
                |f| &mut f.friday_time,
                &form.friday_time,
                "13:00",
            ),
            dir,
            p,
        ));
    }

    card = card
        .child(
            logical_row(
                dir,
                [
                    align_start(col().grow(1.0).min_w(0.0), dir).child(
                        text(i18n::t(lang, "locations.suppress_dhuhr"))
                            .font(TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(18.0))
                            .color(p.ivory),
                    ),
                    pill_button(
                        "add/suppress",
                        i18n::t(
                            lang,
                            if form.suppress_dhuhr {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        form.suppress_dhuhr,
                        p,
                        |s: &mut State| {
                            s.loc_form.suppress_dhuhr = !s.loc_form.suppress_dhuhr;
                            s.loc_form.status = None;
                        },
                    ),
                ],
            )
            .w_full()
            .gap(10.0)
            .items_center(),
        )
        .child(
            text(i18n::t(lang, "locations.suppress_dhuhr_hint"))
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.5))
                .color(p.ivory_muted)
                .wrap()
                .w_full(),
        );

    if let Some(status) = form.status {
        let (key, color) = match status {
            Ok(()) => ("locations.status_saved", p.gold_soft),
            Err(error) => (error_key(error), p.danger),
        };
        card = card.child(
            text(i18n::t(lang, key))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(color),
        );
    }

    let submit = if form.editing.is_some() {
        "action.save"
    } else {
        "action.add_location"
    };
    card.child(
        logical_row(
            dir,
            [
                pill_button("add/submit", i18n::t(lang, submit), true, p, save_form),
                pill_button(
                    "add/new",
                    i18n::t(lang, "locations.new"),
                    false,
                    p,
                    |s: &mut State| s.loc_form.show(LocationForm::default()),
                ),
            ],
        )
        .gap(6.0),
    )
}

/// Runs on a button press only, never while typing: the service asks for that.
fn start_search(s: &mut State) {
    if s.loc_form.search.status == SearchStatus::Searching {
        return;
    }
    let query = s.loc_form.search.query.text.trim().to_string();
    let search = &mut s.loc_form.search;
    search.results.clear();
    search.status = SearchStatus::Idle;
    if query.is_empty() {
        return;
    }
    // A headless run has no app handle and never reaches the network.
    let Some(app) = s.app_handle.clone() else {
        search.finish(Err(SearchFailed));
        return;
    };
    search.status = SearchStatus::Searching;
    let spawned = thread::Builder::new()
        .name("samt-place-search".into())
        .spawn(move || {
            let outcome = search_online(&query);
            app.update(move |s, _tx| s.loc_form.search.finish(outcome));
        });
    if spawned.is_err() {
        search.finish(Err(SearchFailed));
    }
}

/// Adds a result as a new location, makes it active and opens it in the form.
fn pick_place(s: &mut State, index: usize) {
    let Some(place) = s.loc_form.search.results.get(index).cloned() else {
        return;
    };
    let saved_before = s.settings.locations.len();
    let mut added = None;
    s.mutate_settings(|cfg| added = Some(add_place(cfg, &place)));
    match added {
        Some(Ok(id)) => {
            // One press adds one location.
            s.loc_form.search.results.clear();
            if let Some(location) = s.settings.locations.iter().find(|l| l.id == id) {
                s.loc_form.show(LocationForm::edit(location));
                // "Saved" only when something was: an existing location is just selected.
                s.loc_form.status = (s.settings.locations.len() > saved_before).then_some(Ok(()));
            }
        }
        Some(Err(error)) => s.loc_form.status = Some(Err(error)),
        None => {}
    }
}

fn result_row(index: usize, place: &PlaceResult, dir: Direction, p: Palette) -> El {
    // Not full width, so a Latin name still sits at the start edge of an Arabic card.
    let line = |content: &str, size: f32, weight: f32| {
        text(ensure_latin_digits(content))
            .font(
                TextStyle::new(size, weight)
                    .family(UI_FAMILY)
                    .lh(size * 1.45),
            )
            .wrap_anywhere()
    };
    let mut row = align_start(col().w_full().gap(2.0), dir)
        .child(line(&place.short_name, 13.5, 600.0).color(p.ivory));
    if place.display_name != place.short_name {
        row = row.child(
            line(&place.display_name, 11.5, 400.0)
                .color(p.ivory_muted)
                .max_lines(2),
        );
    }
    let detail = format!(
        "{:.2}, {:.2} · {}",
        place.latitude, place.longitude, place.time_zone_id
    );
    row.child(
        text(ensure_latin_digits(&detail))
            .font(
                TextStyle::new(11.0, 400.0)
                    .family(NUMERIC_FAMILY)
                    .lh(15.0)
                    .features("'tnum' 1"),
            )
            .color(p.ivory_muted),
    )
    .key(format!("search/result/{index}"))
    .px(12.0)
    .py(8.0)
    .radius(10.0)
    .fill(p.bg_top.alpha(0.45))
    .border(1.0, p.hairline)
    .role("button")
    .label(place.short_name.as_str())
    .focusable(true)
    .on_press(move |s: &mut State| pick_place(s, index))
}

/// City search: a name, the results, and what is sent where.
pub(crate) fn search_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let search = &s.loc_form.search;
    let note = |key: &'static str, color| {
        text(i18n::t(lang, key))
            .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.5))
            .color(color)
            .wrap()
            .w_full()
    };

    let input = form_input(
        s,
        p,
        "search/query",
        |f| &mut f.search.query,
        &search.query,
        i18n::t(lang, "locations.search_placeholder"),
    );
    let button = pill_button(
        "search/submit",
        i18n::t(lang, "locations.search_button"),
        search.status != SearchStatus::Searching,
        p,
        start_search,
    );

    let mut card = section_card(i18n::t(lang, "locations.search_title"), dir, p)
        .child(note("locations.search_hint", p.ivory_muted))
        .child(
            logical_row(dir, [col().grow(1.0).min_w(0.0).child(input), button])
                .w_full()
                .items_center()
                .gap(8.0),
        )
        .child(note("locations.search_sent_note", p.ivory_muted));

    card = match search.status {
        SearchStatus::Idle => card,
        SearchStatus::Searching => card.child(note("locations.search_searching", p.gold_soft)),
        SearchStatus::NoResults => card.child(note("locations.search_no_results", p.ivory)),
        SearchStatus::Failed => card.child(note("locations.search_failed", p.danger)),
    };
    for (index, place) in search.results.iter().enumerate() {
        card = card.child(result_row(index, place, dir, p));
    }
    card.child(note("locations.search_attribution", p.ivory_muted))
        // The licence of the built-in boundaries asks for this.
        .child(note("locations.timezone_attribution", p.ivory_muted))
}

pub(crate) fn choose_method(s: &mut State, id: String) {
    s.loc_form.methods_open = false;
    s.mutate_settings(|cfg| cfg.active_calculation_profile_id = id);
}

/// The chosen calculation method, and the full list when it is open.
pub(crate) fn method_card(s: &State, p: Palette) -> El {
    method_list(
        section_card(i18n::t(s.lang(), "method.title"), s.dir(), p),
        s,
        p,
    )
}

/// Adds the method rows and the button that opens them to `card`.
pub(crate) fn method_list(mut card: El, s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let open = s.loc_form.methods_open;
    let presets = CalculationMethods::all_presets();
    let active = CalculationMethods::get_by_id(&s.settings.active_calculation_profile_id).id;

    let row_for = |preset: &CalculationProfile| {
        let pid = preset.id.clone();
        let isha = match preset.isha.kind {
            TwilightKind::MinutesAfter => i18n::t(lang, "method.after_maghrib")
                .replace("{n}", &preset.isha.minutes_after.to_string()),
            _ => format!("{}°", preset.isha.angle_degrees),
        };
        let angles = i18n::t(lang, "method.angles")
            .replace("{fajr}", &preset.fajr_angle_degrees.to_string())
            .replace("{isha}", &bidi_isolate_ltr(&isha));
        let selected = preset.id == active;
        let name = text(i18n::t(lang, &format!("method.name.{}", preset.id)))
            .font(TextStyle::new(12.5, 600.0).family(UI_FAMILY).lh(18.0))
            .color(p.ivory)
            .wrap()
            .w_full();
        let detail = text(angles)
            .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(15.0))
            .color(p.ivory_muted);
        align_start(col().w_full().gap(1.0).child(name).child(detail), dir)
            .key(format!("method/{pid}"))
            .px(10.0)
            .py(6.0)
            .radius(9.0)
            .border(1.0, if selected { p.gold } else { p.hairline })
            .role("button")
            .label(i18n::t(lang, &format!("method.name.{}", preset.id)))
            .focusable(true)
            .fill(if selected { p.badge_bg } else { p.surface })
            .on_press(move |s: &mut State| choose_method(s, pid.clone()))
    };

    for preset in presets.iter().filter(|x| open || x.id == active) {
        card = card.child(row_for(preset));
    }
    card.child(logical_row(
        dir,
        [pill_button(
            "method/toggle",
            i18n::t(
                lang,
                if open {
                    "method.close"
                } else {
                    "method.change"
                },
            ),
            open,
            p,
            |s: &mut State| s.loc_form.methods_open = !s.loc_form.methods_open,
        )],
    ))
}

/// Snapshot scene `place_search`: fixed results, one with a long name. No request is made.
pub(crate) fn scene_place_search(s: &mut State) {
    const ANSWER: &str = r#"[
        {"lat": "35.6976540", "lon": "-0.6337370",
         "display_name": "وهران, دائرة وهران, ولاية وهران, 31000, الجزائر",
         "address": {"country_code": "dz"}},
        {"lat": "34.0181246", "lon": "-5.0078451",
         "display_name": "Sidi Mohamed Ben Lahcen Al Oranais, Arrondissement Agdal, Préfecture de Fès, Fès-Meknès, Maroc",
         "address": {"country_code": "ma"}},
        {"lat": "37.0856083", "lon": "-89.6561600",
         "display_name": "Oran, Scott County, Missouri, 63771, United States",
         "address": {"country_code": "us"}}
    ]"#;
    s.tab = Tab::Locations;
    s.loc_form.search.query = TextEdit::new("وهران".to_string());
    s.loc_form
        .search
        .finish(parse_search_response(ANSWER, "Africa/Algiers").map_err(|_| SearchFailed));
}

/// Snapshot scene `methods`: the open method list.
pub(crate) fn scene_methods(s: &mut State) {
    s.tab = Tab::Locations;
    s.loc_form.methods_open = true;
}

pub(crate) fn locations_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let active_id = s.settings.get_active_location().map(|l| l.id);

    let mut saved_card = section_card(i18n::t(lang, "locations.saved"), dir, p);
    let can_delete = s.settings.locations.len() > 1;
    for loc in &s.settings.locations {
        let loc_id = loc.id;
        let is_active = Some(loc_id) == active_id;
        let is_edited = Some(loc_id) == s.loc_form.editing;
        let coords = format!(
            "{:.2}, {:.2} · {}",
            loc.latitude, loc.longitude, loc.time_zone_id
        );

        // The name shares its line with the buttons; the long detail line gets the full width.
        let name = align_start(col().grow(1.0).min_w(0.0), dir).child(
            text(ensure_latin_digits(&loc.display_name))
                .font(TextStyle::new(13.5, 600.0).family(UI_FAMILY).lh(19.0))
                .color(if is_active { p.gold_soft } else { p.ivory })
                .wrap_anywhere(),
        );
        let detail = text(ensure_latin_digits(&coords))
            .font(
                TextStyle::new(11.0, 400.0)
                    .family(NUMERIC_FAMILY)
                    .lh(15.0)
                    .features("'tnum' 1"),
            )
            .color(p.ivory_muted);

        let mut row_btns = vec![
            pill_button(
                format!("loc/sel/{loc_id}"),
                if is_active {
                    i18n::t(lang, "locations.active")
                } else {
                    i18n::t(lang, "action.select")
                },
                is_active,
                p,
                move |s: &mut State| {
                    s.mutate_settings(|cfg| cfg.active_location_id = Some(loc_id));
                },
            ),
            pill_button(
                format!("loc/edit/{loc_id}"),
                i18n::t(lang, "locations.edit"),
                false,
                p,
                move |s: &mut State| {
                    if let Some(loc) = s.settings.locations.iter().find(|l| l.id == loc_id) {
                        s.loc_form.show(LocationForm::edit(loc));
                    }
                },
            ),
        ];
        if can_delete {
            row_btns.push(danger_button(
                format!("loc/del/{loc_id}"),
                i18n::t(lang, "action.delete"),
                p,
                move |s: &mut State| {
                    s.mutate_settings(|cfg| {
                        delete_location(cfg, loc_id);
                    });
                    if s.loc_form.editing == Some(loc_id) {
                        s.loc_form.show(LocationForm::default());
                    }
                },
            ));
        }

        let top = logical_row(dir, [name, logical_row(dir, row_btns).gap(6.0)])
            .w_full()
            .items_center()
            .gap(8.0);
        let item_row = align_start(col().w_full().gap(4.0), dir)
            .child(top)
            .child(detail)
            .px(12.0)
            .py(8.0)
            .radius(10.0)
            .fill(if is_active {
                p.surface_active
            } else {
                p.bg_top.alpha(0.45)
            })
            .border(
                1.0,
                if is_edited {
                    p.gold.alpha(0.75)
                } else if is_active {
                    p.active_border
                } else {
                    p.hairline
                },
            );
        saved_card = saved_card.child(item_row);
    }

    let method_card = method_card(s, p);
    let method_card = method_card
        .child(
            text(i18n::t(lang, "method.asr"))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        )
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "asr/standard",
                        i18n::t(lang, "method.asr_standard"),
                        s.settings.asr_madhab == AsrMadhab::Standard,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| cfg.asr_madhab = AsrMadhab::Standard)
                        },
                    ),
                    pill_button(
                        "asr/hanafi",
                        i18n::t(lang, "method.asr_hanafi"),
                        s.settings.asr_madhab == AsrMadhab::Hanafi,
                        p,
                        |s: &mut State| s.mutate_settings(|cfg| cfg.asr_madhab = AsrMadhab::Hanafi),
                    ),
                ],
            )
            .gap(6.0),
        );

    let mut adj_card = section_card(i18n::t(lang, "method.adjustments"), dir, p);
    for prayer in PrayerEvent::FIVE_DAILY {
        let cur = s.settings.get_minute_adjustment(prayer);
        let sign = if cur > 0 { "+" } else { "" };
        adj_card = adj_card.child(small_stepper(
            &format!("adj/{}", prayer.as_str()),
            i18n::prayer_name(lang, prayer),
            &format!("{sign}{cur}m"),
            dir,
            p,
            move |s: &mut State| {
                s.mutate_settings(|cfg| {
                    let v = (cfg.get_minute_adjustment(prayer) - 1).clamp(-180, 180);
                    let key = prayer.as_str().to_string();
                    cfg.minute_adjustments
                        .retain(|k, _| !k.eq_ignore_ascii_case(&key));
                    if v != 0 {
                        cfg.minute_adjustments.insert(key, v);
                    }
                });
            },
            move |s: &mut State| {
                s.mutate_settings(|cfg| {
                    let v = (cfg.get_minute_adjustment(prayer) + 1).clamp(-180, 180);
                    let key = prayer.as_str().to_string();
                    cfg.minute_adjustments
                        .retain(|k, _| !k.eq_ignore_ascii_case(&key));
                    if v != 0 {
                        cfg.minute_adjustments.insert(key, v);
                    }
                });
            },
        ));
    }

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(saved_card)
        .child(search_card(s, p))
        .child(form_card(s, p))
        .child(method_card)
        .child(adj_card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_ends_in_results_nothing_or_a_failure() {
        let found = parse_search_response(r#"[{"lat":"1","lon":"2"}]"#, "Etc/UTC").unwrap();
        let mut search = PlaceSearch::default();

        search.finish(Ok(found));
        assert_eq!(
            (search.status, search.results.len()),
            (SearchStatus::Idle, 1)
        );
        search.finish(Ok(Vec::new()));
        assert_eq!(
            (search.status, search.results.len()),
            (SearchStatus::NoResults, 0)
        );
        search.finish(Err(SearchFailed));
        assert_eq!(search.status, SearchStatus::Failed);
    }

    #[test]
    fn coordinates_typed_on_an_arabic_keyboard_are_shown_in_latin() {
        let mut form = LocationForm {
            lat: TextEdit::new("٣١٫٥"),
            ..Default::default()
        };
        form.lat.set_caret(form.lat.text.len());
        typed(&mut form, "add/lat", |f| &mut f.lat);
        assert_eq!((form.lat.text.as_str(), form.lat.focus), ("31.5", 4));

        form.lon = TextEdit::new("-٢٫٤");
        typed(&mut form, "add/lon", |f| &mut f.lon);
        assert_eq!(form.lon.text, "-2.4");

        // Only coordinates read it as a decimal point.
        form.name = TextEdit::new("أ٫ب ٥");
        typed(&mut form, "add/name", |f| &mut f.name);
        assert_eq!(form.name.text, "أ٫ب 5");
    }

    #[test]
    fn loading_a_location_into_the_form_keeps_the_search() {
        let mut form = LocationForm::default();
        form.search.query = TextEdit::new("Oran".to_string());
        form.search.status = SearchStatus::Searching;

        form.show(LocationForm::default());

        assert_eq!(form.search.query.text, "Oran");
        assert_eq!(form.search.status, SearchStatus::Searching);
    }
}
