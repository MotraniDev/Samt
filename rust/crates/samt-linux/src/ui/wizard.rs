//! First-run setup wizard (Phase 3, task D). Drawn instead of the tabs while
//! `State::wizard_step` is set. Every choice is saved as it is made.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use chrono::{DateTime, Utc};
use rune::{El, ScrollSpec, TextStyle, col, row, text};
use samt_core::{AppSettings, AsrMadhab, KnownLocations, LatinDigits, PrayerEngine, PrayerEvent};
use uuid::Uuid;

use crate::i18n;
use crate::rtl::{align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::locations::{method_card, search_card};
use crate::ui::settings::adhkar::adhkar_card;
use crate::ui::widgets::{pill_button, section_card};

const STEPS: u8 = 4;

/// Whether this start opens the wizard by itself: a new install, which has no
/// settings file at all, started by hand. A file that is broken or cannot be
/// looked at belongs to an existing user.
pub(crate) fn shows_by_itself(settings_path: &Path, background: bool) -> bool {
    // `symlink_metadata`: a link whose target is missing is not a new install.
    !background
        && matches!(
            fs::symlink_metadata(settings_path),
            Err(err) if err.kind() == ErrorKind::NotFound
        )
}

/// Opens the wizard at its first step.
pub(crate) fn start(s: &mut State) {
    go(s, 1);
}

/// Skip, Finish and closing the window: the setup counts as done and the
/// choices stay. Does nothing while the wizard is not open.
pub(crate) fn finish(s: &mut State) {
    if s.wizard_step.take().is_some() {
        s.loc_form.methods_open = false;
        s.mutate_settings(|cfg| cfg.setup_wizard_completed = true);
    }
}

fn go(s: &mut State, step: u8) {
    s.wizard_step = Some(step.clamp(1, STEPS));
    // The method list is shared with the Locations page and starts closed.
    s.loc_form.methods_open = false;
}

/// Manual entry lives on the Locations page, so the wizard ends there.
fn enter_manually(s: &mut State) {
    s.go_to(Tab::Locations);
}

/// Makes a default city active, adding it back if it was deleted.
fn pick_seed(s: &mut State, id: Uuid) {
    let Some(city) = KnownLocations::algeria_seeds()
        .into_iter()
        .find(|c| c.id == id)
    else {
        return;
    };
    s.mutate_settings(|cfg| {
        if !cfg.locations.iter().any(|l| l.id == id) {
            cfg.locations.insert(0, city);
        }
        cfg.active_location_id = Some(id);
    });
}

/// Today's five times at the active location, as the settings calculate them.
fn todays_times(settings: &AppSettings, now: DateTime<Utc>) -> Vec<(PrayerEvent, String)> {
    let location = settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let tz =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    let schedule = PrayerEngine::calculate(
        now.with_timezone(&tz).date_naive(),
        &location,
        &settings.get_active_calculation_profile(),
        Some(tz),
    );
    PrayerEvent::FIVE_DAILY
        .into_iter()
        .filter_map(|e| Some((e, LatinDigits::time_hm(schedule.get(e)?))))
        .collect()
}

fn body_text(content: &str, size: f32, weight: f32) -> El {
    text(ensure_latin_digits(content))
        .font(
            TextStyle::new(size, weight)
                .family(UI_FAMILY)
                .lh(size * 1.5),
        )
        .wrap()
        .w_full()
}

fn step_dots(step: u8, s: &State, p: Palette) -> El {
    let dots = (1..=STEPS).map(|n| {
        let active = n == step;
        col()
            .w(if active { 22.0 } else { 10.0 })
            .h(10.0)
            .radius(5.0)
            .fill(if active { p.gold } else { p.gold.alpha(0.33) })
    });
    row().w_full().justify_center().child(
        logical_row(s.dir(), dots)
            .key("wizard/dots")
            .label(format!("{step}/{STEPS}"))
            .gap(8.0),
    )
}

fn heading(step: u8, s: &State, p: Palette) -> El {
    let lang = s.lang();
    let key = |part: &str| format!("wizard.step{step}_{part}");
    align_start(col().w_full().gap(6.0), s.dir())
        .child(body_text(i18n::t(lang, "wizard.title"), 11.5, 600.0).color(p.ivory_muted))
        .child(
            text(i18n::t(lang, "wizard.welcome"))
                .font(TextStyle::new(26.0, 700.0).family(DISPLAY_FAMILY).lh(40.0))
                .color(p.gold)
                .wrap()
                .w_full(),
        )
        .child(step_dots(step, s, p))
        .child(body_text(i18n::t(lang, &key("title")), 18.0, 600.0).color(p.ivory))
        .child(body_text(i18n::t(lang, &key("hint")), 13.0, 400.0).color(p.ivory_muted))
}

/// The active location, the default cities, manual entry and the city search.
fn location_step(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let active = s.settings.get_active_location();

    let mut status = section_card(i18n::t(lang, "wizard.location_status"), dir, p);
    if let Some(location) = active {
        // Up to 4 decimals, as on Windows.
        let degrees = |v: f64| {
            let fixed = format!("{v:.4}");
            fixed
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        };
        let coords = format!(
            "{}, {}",
            degrees(location.latitude),
            degrees(location.longitude)
        );
        status = status
            // Not full width: an Arabic name still sits at the start edge of a
            // left-to-right card, and the other way round.
            .child(
                text(ensure_latin_digits(&location.display_name))
                    .font(TextStyle::new(14.0, 600.0).family(UI_FAMILY).lh(21.0))
                    .color(p.ivory)
                    .wrap_anywhere(),
            )
            .child(
                text(bidi_isolate_ltr(&coords))
                    .font(
                        TextStyle::new(11.5, 400.0)
                            .family(NUMERIC_FAMILY)
                            .lh(16.0)
                            .features("'tnum' 1"),
                    )
                    .color(p.ivory_muted),
            );
    }

    let active_id = active.map(|l| l.id);
    let mut seeds = section_card(i18n::t(lang, "wizard.use_seed"), dir, p);
    // Two to a row: a wrapping row would mix up the right-to-left order.
    for pair in KnownLocations::algeria_seeds().chunks(2) {
        let pills = pair.iter().map(|city| {
            let id = city.id;
            pill_button(
                format!("wizard/seed/{id}"),
                &city.display_name,
                active_id == Some(id),
                p,
                move |s: &mut State| pick_seed(s, id),
            )
        });
        seeds = seeds.child(logical_row(dir, pills).gap(6.0));
    }
    seeds = seeds
        .child(logical_row(
            dir,
            [pill_button(
                "wizard/manual",
                i18n::t(lang, "wizard.manual"),
                false,
                p,
                enter_manually,
            )],
        ))
        .child(body_text(i18n::t(lang, "wizard.manual_hint"), 11.5, 400.0).color(p.ivory_muted));

    col()
        .w_full()
        .gap(10.0)
        .child(status)
        .child(seeds)
        .child(search_card(s, p))
}

/// Method, Asr and what they give today.
fn method_step(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    let madhab = |key: &'static str, label: &str, value: AsrMadhab| {
        pill_button(
            key,
            i18n::t(lang, label),
            s.settings.asr_madhab == value,
            p,
            move |s: &mut State| s.mutate_settings(|cfg| cfg.asr_madhab = value),
        )
    };
    let asr = section_card(i18n::t(lang, "method.asr"), dir, p).child(
        logical_row(
            dir,
            [
                madhab(
                    "wizard/asr_standard",
                    "method.asr_standard",
                    AsrMadhab::Standard,
                ),
                madhab("wizard/asr_hanafi", "method.asr_hanafi", AsrMadhab::Hanafi),
            ],
        )
        .gap(6.0),
    );

    let mut preview = section_card(i18n::t(lang, "wizard.preview_title"), dir, p);
    for (event, time) in todays_times(&s.settings, s.now_utc) {
        preview = preview.child(
            logical_row(
                dir,
                [
                    text(i18n::prayer_name(lang, event))
                        .font(TextStyle::new(13.5, 400.0).family(UI_FAMILY).lh(20.0))
                        .color(p.ivory),
                    text(time)
                        .font(
                            TextStyle::new(14.0, 600.0)
                                .family(NUMERIC_FAMILY)
                                .lh(20.0)
                                .features("'tnum' 1"),
                        )
                        .color(p.gold_soft),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        );
    }

    col()
        .w_full()
        .gap(10.0)
        .child(method_card(s, p))
        .child(asr)
        .child(preview)
}

fn tour_step(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let mut tour = col().w_full().gap(10.0);
    for key in [
        "wizard.tour_tray",
        "wizard.tour_today",
        "wizard.tour_alerts",
        "wizard.tour_adhkar",
    ] {
        tour = tour.child(
            logical_row(
                dir,
                [
                    col().w(8.0).h(8.0).radius(4.0).fill(p.gold),
                    align_start(col().grow(1.0).min_w(0.0), dir)
                        .child(body_text(i18n::t(lang, key), 13.0, 400.0).color(p.ivory)),
                ],
            )
            .w_full()
            .items_center()
            .gap(12.0)
            .px(14.0)
            .py(12.0)
            .radius(12.0)
            .fill(p.surface)
            .border(1.0, p.hairline),
        );
    }
    tour
}

/// Skip at the start edge, Back and Next (or Finish) at the end.
fn footer(step: u8, s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let skip = pill_button(
        "wizard/skip",
        i18n::t(lang, "wizard.skip"),
        false,
        p,
        finish,
    );
    let mut back = pill_button(
        "wizard/back",
        i18n::t(lang, "wizard.back"),
        false,
        p,
        move |s: &mut State| go(s, step.saturating_sub(1)),
    );
    if step == 1 {
        back = back.disabled(true).opacity(0.45);
    }
    let next = if step < STEPS {
        pill_button(
            "wizard/next",
            i18n::t(lang, "wizard.next"),
            true,
            p,
            move |s: &mut State| go(s, step + 1),
        )
    } else {
        pill_button(
            "wizard/finish",
            i18n::t(lang, "wizard.finish"),
            true,
            p,
            finish,
        )
    };
    logical_row(dir, [skip, logical_row(dir, [back, next]).gap(8.0)])
        .w_full()
        .items_center()
        .justify_between()
}

pub(crate) fn view(s: &State, p: Palette) -> El {
    let step = s.wizard_step.unwrap_or(1).clamp(1, STEPS);
    let content = match step {
        1 => location_step(s, p),
        2 => method_step(s, p),
        3 => col().w_full().child(adhkar_card(s, p)),
        _ => tour_step(s, p),
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .child(
            col()
                // A key per step, so each one opens at its top.
                .key(format!("wizard/body/{step}"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .gap(12.0)
                        .padding(2.0)
                        .child(heading(step, s, p))
                        .child(content),
                ),
        )
        .child(footer(step, s, p))
}

/// Snapshot scene `wizard_1`.
pub(crate) fn scene_1(s: &mut State) {
    s.wizard_step = Some(1);
}

/// Snapshot scene `wizard_2`.
pub(crate) fn scene_2(s: &mut State) {
    s.wizard_step = Some(2);
}

/// Snapshot scene `wizard_3`.
pub(crate) fn scene_3(s: &mut State) {
    s.wizard_step = Some(3);
}

/// Snapshot scene `wizard_4`.
pub(crate) fn scene_4(s: &mut State) {
    s.wizard_step = Some(4);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use chrono::TimeZone;
    use samt_core::{KnownLocations, PrayerEngine, SettingsJson};

    use super::*;
    use crate::state::Tab;

    fn headless() -> State {
        State::new(SettingsJson::create_default(), true, None, None, None)
    }

    /// An empty folder of this test's own, removed when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("samt-wizard-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_a_new_install_started_by_hand_opens_the_wizard() {
        let folder = Folder::new("first-run");
        let file = folder.0.join("samt").join("settings.json");

        // New install, also before the settings folder exists.
        assert!(shows_by_itself(&file, false));
        // The service starts it in the background: nothing opens.
        assert!(!shows_by_itself(&file, true));

        // An existing user, although Windows-shaped defaults say "not completed".
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let existing = SettingsJson::serialize(&SettingsJson::create_default()).unwrap();
        assert!(existing.contains("\"setupWizardCompleted\": false"));
        fs::write(&file, existing).unwrap();
        assert!(!shows_by_itself(&file, false));
        assert!(!shows_by_itself(&file, true));
    }

    #[test]
    fn a_settings_file_that_cannot_be_read_is_not_a_new_install() {
        let folder = Folder::new("broken");
        let file = folder.0.join("settings.json");

        fs::write(&file, "{ broken").unwrap();
        assert!(!shows_by_itself(&file, false));

        fs::write(&file, "").unwrap();
        assert!(!shows_by_itself(&file, false));

        // A folder in its place.
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert!(!shows_by_itself(&file, false));

        // A link to a file that is not there, as dotfile managers can leave.
        fs::remove_dir(&file).unwrap();
        std::os::unix::fs::symlink(folder.0.join("gone.json"), &file).unwrap();
        assert!(!shows_by_itself(&file, false));

        // The path cannot be looked at: its folder is a file.
        fs::write(folder.0.join("plain"), "x").unwrap();
        assert!(!shows_by_itself(
            &folder.0.join("plain/settings.json"),
            false
        ));
    }

    #[test]
    fn skip_and_finish_complete_the_setup_and_keep_the_choices() {
        let mut s = headless();
        assert!(!s.settings.setup_wizard_completed);
        start(&mut s);
        assert_eq!(s.wizard_step, Some(1));
        s.settings.adhkar_reminders_enabled = true;

        finish(&mut s);

        assert_eq!(s.wizard_step, None);
        assert!(s.settings.setup_wizard_completed);
        assert!(s.settings.adhkar_reminders_enabled);
        assert_eq!(s.tab, Tab::Today);
    }

    #[test]
    fn closing_without_the_wizard_changes_nothing() {
        // `on_close` calls `finish` on every close; a broken settings file must
        // not be overwritten with defaults just because the window was closed.
        let mut s = headless();
        finish(&mut s);
        assert!(!s.settings.setup_wizard_completed);
    }

    #[test]
    fn steps_stay_between_one_and_four_and_close_the_method_list() {
        let mut s = headless();
        start(&mut s);
        go(&mut s, 0);
        assert_eq!(s.wizard_step, Some(1));
        s.loc_form.methods_open = true;
        go(&mut s, 3);
        assert_eq!(s.wizard_step, Some(3));
        assert!(!s.loc_form.methods_open);
        go(&mut s, 9);
        assert_eq!(s.wizard_step, Some(4));
    }

    #[test]
    fn running_it_again_starts_at_the_first_step_and_returns_to_the_same_tab() {
        let mut s = headless();
        s.tab = Tab::Settings;
        s.settings.setup_wizard_completed = true;
        s.loc_form.methods_open = true;
        start(&mut s);
        assert_eq!(s.wizard_step, Some(1));
        assert!(!s.loc_form.methods_open);
        finish(&mut s);
        assert_eq!(s.tab, Tab::Settings);
    }

    #[test]
    fn going_to_a_page_ends_the_wizard_and_keeps_the_choices() {
        // The tray, the Adhkar reminder and the bar widget ask for a page.
        for tab in [Tab::Adhkar, Tab::Calendar] {
            let mut s = headless();
            start(&mut s);
            s.settings.adhkar_reminders_enabled = true;

            s.go_to(tab);

            assert_eq!((s.wizard_step, s.tab), (None, tab));
            assert!(s.settings.setup_wizard_completed);
            assert!(s.settings.adhkar_reminders_enabled);
        }
    }

    #[test]
    fn going_to_a_page_without_the_wizard_completes_nothing() {
        let mut s = headless();
        s.go_to(Tab::Calendar);
        assert_eq!(s.tab, Tab::Calendar);
        assert!(!s.settings.setup_wizard_completed);
    }

    #[test]
    fn the_method_list_closes_on_a_page_change_and_when_the_wizard_ends() {
        let mut s = headless();
        s.loc_form.methods_open = true;
        s.go_to(Tab::Diagnostics);
        assert!(!s.loc_form.methods_open);

        start(&mut s);
        s.loc_form.methods_open = true;
        finish(&mut s);
        assert!(!s.loc_form.methods_open);
    }

    #[test]
    fn manual_entry_ends_the_wizard_on_the_locations_page() {
        let mut s = headless();
        start(&mut s);
        enter_manually(&mut s);
        assert_eq!((s.wizard_step, s.tab), (None, Tab::Locations));
        assert!(s.settings.setup_wizard_completed);
    }

    #[test]
    fn a_default_city_becomes_active_and_is_added_once() {
        let mut s = headless();
        let oran = KnownLocations::oran();
        s.settings.locations.retain(|l| l.id != oran.id);
        let before = s.settings.locations.len();

        pick_seed(&mut s, oran.id);
        pick_seed(&mut s, oran.id);

        assert_eq!(s.settings.active_location_id, Some(oran.id));
        assert_eq!(s.settings.locations.len(), before + 1);
        assert_eq!(s.settings.locations[0].id, oran.id);
    }

    #[test]
    fn the_preview_shows_the_five_times_the_engine_gives_today() {
        let mut settings = SettingsJson::create_default();
        settings.asr_madhab = samt_core::AsrMadhab::Hanafi;
        settings.minute_adjustments.insert("Fajr".into(), 3);
        // Late in the evening UTC is already the next day in Algeria.
        let now = Utc.with_ymd_and_hms(2026, 12, 19, 23, 30, 0).unwrap();
        let location = settings.get_active_location().unwrap().clone();
        let tz = KnownLocations::resolve_timezone(
            &location.time_zone_id,
            location.country_code.as_deref(),
        );
        let schedule = PrayerEngine::calculate(
            chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            &location,
            &settings.get_active_calculation_profile(),
            Some(tz),
        );

        let expected: Vec<(PrayerEvent, String)> = PrayerEvent::FIVE_DAILY
            .into_iter()
            .map(|e| (e, schedule.get(e).unwrap().format("%H:%M").to_string()))
            .collect();
        assert_eq!(todays_times(&settings, now), expected);
    }
}
