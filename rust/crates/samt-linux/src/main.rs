mod adhkar_view;
mod audio;
mod calendar_view;
mod i18n;
mod notify;
mod overlay;
mod rtl;
mod scheduler;
mod sounds;
mod theme;
mod tray;
mod updates;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use chrono::{DateTime, Datelike, FixedOffset, TimeZone, Utc};
use rune::{
    Align, App as RuneApp, AppHandle, AppSpec, Curve, Cx, El, FileDialogOptions, OverlayHandle,
    ScrollSpec, TextEdit, TextStyle, col, row, text, text_input,
};
use samt_core::{
    AdhkarCollectionKind, AppSettings, AsrMadhab, CalculationMethods, FridayTimeMode,
    HijriConverter, KnownLocations, LatinDigits, LocationProfile, LocationSource,
    NotificationChannel, NotificationRulesComposer, PrayerEngine, PrayerEvent, PrayerTimeline,
    QiblaCalculator, SettingsJson, SettingsStore, SoundCatalogItem, SoundCatalogRole,
};
use samt_ipc::{
    ActiveAlertSnapshot, IpcRequest, IpcResponse, IpcServer, StatusSnapshot, build_status_snapshot,
    send_request, socket_path,
};
use uuid::Uuid;

use crate::adhkar_view::AdhkarUiState;
use crate::audio::AudioController;
use crate::calendar_view::CalendarUiState;
use crate::overlay::OverlayState;
use crate::rtl::{
    Direction, align_end, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row,
};
use crate::scheduler::RuntimeController;
use crate::theme::{
    DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, SAMT_FONTS, ThemePackage, UI_FAMILY, env_reduce_motion,
};
use crate::updates::UpdateCheckState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Today,
    Adhkar,
    Calendar,
    Locations,
    Settings,
}

struct State {
    #[cfg(feature = "omarchy")]
    theme: omarchy_rune::Theme,
    package: ThemePackage,
    settings: AppSettings,
    tab: Tab,
    now_utc: DateTime<Utc>,
    fixed_clock: bool,
    muted: bool,
    active_alert: Option<ActiveAlertSnapshot>,
    preview_overlay_scene: bool,
    adhkar: AdhkarUiState,
    cal: CalendarUiState,
    update_state: UpdateCheckState,
    update_banner_dismissed: bool,
    // Add-location form inputs
    loc_name: TextEdit,
    loc_lat: TextEdit,
    loc_lon: TextEdit,
    loc_tz: TextEdit,
    loc_error: Option<String>,
    sound_error: Option<&'static str>,
    // Handles
    controller: Option<RuntimeController>,
    overlay_handle: Option<OverlayHandle<OverlayState>>,
    app_handle: Option<AppHandle<State>>,
}

#[cfg(feature = "omarchy")]
impl omarchy_rune::Themed for State {
    fn theme(&self) -> &omarchy_rune::Theme {
        &self.theme
    }
    fn theme_mut(&mut self) -> &mut omarchy_rune::Theme {
        &mut self.theme
    }
}

impl State {
    fn new(
        settings: AppSettings,
        fixed_clock: bool,
        controller: Option<RuntimeController>,
        overlay_handle: Option<OverlayHandle<OverlayState>>,
        app_handle: Option<AppHandle<State>>,
    ) -> Self {
        let package = ThemePackage::from_setting(&settings.theme);
        let now_utc = if fixed_clock {
            Utc.with_ymd_and_hms(2026, 12, 19, 13, 18, 15).unwrap()
        } else {
            Utc::now()
        };
        let tz = settings
            .get_active_location()
            .map(|l| KnownLocations::resolve_timezone(&l.time_zone_id, l.country_code.as_deref()))
            .unwrap_or(chrono_tz::UTC);
        let today = now_utc.with_timezone(&tz).date_naive();
        let cal = CalendarUiState::new(today, settings.hijri_day_offset);
        Self {
            #[cfg(feature = "omarchy")]
            theme: omarchy_rune::Theme::load(),
            package,
            settings,
            tab: Tab::Today,
            now_utc,
            fixed_clock,
            muted: false,
            active_alert: None,
            preview_overlay_scene: false,
            adhkar: AdhkarUiState::default(),
            cal,
            update_state: UpdateCheckState::Idle,
            update_banner_dismissed: false,
            loc_name: TextEdit::new(""),
            loc_lat: TextEdit::new(""),
            loc_lon: TextEdit::new(""),
            loc_tz: TextEdit::new("Africa/Algiers"),
            loc_error: None,
            sound_error: None,
            controller,
            overlay_handle,
            app_handle,
        }
    }

    fn lang(&self) -> &str {
        i18n::normalize_lang(&self.settings.language)
    }

    fn dir(&self) -> Direction {
        i18n::direction_for(self.lang())
    }

    fn palette(&self) -> Palette {
        #[cfg(feature = "omarchy")]
        {
            theme::resolve_palette(self.package, &self.theme)
        }
        #[cfg(not(feature = "omarchy"))]
        {
            theme::resolve_palette(self.package)
        }
    }

    fn sync_palette(&self) {
        let p = self.palette();
        if let Some(ctrl) = &self.controller {
            ctrl.set_palette(p);
        }
        if let Some(handle) = &self.overlay_handle {
            let dir = self.dir();
            let lang = self.lang().to_string();
            handle.update(move |ov, _tx| {
                ov.dir = dir;
                ov.lang = lang;
                ov.palette = p;
            });
        }
    }

    fn mutate_settings<F>(&mut self, f: F)
    where
        F: FnOnce(&mut AppSettings),
    {
        if let Some(ctrl) = &self.controller {
            self.settings = ctrl.update_settings(f);
        } else {
            f(&mut self.settings);
        }
        self.package = ThemePackage::from_setting(&self.settings.theme);
        self.sync_palette();
    }

    fn snapshot(&self) -> StatusSnapshot {
        build_status_snapshot(
            &self.settings,
            self.now_utc,
            self.muted,
            self.active_alert.clone(),
            self.controller.is_some(),
        )
    }
}

// --- Small reusable UI builders ---

fn pill_button(
    key: impl Into<String>,
    label: &str,
    active: bool,
    p: Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .px(11.0)
        .py(5.0)
        .radius(999.0)
        .fill(if active { p.badge_bg } else { p.surface })
        .border(
            1.0,
            if active {
                p.gold.alpha(0.75)
            } else {
                p.hairline
            },
        )
        .on_press(on_press)
        .child(
            text(ensure_latin_digits(label))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(if active { p.badge_fg } else { p.ivory_muted }),
        )
}

fn danger_button(
    key: impl Into<String>,
    label: &str,
    p: Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .px(12.0)
        .py(5.0)
        .radius(10.0)
        .fill(p.danger.alpha(0.18))
        .border(1.0, p.danger.alpha(0.65))
        .on_press(on_press)
        .child(
            text(ensure_latin_digits(label))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory),
        )
}

fn section_card(title: &str, dir: Direction, p: Palette) -> El {
    align_start(
        col()
            .w_full()
            .px(16.0)
            .py(12.0)
            .radius(14.0)
            .gap(8.0)
            .fill(p.surface)
            .border(1.0, p.hairline),
        dir,
    )
    .child(
        text(ensure_latin_digits(title))
            .font(TextStyle::new(12.5, 600.0).family(UI_FAMILY).lh(18.0))
            .color(p.gold_soft),
    )
}

fn small_stepper(
    key_prefix: &str,
    label: &str,
    value_text: &str,
    dir: Direction,
    p: Palette,
    on_dec: impl Fn(&mut State) + 'static,
    on_inc: impl Fn(&mut State) + 'static,
) -> El {
    let controls = logical_row(
        Direction::Ltr,
        [
            pill_button(format!("{key_prefix}/dec"), "−", false, p, on_dec),
            row().px(8.0).py(4.0).child(
                text(ensure_latin_digits(value_text))
                    .font(
                        TextStyle::new(13.0, 600.0)
                            .family(NUMERIC_FAMILY)
                            .lh(18.0)
                            .features("'tnum' 1"),
                    )
                    .color(p.gold_soft),
            ),
            pill_button(format!("{key_prefix}/inc"), "+", false, p, on_inc),
        ],
    )
    .items_center()
    .gap(4.0);

    logical_row(
        dir,
        [
            text(ensure_latin_digits(label))
                .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                .color(p.ivory),
            controls,
        ],
    )
    .w_full()
    .gap(10.0)
    .items_center()
    .justify_between()
}

// --- Views ---

fn header_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let is_rtl = dir.is_rtl();
    let snap = s.snapshot();

    let hijri_str = LatinDigits::hijri(
        snap.hijri_date.day,
        i18n::hijri_month_name(lang, snap.hijri_date.month),
        snap.hijri_date.year,
    );
    let loc = s
        .settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let tz = KnownLocations::resolve_timezone(&loc.time_zone_id, loc.country_code.as_deref());
    let local_date = s.now_utc.with_timezone(&tz).date_naive();
    let greg_str = ensure_latin_digits(&format!(
        "{} {} {}",
        local_date.day(),
        i18n::gregorian_month_short(lang, local_date.month()),
        local_date.year()
    ));

    let brand = align_start(col().gap(0.0), dir)
        .child(
            text(i18n::t(lang, "app.name"))
                .font(
                    TextStyle::new(if is_rtl { 30.0 } else { 24.0 }, 700.0)
                        .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
                        .lh(38.0),
                )
                .color(p.gold),
        )
        .child(
            text(format!("{hijri_str} · {greg_str}"))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        );

    let coords = format!("{:.2}°N, {:.2}°E", loc.latitude, loc.longitude);
    let meta = align_end(col().gap(2.0), dir)
        .child(
            text(p.label)
                .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        )
        .child(
            text(if is_rtl {
                bidi_isolate_ltr(&coords)
            } else {
                coords
            })
            .font(
                TextStyle::new(11.5, 400.0)
                    .family(NUMERIC_FAMILY)
                    .lh(16.0)
                    .features("'tnum' 1"),
            )
            .color(p.ivory_muted),
        );

    let top = logical_row(dir, [brand, meta])
        .w_full()
        .items_center()
        .justify_between();

    let nav_tabs = logical_row(
        dir,
        [
            pill_button(
                "nav/today",
                i18n::t(lang, "nav.today"),
                s.tab == Tab::Today,
                p,
                |s: &mut State| s.tab = Tab::Today,
            ),
            pill_button(
                "nav/adhkar",
                i18n::t(lang, "nav.adhkar"),
                s.tab == Tab::Adhkar,
                p,
                |s: &mut State| s.tab = Tab::Adhkar,
            ),
            pill_button(
                "nav/calendar",
                i18n::t(lang, "nav.calendar"),
                s.tab == Tab::Calendar,
                p,
                |s: &mut State| s.tab = Tab::Calendar,
            ),
            pill_button(
                "nav/locations",
                i18n::t(lang, "nav.locations"),
                s.tab == Tab::Locations,
                p,
                |s: &mut State| s.tab = Tab::Locations,
            ),
            pill_button(
                "nav/settings",
                i18n::t(lang, "nav.settings"),
                s.tab == Tab::Settings,
                p,
                |s: &mut State| s.tab = Tab::Settings,
            ),
        ],
    )
    .gap(5.0)
    .items_center();

    let hide_btn = pill_button(
        "nav/hide",
        i18n::t(lang, "action.hide"),
        false,
        p,
        |s: &mut State| {
            if let Some(app) = &s.app_handle {
                app.close();
            }
        },
    );

    let nav = logical_row(dir, [nav_tabs, hide_btn])
        .w_full()
        .items_center()
        .justify_between();

    col().w_full().gap(10.0).child(top).child(nav)
}

struct PrayerRowProps<'a> {
    label: &'a str,
    time_hm: &'a str,
    is_next: bool,
    is_passed: bool,
    adjustment: i32,
}

fn prayer_row(props: PrayerRowProps<'_>, dir: Direction, lang: &str, p: Palette) -> El {
    let PrayerRowProps {
        label,
        time_hm,
        is_next,
        is_passed,
        adjustment,
    } = props;
    let is_rtl = dir.is_rtl();
    let name_style = TextStyle::new(
        if is_rtl { 19.0 } else { 15.5 },
        if is_next { 700.0 } else { 400.0 },
    )
    .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
    .lh(26.0);
    let time_style = TextStyle::new(17.0, 600.0)
        .family(NUMERIC_FAMILY)
        .lh(24.0)
        .features("'tnum' 1");

    let mut start_items = vec![
        text(label)
            .font(name_style)
            .color(if is_passed && !is_next {
                p.ivory.alpha(0.62)
            } else {
                p.ivory
            }),
    ];
    if is_next {
        start_items.push(
            row()
                .px(9.0)
                .py(2.0)
                .radius(999.0)
                .fill(p.badge_bg)
                .border(1.0, p.gold.alpha(0.5))
                .child(
                    text(i18n::t(lang, "hero.next_badge"))
                        .font(TextStyle::new(11.0, 600.0).family(UI_FAMILY).lh(16.0))
                        .color(p.badge_fg),
                ),
        );
    }
    if adjustment != 0 {
        let sign = if adjustment > 0 { "+" } else { "" };
        start_items.push(
            text(bidi_isolate_ltr(&format!("{sign}{adjustment}m")))
                .font(
                    TextStyle::new(11.0, 400.0)
                        .family(NUMERIC_FAMILY)
                        .lh(16.0)
                        .features("'tnum' 1"),
                )
                .color(p.ivory_muted),
        );
    }

    let start_slot = logical_row(dir, start_items).items_center().gap(8.0);
    let end_slot = text(ensure_latin_digits(time_hm))
        .font(time_style)
        .color(if is_next {
            p.gold_soft
        } else if is_passed {
            p.gold.alpha(0.55)
        } else {
            p.gold
        });

    logical_row(dir, [start_slot, end_slot])
        .w_full()
        .px(16.0)
        .py(8.0)
        .radius(12.0)
        .items_center()
        .justify_between()
        .fill(if is_next { p.surface_active } else { p.surface })
        .border(1.0, if is_next { p.active_border } else { p.hairline })
}

fn today_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let is_rtl = dir.is_rtl();
    let loc = s
        .settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let profile = s.settings.get_active_calculation_profile();
    let tz = KnownLocations::resolve_timezone(&loc.time_zone_id, loc.country_code.as_deref());
    let now_fixed = s.now_utc.with_timezone(&tz).fixed_offset();
    let today = now_fixed.date_naive();
    let tomorrow = today + chrono::TimeDelta::days(1);
    let sched = PrayerEngine::calculate(today, &loc, &profile, Some(tz));
    let sched_tmrw = PrayerEngine::calculate(tomorrow, &loc, &profile, Some(tz));
    let next = PrayerTimeline::get_next_with_tomorrow(&sched, &sched_tmrw, now_fixed);
    let qibla = QiblaCalculator::calculate(loc.latitude, loc.longitude);
    let octant = QiblaCalculator::compass_octant_key(qibla.bearing_degrees);

    let sched_prev =
        PrayerEngine::calculate(today - chrono::TimeDelta::days(1), &loc, &profile, Some(tz));
    let previous = PrayerTimeline::get_previous_with_yesterday(&sched_prev, &sched, now_fixed);

    let qibla_line = format!(
        "{}: {} ({})",
        i18n::t(lang, "hero.qibla"),
        bidi_isolate_ltr(&format!("{:.1}° {octant}", qibla.bearing_degrees)),
        bidi_isolate_ltr(&format!("{:.0} km", qibla.distance_km))
    );

    let hero_frame = col()
        .w_full()
        .px(22.0)
        .py(18.0)
        .radius(18.0)
        .items_center()
        .gap(6.0)
        .linear_gradient(
            135.0,
            [(0.0, p.hero_top), (0.55, p.hero_mid), (1.0, p.hero_bottom)],
        )
        .border(1.0, p.gold.alpha(0.38));

    let adhan_now = s
        .active_alert
        .as_ref()
        .filter(|alert| alert.kind == "PrayerStart");
    let hero = match (adhan_now, next) {
        (Some(alert), _) => adhan_now_hero(hero_frame, alert, lang, is_rtl, p),
        (None, next) => {
            let hero = match next {
                Some(n) => countdown_hero(
                    hero_frame,
                    previous,
                    (n.event, n.time),
                    now_fixed,
                    dir,
                    lang,
                    p,
                ),
                None => hero_frame,
            };
            hero.child(
                text(ensure_latin_digits(&loc.display_name))
                    .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(19.0))
                    .color(p.ivory_muted),
            )
            .child(
                text(ensure_latin_digits(&qibla_line))
                    .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(17.0))
                    .color(p.ivory_muted.alpha(0.85)),
            )
        }
    };
    let adhan_on_screen = adhan_now.is_some();

    let is_friday = today.weekday() == chrono::Weekday::Fri;
    let display_events = [
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        if is_friday && sched.times.contains_key(&PrayerEvent::Jumuah) {
            PrayerEvent::Jumuah
        } else {
            PrayerEvent::Dhuhr
        },
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
    ];

    let mut schedule = col().w_full().gap(6.0);
    for event in display_events {
        if let Some(dt) = sched.get(event) {
            let is_next = next.is_some_and(|n| n.event == event && n.time.date_naive() == today);
            schedule = schedule.child(prayer_row(
                PrayerRowProps {
                    label: i18n::prayer_name(lang, event),
                    time_hm: &LatinDigits::time_hm(dt),
                    is_next,
                    is_passed: dt <= now_fixed,
                    adjustment: s.settings.get_minute_adjustment(event),
                },
                dir,
                lang,
                p,
            ));
        }
    }

    let imsak_str = sched.imsak().map(LatinDigits::time_hm).unwrap_or_default();
    let midnight_str = sched
        .midnight()
        .map(LatinDigits::time_hm)
        .unwrap_or_default();
    let meta_footer = logical_row(
        dir,
        [
            text(format!("{}: {}", i18n::t(lang, "hero.imsak"), imsak_str))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
            text(format!(
                "{}: {}",
                i18n::t(lang, "hero.midnight"),
                midnight_str
            ))
            .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
            .color(p.ivory_muted),
        ],
    )
    .w_full()
    .px(12.0)
    .py(4.0)
    .justify_between();

    let mut actions = vec![
        pill_button(
            "today/mute",
            if s.muted {
                i18n::t(lang, "action.unmute")
            } else {
                i18n::t(lang, "action.mute")
            },
            s.muted,
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    s.muted = ctrl.toggle_mute();
                } else {
                    s.muted = !s.muted;
                }
            },
        ),
        pill_button(
            "today/overlay",
            i18n::t(lang, "action.test_overlay"),
            false,
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.trigger_test_overlay();
                    s.active_alert = ctrl.status_snapshot(Utc::now(), true).active_alert;
                }
            },
        ),
    ];
    if s.active_alert.is_some() && !adhan_on_screen {
        actions.push(danger_button(
            "today/dismiss",
            i18n::t(lang, "action.dismiss_alert"),
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.dismiss_alert();
                }
                s.active_alert = None;
            },
        ));
    }

    let action_bar = logical_row(dir, actions).w_full().gap(8.0).items_center();

    col()
        .w_full()
        .gap(12.0)
        .child(hero)
        .child(schedule)
        .child(meta_footer)
        .child(action_bar)
}

fn locations_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let active_id = s.settings.get_active_location().map(|l| l.id);

    let mut saved_card = section_card(i18n::t(lang, "locations.saved"), dir, p);
    let can_delete = s.settings.locations.len() > 1;
    for loc in &s.settings.locations {
        let loc_id = loc.id;
        let is_active = Some(loc_id) == active_id;
        let coords = format!(
            "{:.2}, {:.2} · {}",
            loc.latitude, loc.longitude, loc.time_zone_id
        );

        let info = align_start(col().gap(2.0), dir)
            .child(
                text(ensure_latin_digits(&loc.display_name))
                    .font(TextStyle::new(13.5, 600.0).family(UI_FAMILY).lh(19.0))
                    .color(if is_active { p.gold_soft } else { p.ivory }),
            )
            .child(
                text(ensure_latin_digits(&coords))
                    .font(
                        TextStyle::new(11.0, 400.0)
                            .family(NUMERIC_FAMILY)
                            .lh(15.0)
                            .features("'tnum' 1"),
                    )
                    .color(p.ivory_muted),
            );

        let mut row_btns = vec![pill_button(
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
        )];
        if can_delete && loc.source == LocationSource::Manual {
            row_btns.push(danger_button(
                format!("loc/del/{loc_id}"),
                i18n::t(lang, "action.delete"),
                p,
                move |s: &mut State| {
                    s.mutate_settings(|cfg| {
                        cfg.locations.retain(|l| l.id != loc_id);
                        if cfg.active_location_id == Some(loc_id) {
                            cfg.active_location_id = cfg.locations.first().map(|l| l.id);
                        }
                    });
                },
            ));
        }

        let item_row = logical_row(dir, [info, logical_row(dir, row_btns).gap(6.0)])
            .w_full()
            .px(12.0)
            .py(8.0)
            .radius(10.0)
            .items_center()
            .justify_between()
            .fill(if is_active {
                p.surface_active
            } else {
                p.bg_top.alpha(0.45)
            })
            .border(
                1.0,
                if is_active {
                    p.active_border
                } else {
                    p.hairline
                },
            );
        saved_card = saved_card.child(item_row);
    }

    let input_style = TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(19.0);
    let mk_input = |key: &'static str, edit: &TextEdit, placeholder: &str, ltr: bool| {
        // Work around Rune placing single-line Align::End placeholders past the right edge when empty
        // (runtime/paint/content.rs computes rest_origin from empty layout.full_width() == 0).
        let align = if ltr || !dir.is_rtl() || edit.text.is_empty() {
            Align::Start
        } else {
            Align::End
        };
        text_input(edit, input_style)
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
    };

    let mut add_card = section_card(i18n::t(lang, "locations.add_title"), dir, p)
        .child(
            mk_input(
                "add/name",
                &s.loc_name,
                i18n::t(lang, "locations.name_placeholder"),
                false,
            )
            .on_edit(|s: &mut State| &mut s.loc_name),
        )
        .child(
            logical_row(
                Direction::Ltr,
                [
                    mk_input(
                        "add/lat",
                        &s.loc_lat,
                        i18n::t(lang, "locations.lat_placeholder"),
                        true,
                    )
                    .grow(1.0)
                    .on_edit(|s: &mut State| &mut s.loc_lat),
                    mk_input(
                        "add/lon",
                        &s.loc_lon,
                        i18n::t(lang, "locations.lon_placeholder"),
                        true,
                    )
                    .grow(1.0)
                    .on_edit(|s: &mut State| &mut s.loc_lon),
                ],
            )
            .w_full()
            .gap(8.0),
        )
        .child(
            mk_input(
                "add/tz",
                &s.loc_tz,
                i18n::t(lang, "locations.tz_placeholder"),
                true,
            )
            .on_edit(|s: &mut State| &mut s.loc_tz),
        );

    if let Some(err) = &s.loc_error {
        add_card = add_card.child(
            text(err)
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.danger),
        );
    }

    add_card = add_card.child(pill_button(
        "add/submit",
        i18n::t(lang, "action.add_location"),
        true,
        p,
        |s: &mut State| {
            let name = s.loc_name.text.trim().to_string();
            let lat_s = ensure_latin_digits(s.loc_lat.text.trim());
            let lon_s = ensure_latin_digits(s.loc_lon.text.trim());
            let tz = s.loc_tz.text.trim().to_string();
            let (Ok(lat), Ok(lon)) = (lat_s.parse::<f64>(), lon_s.parse::<f64>()) else {
                s.loc_error = Some(i18n::t(s.lang(), "locations.invalid").into());
                return;
            };
            if name.is_empty()
                || tz.is_empty()
                || !(-90.0..=90.0).contains(&lat)
                || !(-180.0..=180.0).contains(&lon)
            {
                s.loc_error = Some(i18n::t(s.lang(), "locations.invalid").into());
                return;
            }
            let new_loc = LocationProfile {
                id: Uuid::new_v4(),
                display_name: name,
                latitude: lat,
                longitude: lon,
                time_zone_id: tz,
                source: LocationSource::Manual,
                country_code: None,
                friday_time_mode: FridayTimeMode::FollowDhuhr,
                fixed_friday_local_time: None,
                suppress_dhuhr_notifications_on_friday: true,
                altitude_meters: None,
                extra: BTreeMap::new(),
            };
            let new_id = new_loc.id;
            s.mutate_settings(|cfg| {
                cfg.locations.push(new_loc);
                cfg.active_location_id = Some(new_id);
            });
            s.loc_name = TextEdit::new("");
            s.loc_lat = TextEdit::new("");
            s.loc_lon = TextEdit::new("");
            s.loc_error = None;
        },
    ));

    let presets = CalculationMethods::all_presets();
    let mut method_pills_row1 = Vec::new();
    let mut method_pills_row2 = Vec::new();
    for (idx, preset) in presets.into_iter().enumerate() {
        let pid = preset.id.clone();
        let active = s
            .settings
            .active_calculation_profile_id
            .eq_ignore_ascii_case(&pid);
        let btn = pill_button(
            format!("method/{pid}"),
            &preset.display_name,
            active,
            p,
            move |s: &mut State| {
                let id = pid.clone();
                s.mutate_settings(|cfg| cfg.active_calculation_profile_id = id);
            },
        );
        if idx < 3 {
            method_pills_row1.push(btn);
        } else {
            method_pills_row2.push(btn);
        }
    }

    let method_card = section_card(i18n::t(lang, "method.title"), dir, p)
        .child(logical_row(dir, method_pills_row1).gap(6.0))
        .child(logical_row(dir, method_pills_row2).gap(6.0))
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
        .child(add_card)
        .child(method_card)
        .child(adj_card)
}

fn update_rules(s: &mut State, f: impl FnOnce(&mut samt_core::NotificationRulesUiModel)) {
    s.mutate_settings(|cfg| {
        let mut model = NotificationRulesComposer::parse(&cfg.notification_rules);
        f(&mut model);
        let all_five: BTreeSet<PrayerEvent> = PrayerEvent::FIVE_DAILY.into_iter().collect();
        let before_set = if model.before_alerts_enabled {
            model.before_enabled_prayers.clone()
        } else {
            all_five.clone()
        };
        let start_set = if model.start_alerts_enabled {
            model.start_enabled_prayers.clone()
        } else {
            all_five
        };
        cfg.notification_rules = NotificationRulesComposer::compose(
            model.general_before_minutes,
            &model.before_exceptions,
            &before_set,
            &start_set,
            model.before_channels,
            model.start_channels,
            model.before_alerts_enabled,
            model.start_alerts_enabled,
        );
    });
}

/// Longest sound name shown on a pill.
const SOUND_LABEL_CHARS: usize = 24;

fn short_label(name: &str) -> String {
    let name = ensure_latin_digits(name);
    if name.chars().count() <= SOUND_LABEL_CHARS {
        return name;
    }
    let head: String = name.chars().take(SOUND_LABEL_CHARS - 1).collect();
    format!("{head}…")
}

fn sound_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let is_ar = lang == "ar";
    let caption = |key: &'static str| {
        text(i18n::t(lang, key))
            .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
            .color(p.ivory_muted)
    };

    // Built-ins filtered by role, then the user's files, which fit either slot.
    let choices = |role: SoundCatalogRole| -> Vec<(String, String)> {
        SoundCatalogItem::built_in_catalog()
            .iter()
            .filter(|item| item.role == role || item.role == SoundCatalogRole::Any)
            .map(|item| {
                let label = if is_ar {
                    item.display_name_ar
                } else {
                    item.display_name_en
                };
                (item.id.to_string(), label.to_string())
            })
            .chain(
                s.settings
                    .user_sounds
                    .iter()
                    .map(|u| (u.id.clone(), short_label(&u.display_name))),
            )
            .collect()
    };
    let pill_rows = |prefix: &str,
                     selected: &str,
                     options: Vec<(String, String)>,
                     select: fn(&mut AppSettings, String)| {
        let mut rows = align_start(col().w_full().gap(6.0), dir);
        for chunk in options.chunks(3) {
            let pills: Vec<El> = chunk
                .iter()
                .map(|(id, label)| {
                    let id = id.clone();
                    pill_button(
                        format!("{prefix}/{id}"),
                        label,
                        selected == id,
                        p,
                        move |s: &mut State| {
                            let id = id.clone();
                            s.mutate_settings(|cfg| select(cfg, id));
                        },
                    )
                })
                .collect();
            rows = rows.child(logical_row(dir, pills).gap(6.0));
        }
        rows
    };

    let adhan_rows = pill_rows(
        "snd/adhan",
        &s.settings.adhan_sound_id,
        choices(SoundCatalogRole::Adhan),
        |cfg, id| cfg.adhan_sound_id = id,
    );
    let pre_rows = pill_rows(
        "snd/pre",
        &s.settings.pre_alert_sound_id,
        choices(SoundCatalogRole::PreAlert),
        |cfg, id| cfg.pre_alert_sound_id = id,
    );

    let mut card = section_card(i18n::t(lang, "settings.sound_adhan"), dir, p)
        .child(adhan_rows)
        .child(caption("settings.sound_pre"))
        .child(pre_rows)
        .child(caption("settings.sound_yours"));

    for sound in &s.settings.user_sounds {
        let id = sound.id.clone();
        card = card.child(
            logical_row(
                dir,
                [
                    text(short_label(&sound.display_name))
                        .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        format!("snd/remove/{id}"),
                        i18n::t(lang, "action.delete"),
                        false,
                        p,
                        move |s: &mut State| {
                            if let Some(ctrl) = &s.controller {
                                ctrl.stop_audio();
                            }
                            let id = id.clone();
                            s.mutate_settings(|cfg| {
                                sounds::remove(cfg, &id, &sounds::user_sounds_dir())
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        );
    }

    let add_button = pill_button(
        "snd/add",
        i18n::t(lang, "settings.sound_add"),
        false,
        p,
        |_: &mut State| {},
    )
    .on_press_tx(|_: &mut State, tx| {
        let extensions: Vec<String> = sounds::EXTENSIONS
            .iter()
            .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
            .collect();
        let extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
        let options = FileDialogOptions::default().filter("MP3 / WAV", &extensions);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match sounds::import(&path, &sounds::user_sounds_dir()) {
                Ok(entry) => {
                    s.sound_error = None;
                    s.mutate_settings(|cfg| sounds::add(cfg, entry));
                }
                Err(sounds::ImportError::Unsupported) => {
                    s.sound_error = Some("settings.sound_unsupported");
                }
                Err(sounds::ImportError::Io(err)) => {
                    eprintln!("samt-linux: could not add sound ({err})");
                    s.sound_error = Some("settings.sound_failed");
                }
            },
            Ok(None) => {}
            Err(err) => {
                eprintln!("samt-linux: file dialog failed ({err})");
                s.sound_error = Some("settings.sound_failed");
            }
        });
    });

    card = card
        .child(logical_row(dir, [add_button]))
        .child(caption("settings.sound_formats"));
    if let Some(key) = s.sound_error {
        card = card.child(
            text(i18n::t(lang, key))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.danger)
                .wrap()
                .w_full(),
        );
    }

    let preview = |key: &str, label: String, sound_id: fn(&AppSettings) -> String| {
        pill_button(key.to_string(), &label, false, p, move |s: &mut State| {
            if let Some(ctrl) = &s.controller {
                ctrl.preview_sound(&sound_id(&s.settings));
            }
        })
    };
    card.child(
        logical_row(
            dir,
            [
                preview(
                    "snd/preview_adhan",
                    format!(
                        "{} ({})",
                        i18n::t(lang, "action.preview"),
                        i18n::t(lang, "settings.sound_adhan")
                    ),
                    |cfg| cfg.adhan_sound_id.clone(),
                ),
                pill_button(
                    "snd/stop",
                    i18n::t(lang, "action.stop"),
                    false,
                    p,
                    |s: &mut State| {
                        if let Some(ctrl) = &s.controller {
                            ctrl.stop_audio();
                        }
                    },
                ),
            ],
        )
        .gap(6.0),
    )
}

fn settings_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let model = NotificationRulesComposer::parse(&s.settings.notification_rules);
    let fajr_ex = model
        .before_exceptions
        .get(&PrayerEvent::Fajr)
        .copied()
        .flatten()
        .unwrap_or(0);

    let fajr_ex_label = if fajr_ex == 0 {
        "0m".to_string()
    } else {
        format!("{fajr_ex}m")
    };
    let before_card = section_card(i18n::t(lang, "settings.before_title"), dir, p)
        .child(
            logical_row(
                dir,
                [pill_button(
                    "rules/before_toggle",
                    if model.before_alerts_enabled {
                        i18n::t(lang, "settings.on")
                    } else {
                        i18n::t(lang, "settings.off")
                    },
                    model.before_alerts_enabled,
                    p,
                    |s: &mut State| {
                        update_rules(s, |m| m.before_alerts_enabled = !m.before_alerts_enabled);
                    },
                )],
            )
            .gap(8.0),
        )
        .child(small_stepper(
            "rules/before_min",
            i18n::t(lang, "settings.before_general"),
            &format!("{}m", model.general_before_minutes),
            dir,
            p,
            |s: &mut State| {
                update_rules(s, |m| {
                    m.general_before_minutes = (m.general_before_minutes - 5).clamp(5, 60);
                });
            },
            |s: &mut State| {
                update_rules(s, |m| {
                    m.general_before_minutes = (m.general_before_minutes + 5).clamp(5, 60);
                });
            },
        ))
        .child(small_stepper(
            "rules/fajr_ex",
            i18n::t(lang, "settings.before_fajr"),
            &fajr_ex_label,
            dir,
            p,
            |s: &mut State| {
                update_rules(s, |m| {
                    let cur = m
                        .before_exceptions
                        .get(&PrayerEvent::Fajr)
                        .copied()
                        .flatten()
                        .unwrap_or(0);
                    let next = (cur - 5).max(0);
                    if next == 0 {
                        m.before_exceptions.insert(PrayerEvent::Fajr, None);
                    } else {
                        m.before_exceptions.insert(PrayerEvent::Fajr, Some(next));
                        m.before_enabled_prayers.insert(PrayerEvent::Fajr);
                    }
                });
            },
            |s: &mut State| {
                update_rules(s, |m| {
                    let cur = m
                        .before_exceptions
                        .get(&PrayerEvent::Fajr)
                        .copied()
                        .flatten()
                        .unwrap_or(0);
                    let next = (cur + 5).clamp(5, 60);
                    m.before_exceptions.insert(PrayerEvent::Fajr, Some(next));
                    m.before_enabled_prayers.insert(PrayerEvent::Fajr);
                });
            },
        ));

    let ch = model.start_channels;
    let start_card = section_card(i18n::t(lang, "settings.start_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "rules/start_toggle",
                        if model.start_alerts_enabled {
                            i18n::t(lang, "settings.on")
                        } else {
                            i18n::t(lang, "settings.off")
                        },
                        model.start_alerts_enabled,
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| m.start_alerts_enabled = !m.start_alerts_enabled);
                        },
                    ),
                    pill_button(
                        "rules/ch_notify",
                        i18n::t(lang, "settings.channel_notify"),
                        ch.contains(NotificationChannel::WINDOWS_TOAST),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels = if m
                                    .start_channels
                                    .contains(NotificationChannel::WINDOWS_TOAST)
                                {
                                    m.start_channels.remove(NotificationChannel::WINDOWS_TOAST)
                                } else {
                                    m.start_channels.union(NotificationChannel::WINDOWS_TOAST)
                                };
                            });
                        },
                    ),
                    pill_button(
                        "rules/ch_overlay",
                        i18n::t(lang, "settings.channel_overlay"),
                        ch.contains(NotificationChannel::OVERLAY),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels =
                                    if m.start_channels.contains(NotificationChannel::OVERLAY) {
                                        m.start_channels.remove(NotificationChannel::OVERLAY)
                                    } else {
                                        m.start_channels.union(NotificationChannel::OVERLAY)
                                    };
                            });
                        },
                    ),
                    pill_button(
                        "rules/ch_audio",
                        i18n::t(lang, "settings.channel_audio"),
                        ch.contains(NotificationChannel::AUDIO),
                        p,
                        |s: &mut State| {
                            update_rules(s, |m| {
                                m.start_channels =
                                    if m.start_channels.contains(NotificationChannel::AUDIO) {
                                        m.start_channels.remove(NotificationChannel::AUDIO)
                                    } else {
                                        m.start_channels.union(NotificationChannel::AUDIO)
                                    };
                            });
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(pill_button(
            "settings/missed",
            &format!(
                "{}: {}",
                i18n::t(lang, "settings.missed_resume"),
                if s.settings.show_missed_alert_on_resume {
                    i18n::t(lang, "settings.on")
                } else {
                    i18n::t(lang, "settings.off")
                }
            ),
            s.settings.show_missed_alert_on_resume,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.show_missed_alert_on_resume = !cfg.show_missed_alert_on_resume;
                });
            },
        ));

    let sound_card = sound_card(s, p);

    let lang_buttons: Vec<El> = i18n::SUPPORTED_LANGUAGES
        .into_iter()
        .map(|code| {
            pill_button(
                format!("lang/{code}"),
                i18n::language_label(code),
                lang == code,
                p,
                move |s: &mut State| {
                    s.mutate_settings(|cfg| cfg.language = code.to_string());
                },
            )
        })
        .collect();

    let appearance_card = section_card(i18n::t(lang, "settings.language"), dir, p)
        .child(logical_row(dir, lang_buttons).gap(6.0))
        .child(
            text(i18n::t(lang, "settings.theme"))
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        )
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "theme/night",
                        i18n::t(lang, "settings.theme_night"),
                        s.package == ThemePackage::NightMosque,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| cfg.theme = "night_mosque".into());
                        },
                    ),
                    pill_button(
                        "theme/omarchy",
                        i18n::t(lang, "settings.theme_omarchy"),
                        s.package == ThemePackage::SystemOmarchy,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| cfg.theme = "omarchy".into());
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(
            text(i18n::t(lang, "settings.updates_note"))
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        );

    let exit_row = logical_row(
        dir,
        [danger_button(
            "settings/exit",
            i18n::t(lang, "action.exit"),
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.stop_audio();
                }
                if let Some(app) = &s.app_handle {
                    app.quit();
                }
            },
        )],
    )
    .w_full();

    // Adhkar reminders card.
    let adhkar_card = section_card(i18n::t(lang, "settings.adhkar_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.adhkar_master"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "adhkar_cfg/master",
                        i18n::t(
                            lang,
                            if s.settings.adhkar_reminders_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.adhkar_reminders_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_reminders_enabled = !cfg.adhkar_reminders_enabled
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "adhkar_cfg/morning",
                        i18n::t(lang, "settings.adhkar_morning"),
                        s.settings.adhkar_morning_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_morning_enabled = !cfg.adhkar_morning_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/evening",
                        i18n::t(lang, "settings.adhkar_evening"),
                        s.settings.adhkar_evening_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_evening_enabled = !cfg.adhkar_evening_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/after",
                        i18n::t(lang, "settings.adhkar_after_prayer"),
                        s.settings.adhkar_after_prayer_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_after_prayer_enabled = !cfg.adhkar_after_prayer_enabled
                            });
                        },
                    ),
                    pill_button(
                        "adhkar_cfg/sleep",
                        i18n::t(lang, "settings.adhkar_sleep"),
                        s.settings.adhkar_sleep_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_sleep_enabled = !cfg.adhkar_sleep_enabled
                            });
                        },
                    ),
                ],
            )
            .gap(5.0),
        )
        .child(small_stepper(
            "adhkar_cfg/m_time",
            i18n::t(lang, "settings.adhkar_morning"),
            &s.settings.adhkar_morning_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_morning_time = step_clock_hm(&cfg.adhkar_morning_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_morning_time = step_clock_hm(&cfg.adhkar_morning_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/e_time",
            i18n::t(lang, "settings.adhkar_evening"),
            &s.settings.adhkar_evening_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_evening_time = step_clock_hm(&cfg.adhkar_evening_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_evening_time = step_clock_hm(&cfg.adhkar_evening_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/s_time",
            i18n::t(lang, "settings.adhkar_sleep"),
            &s.settings.adhkar_sleep_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_sleep_time = step_clock_hm(&cfg.adhkar_sleep_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_sleep_time = step_clock_hm(&cfg.adhkar_sleep_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "adhkar_cfg/delay",
            i18n::t(lang, "settings.adhkar_delay"),
            &format!("{}m", s.settings.adhkar_after_prayer_delay_minutes),
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_after_prayer_delay_minutes =
                        (cfg.adhkar_after_prayer_delay_minutes - 5).max(0)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.adhkar_after_prayer_delay_minutes =
                        (cfg.adhkar_after_prayer_delay_minutes + 5).min(180)
                });
            },
        ))
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.adhkar_auto_advance"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "adhkar_cfg/auto",
                        i18n::t(
                            lang,
                            if s.settings.adhkar_auto_advance_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.adhkar_auto_advance_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.adhkar_auto_advance_enabled = !cfg.adhkar_auto_advance_enabled
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        );

    // Calendar & special-day reminders card.
    let cal_cfg_card = section_card(i18n::t(lang, "settings.cal_title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "settings.cal_master"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "cal_cfg/master",
                        i18n::t(
                            lang,
                            if s.settings.special_day_reminders_enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.special_day_reminders_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_reminders_enabled =
                                    !cfg.special_day_reminders_enabled
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            logical_row(
                dir,
                [
                    pill_button(
                        "cal_cfg/islamic",
                        i18n::t(lang, "settings.cal_islamic"),
                        s.settings.special_day_islamic_set_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_islamic_set_enabled =
                                    !cfg.special_day_islamic_set_enabled
                            });
                        },
                    ),
                    pill_button(
                        "cal_cfg/country",
                        i18n::t(lang, "settings.cal_country"),
                        s.settings.special_day_country_set_enabled,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.special_day_country_set_enabled =
                                    !cfg.special_day_country_set_enabled
                            });
                        },
                    ),
                ],
            )
            .gap(6.0),
        )
        .child(small_stepper(
            "cal_cfg/time",
            i18n::t(lang, "settings.cal_time"),
            &s.settings.special_day_reminder_time,
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.special_day_reminder_time =
                        step_clock_hm(&cfg.special_day_reminder_time, -30)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.special_day_reminder_time =
                        step_clock_hm(&cfg.special_day_reminder_time, 30)
                });
            },
        ))
        .child(small_stepper(
            "cal_cfg/offset",
            i18n::t(lang, "settings.cal_offset"),
            &bidi_isolate_ltr(&if s.settings.hijri_day_offset > 0 {
                format!("+{}", s.settings.hijri_day_offset)
            } else {
                s.settings.hijri_day_offset.to_string()
            }),
            dir,
            p,
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.hijri_day_offset =
                        HijriConverter::clamp_day_offset(cfg.hijri_day_offset - 1)
                });
            },
            |s: &mut State| {
                s.mutate_settings(|cfg| {
                    cfg.hijri_day_offset =
                        HijriConverter::clamp_day_offset(cfg.hijri_day_offset + 1)
                });
            },
        ));

    // Updates card (opt-outable notice only; never self-installs on Arch/Linux).
    let update_status_line = match &s.update_state {
        UpdateCheckState::Idle => format!("v{}", ensure_latin_digits(updates::CURRENT_VERSION)),
        UpdateCheckState::Checking => i18n::t(lang, "updates.checking").to_string(),
        UpdateCheckState::UpToDate { current, .. } => format!(
            "{} (v{})",
            i18n::t(lang, "updates.up_to_date"),
            ensure_latin_digits(current)
        ),
        UpdateCheckState::Available {
            current, available, ..
        } => format!(
            "{}: v{} → v{}",
            i18n::t(lang, "updates.available"),
            ensure_latin_digits(current),
            ensure_latin_digits(available)
        ),
        UpdateCheckState::Failed { message } => format!(
            "{}: {}",
            i18n::t(lang, "updates.failed"),
            ensure_latin_digits(message)
        ),
    };

    let updates_card = section_card(i18n::t(lang, "updates.title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "updates.auto_check"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "updates/auto",
                        i18n::t(
                            lang,
                            if s.settings.auto_check_updates {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.auto_check_updates,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.auto_check_updates = !cfg.auto_check_updates
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            logical_row(
                dir,
                [
                    text(ensure_latin_digits(&update_status_line))
                        .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                        .color(p.gold_soft),
                    pill_button(
                        "updates/check",
                        i18n::t(lang, "updates.check_now"),
                        false,
                        p,
                        |s: &mut State| {
                            if let (Some(ctrl), Some(app)) = (&s.controller, &s.app_handle) {
                                let app_cb = app.clone();
                                s.update_banner_dismissed = false;
                                ctrl.trigger_update_check(move |next_state| {
                                    app_cb.update(move |st, _tx| {
                                        st.update_state = next_state;
                                    });
                                });
                            }
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            text(i18n::t(lang, "updates.package_hint"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        );

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(before_card)
        .child(start_card)
        .child(adhkar_card)
        .child(cal_cfg_card)
        .child(sound_card)
        .child(updates_card)
        .child(appearance_card)
        .child(exit_row)
}

/// Quiet gold becomes a warmer amber for the last ten minutes.
const FINAL_STRETCH_COLOR: &str = "#F29E4C";

/// The signature element: how long until the next Adhan.
fn countdown_hero(
    frame: El,
    previous: Option<(PrayerEvent, DateTime<FixedOffset>)>,
    next: (PrayerEvent, DateTime<FixedOffset>),
    now: DateTime<FixedOffset>,
    dir: Direction,
    lang: &str,
    p: Palette,
) -> El {
    let (next_event, next_time) = next;
    let remaining = next_time - now;
    let urgent = PrayerTimeline::is_final_stretch(remaining);
    let accent = if urgent {
        rune::color::hex(FINAL_STRETCH_COLOR).unwrap_or(p.gold_soft)
    } else {
        p.gold_soft
    };
    // Breathe once a second; the UI ticks at that rate while visible.
    let dimmed = urgent && !env_reduce_motion() && remaining.num_seconds() % 2 == 0;
    let title =
        i18n::t(lang, "hero.time_until").replace("{prayer}", i18n::prayer_name(lang, next_event));

    let endpoint = |event: PrayerEvent, time: DateTime<FixedOffset>| {
        text(ensure_latin_digits(&format!(
            "{} {}",
            i18n::prayer_name(lang, event),
            LatinDigits::time_hm(time)
        )))
        .font(TextStyle::new(12.5, 600.0).family(UI_FAMILY).lh(18.0))
        .color(p.ivory_muted)
    };

    let mut hero = frame
        .child(
            text(title)
                .font(TextStyle::new(17.0, 700.0).family(UI_FAMILY).lh(26.0))
                .color(p.ivory),
        )
        .child(
            text(ensure_latin_digits(&PrayerTimeline::format_countdown_hms(
                remaining,
            )))
            .font(
                TextStyle::new(72.0, 700.0)
                    .family(NUMERIC_FAMILY)
                    .lh(84.0)
                    .tracking(-1.0)
                    .features("'tnum' 1"),
            )
            .color(accent)
            .opacity(if dimmed { 0.6 } else { 1.0 })
            .opacity_motion(Curve::ease_in_out(0.9)),
        );

    if let Some((previous_event, previous_time)) = previous {
        let elapsed = PrayerTimeline::elapsed_fraction(previous_time, next_time, now);
        // The bar fills from the reading start: right in Arabic, left otherwise.
        let track = align_start(col().w_full().radius(999.0).fill(p.hairline), dir)
            .child(row().w_frac(elapsed).h(8.0).radius(999.0).fill(accent));
        hero = hero.child(track).child(
            logical_row(
                dir,
                [
                    endpoint(previous_event, previous_time),
                    endpoint(next_event, next_time),
                ],
            )
            .w_full()
            .justify_between(),
        );
    }
    hero
}

/// Replaces the countdown while the Adhan is on.
fn adhan_now_hero(
    frame: El,
    alert: &ActiveAlertSnapshot,
    lang: &str,
    is_rtl: bool,
    p: Palette,
) -> El {
    let name = PrayerEvent::parse_ignore_case(&alert.prayer_id)
        .map_or(alert.prayer_name_en.as_str(), |e| {
            i18n::prayer_name(lang, e)
        });
    frame
        .py(26.0)
        .border(2.0, p.gold)
        .child(
            text(i18n::t(lang, "hero.adhan_now"))
                .font(TextStyle::new(17.0, 700.0).family(UI_FAMILY).lh(26.0))
                .color(p.ivory),
        )
        .child(
            text(name)
                .font(
                    TextStyle::new(if is_rtl { 56.0 } else { 44.0 }, 700.0)
                        .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
                        .lh(72.0),
                )
                .color(p.gold_soft),
        )
        .child(
            text(ensure_latin_digits(&alert.time_hm))
                .font(TextStyle::new(22.0, 600.0).family(NUMERIC_FAMILY).lh(30.0))
                .color(p.ivory_muted),
        )
        .child(
            row()
                .key("today/stop_adhan")
                .role("button")
                .label(i18n::t(lang, "action.stop_adhan"))
                .focusable(true)
                .px(56.0)
                .py(14.0)
                .radius(14.0)
                .fill(p.danger)
                .on_press(|s: &mut State| {
                    if let Some(ctrl) = &s.controller {
                        ctrl.dismiss_alert();
                    }
                    s.active_alert = None;
                })
                .child(
                    text(i18n::t(lang, "action.stop_adhan"))
                        .font(TextStyle::new(18.0, 700.0).family(UI_FAMILY).lh(26.0))
                        .color(p.ivory),
                ),
        )
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    if env_reduce_motion() {
        cx.reduced_motion(true);
    }
    let p = s.palette();
    let dir = s.dir();
    let lang = s.lang();

    if s.preview_overlay_scene {
        let dismiss_label = i18n::t(lang, "action.dismiss");
        let dismiss_btn = row()
            .px(14.0)
            .py(6.0)
            .radius(10.0)
            .fill(p.surface_active)
            .border(1.0, p.gold.alpha(0.55))
            .child(
                text(dismiss_label)
                    .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                    .color(p.ivory),
            );
        return col()
            .w_full()
            .h_full()
            .center()
            .padding(24.0)
            .gradient(p.bg_top, p.bg_bottom)
            .child(
                col()
                    .size(overlay::OVERLAY_SIZE.0, overlay::OVERLAY_SIZE.1)
                    .child(overlay::overlay_card(
                        i18n::t(lang, "overlay.badge_start"),
                        i18n::prayer_name(lang, PrayerEvent::Asr),
                        &s.settings
                            .get_active_location()
                            .map(|l| l.display_name.clone())
                            .unwrap_or_default(),
                        "15:42",
                        dismiss_label,
                        dir,
                        p,
                        dismiss_btn,
                    )),
            );
    }

    let body = match s.tab {
        Tab::Today => {
            let mut today_col = col().w_full().gap(8.0);
            if !s.update_banner_dismissed
                && let UpdateCheckState::Available { available, .. } = &s.update_state
            {
                let msg = ensure_latin_digits(&format!(
                    "{}: v{} — {}",
                    i18n::t(lang, "updates.available"),
                    available,
                    i18n::t(lang, "updates.package_hint")
                ));
                today_col = today_col.child(
                    logical_row(
                        dir,
                        [
                            text(msg)
                                .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(16.0))
                                .color(p.badge_fg)
                                .grow(1.0),
                            pill_button(
                                "today/update_dismiss",
                                i18n::t(lang, "updates.dismiss"),
                                false,
                                p,
                                |st: &mut State| st.update_banner_dismissed = true,
                            ),
                        ],
                    )
                    .w_full()
                    .px(12.0)
                    .py(7.0)
                    .radius(10.0)
                    .items_center()
                    .gap(8.0)
                    .fill(p.badge_bg)
                    .border(1.0, p.gold.alpha(0.5)),
                );
            }
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(today_col.child(today_view(s, p)))
        }
        Tab::Adhkar => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(adhkar_view::view(s, p)),
        Tab::Calendar => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(calendar_view::view(s, p)),
        Tab::Locations => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(locations_view(s, p)),
        Tab::Settings => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(settings_view(s, p)),
    };

    col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .gradient(p.bg_top, p.bg_bottom)
        .child(header_view(s, p))
        .child(body)
}

fn step_clock_hm(raw: &str, delta_minutes: i32) -> String {
    let norm = SettingsJson::normalize_clock_time(Some(raw), "09:00");
    let parts: Vec<&str> = norm.split(':').collect();
    let h = parts
        .first()
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(9);
    let m = parts
        .get(1)
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);
    let total = (h * 60 + m + delta_minutes).rem_euclid(1440);
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn init_placeholder() -> State {
    State::new(SettingsJson::create_default(), true, None, None, None)
}

fn scene_omarchy(s: &mut State) {
    s.package = ThemePackage::SystemOmarchy;
}
fn scene_english(s: &mut State) {
    s.settings.language = "en".into();
}
fn scene_final_minutes(s: &mut State) {
    s.now_utc = Utc.with_ymd_and_hms(2026, 12, 19, 14, 44, 15).unwrap();
}
fn scene_adhan_now(s: &mut State) {
    s.active_alert = Some(ActiveAlertSnapshot {
        kind: "PrayerStart".into(),
        prayer_id: "Asr".into(),
        prayer_name_ar: "العصر".into(),
        prayer_name_en: "Asr".into(),
        time_hm: "15:51".into(),
    });
}
fn scene_user_sound(s: &mut State) {
    s.tab = Tab::Settings;
    sounds::add(
        &mut s.settings,
        samt_core::UserSoundEntry {
            id: "user-scene".into(),
            display_name: "أذان المسجد الحرام".into(),
            file_path: "/nonexistent".into(),
            extra: Default::default(),
        },
    );
}
fn scene_adhkar(s: &mut State) {
    s.tab = Tab::Adhkar;
}
fn scene_adhkar_reader(s: &mut State) {
    s.tab = Tab::Adhkar;
    s.adhkar.open_collection(AdhkarCollectionKind::Morning);
}
fn scene_adhkar_surah(s: &mut State) {
    s.tab = Tab::Adhkar;
    s.adhkar.open_collection(AdhkarCollectionKind::AfterPrayer);
    s.adhkar.active_index = 8; // 9/12 Surah Al-Ikhlas (U+06DD)
}
fn scene_calendar(s: &mut State) {
    s.tab = Tab::Calendar;
}
fn scene_locations(s: &mut State) {
    s.tab = Tab::Locations;
}
fn scene_settings(s: &mut State) {
    s.tab = Tab::Settings;
}
fn scene_overlay(s: &mut State) {
    s.preview_overlay_scene = true;
}
fn scene_overlay_omarchy(s: &mut State) {
    s.package = ThemePackage::SystemOmarchy;
    s.preview_overlay_scene = true;
}

/// Handle CLI subcommands (`--help`, `--version`, `status [--json]`, `activate`, `toggle-mute`, `dismiss-alert`, `test-overlay`, `open-adhkar`, `open-calendar`, `check-updates`, `quit`).
/// Returns `Some(exit_code)` when handled without starting the GUI.
fn handle_cli(args: &[String]) -> Option<i32> {
    let cmd = args.first()?.as_str();
    let sock = socket_path();
    match cmd {
        "-h" | "--help" | "help" => {
            println!(
                "samt-linux {ver} — Offline prayer times, countdown, and adhan alerts\n\
                 \n\
                 Usage:\n\
                 \x20 samt-linux [OPTIONS]\n\
                 \x20 samt-linux <COMMAND>\n\
                 \n\
                 Options:\n\
                 \x20 --background, --autostart   Start windowless in the SNI tray\n\
                 \x20 --no-tray                   Disable SNI tray registration\n\
                 \x20 -h, --help                  Print this help message\n\
                 \x20 -V, --version               Print version information\n\
                 \n\
                 Commands:\n\
                 \x20 status [--json]             Print current prayer schedule snapshot as JSON\n\
                 \x20 activate                    Show/focus the running SAMT window\n\
                 \x20 open-adhkar [SLUG]          Open the Adhkar library or reader\n\
                 \x20 open-calendar               Open the Hijri calendar page\n\
                 \x20 check-updates               Check GitHub Releases manifest (notice only)\n\
                 \x20 toggle-mute                 Toggle adhan/alert mute state\n\
                 \x20 dismiss-alert               Hide active overlay and stop audio playback\n\
                 \x20 test-overlay                Trigger a test prayer-start overlay\n\
                 \x20 quit                        Stop audio and quit the running daemon",
                ver = env!("CARGO_PKG_VERSION")
            );
            Some(0)
        }
        "-V" | "--version" | "version" => {
            println!("samt-linux {}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        "status" => {
            let resp = send_request(&sock, &IpcRequest::Status).ok();
            let snapshot = if let Some(IpcResponse {
                status: Some(snap), ..
            }) = resp
            {
                snap
            } else {
                let store = SettingsStore::new(SettingsStore::default_path());
                let settings = store.load_or_default();
                build_status_snapshot(&settings, Utc::now(), false, None, false)
            };
            println!("{}", serde_json::to_string_pretty(&snapshot).unwrap());
            Some(0)
        }
        "activate" => send_cli_cmd(&sock, IpcRequest::Activate),
        "open-adhkar" => send_cli_cmd(
            &sock,
            IpcRequest::OpenAdhkar {
                kind: args.get(1).cloned(),
            },
        ),
        "open-calendar" => send_cli_cmd(&sock, IpcRequest::OpenCalendar),
        "check-updates" => {
            let state = updates::check_default_updates();
            println!("{}", serde_json::to_string_pretty(&state).unwrap());
            Some(if matches!(state, UpdateCheckState::Failed { .. }) {
                1
            } else {
                0
            })
        }
        "toggle-mute" => send_cli_cmd(&sock, IpcRequest::ToggleMute),
        "dismiss-alert" => send_cli_cmd(&sock, IpcRequest::DismissAlert),
        "test-overlay" => send_cli_cmd(&sock, IpcRequest::TestOverlay),
        "quit" => send_cli_cmd(&sock, IpcRequest::Quit),
        _ => None,
    }
}

fn send_cli_cmd(sock: &std::path::Path, req: IpcRequest) -> Option<i32> {
    match send_request(sock, &req) {
        Ok(resp) => {
            println!("{}", serde_json::to_string(&resp).unwrap());
            Some(if resp.ok { 0 } else { 1 })
        }
        Err(err) => {
            let resp = IpcResponse::err(format!("SAMT daemon not reachable: {err}"));
            println!("{}", serde_json::to_string(&resp).unwrap());
            Some(1)
        }
    }
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = handle_cli(&raw_args) {
        std::process::exit(code);
    }

    let is_headless = raw_args
        .iter()
        .any(|a| a == "--snap" || a == "--tree" || a == "--script");
    let start_background = raw_args
        .iter()
        .any(|a| a == "--background" || a == "--autostart");
    let no_tray = raw_args.iter().any(|a| a == "--no-tray");
    let rune_args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--background" && a != "--autostart" && a != "--no-tray")
        .collect();

    // Single-instance check: if a daemon is already listening, activate it and exit.
    if !is_headless
        && let Ok(resp) = send_request(&socket_path(), &IpcRequest::Activate)
        && resp.ok
    {
        return;
    }

    let store = SettingsStore::new(SettingsStore::default_path());
    let initial_settings = if is_headless {
        SettingsJson::create_default()
    } else {
        store.load_or_default()
    };

    let mut spec = AppSpec::new("سَمت / SAMT", (560.0, 820.0), init_placeholder, view);
    spec.min_size = Some((460.0, 680.0));
    spec.fonts = SAMT_FONTS;
    spec.families = ("Cairo", "ui-monospace");
    spec.scenes = &[
        ("omarchy", scene_omarchy),
        ("english", scene_english),
        ("adhkar", scene_adhkar),
        ("adhkar_reader", scene_adhkar_reader),
        ("adhkar_surah", scene_adhkar_surah),
        ("calendar", scene_calendar),
        ("locations", scene_locations),
        ("settings", scene_settings),
        ("overlay", scene_overlay),
        ("overlay_omarchy", scene_overlay_omarchy),
        ("final_minutes", scene_final_minutes),
        ("adhan_now", scene_adhan_now),
        ("user_sound", scene_user_sound),
    ];

    #[cfg(feature = "omarchy")]
    let app_spec = omarchy_rune::app(spec);
    #[cfg(not(feature = "omarchy"))]
    let app_spec = spec;

    let mut app = RuneApp::new(app_spec)
        .args(rune_args)
        .keep_running()
        .release_gpu_when_closed()
        .on_close(|_s, _tx| {
            // Closing hides to SNI tray; full quit via tray Quit or Settings Exit button.
        });

    if start_background && !is_headless {
        app = app.windowless();
    }

    let overlay_self = Arc::new(OnceLock::new());
    let dismiss_cb_slot: Arc<OnceLock<Arc<dyn Fn() + Send + Sync>>> = Arc::new(OnceLock::new());
    let overlay_handle = app.overlay(
        overlay::spec(),
        OverlayState::sample(overlay_self.clone(), dismiss_cb_slot.clone()),
    );
    let _ = overlay_self.set(overlay_handle.clone());

    if is_headless {
        let oh = overlay_handle.clone();
        app.init(move || State::new(initial_settings, true, None, Some(oh), None))
            .run();
        return;
    }

    let audio = AudioController::start();
    let controller = RuntimeController::new(
        initial_settings.clone(),
        audio,
        overlay_handle.clone(),
        store,
    );
    {
        let ctrl_dismiss = controller.clone();
        let _ = dismiss_cb_slot.set(Arc::new(move || ctrl_dismiss.dismiss_alert()));
    }

    let app_handle = app.handle();

    let tray_handle = if no_tray {
        None
    } else {
        let app_adhkar = app_handle.clone();
        let ctrl_mute = controller.clone();
        let ctrl_dismiss = controller.clone();
        let ctrl_overlay = controller.clone();
        let ctrl_quit = controller.clone();
        let ui_sync_mute = app_handle.clone();
        let ui_sync_dismiss = app_handle.clone();
        let app_quit = app_handle.clone();
        tray::start(
            app_handle.clone(),
            &initial_settings.language,
            Arc::new(move || {
                app_adhkar.open();
                app_adhkar.update(|s, _tx| s.tab = Tab::Adhkar);
            }),
            Arc::new(move || {
                let m = ctrl_mute.toggle_mute();
                ui_sync_mute.update(move |s, _tx| s.muted = m);
            }),
            Arc::new(move || {
                ctrl_dismiss.dismiss_alert();
                ui_sync_dismiss.update(|s, _tx| s.active_alert = None);
            }),
            Arc::new(move || ctrl_overlay.trigger_test_overlay()),
            Arc::new(move || {
                ctrl_quit.stop_audio();
                app_quit.quit();
            }),
        )
    };
    controller.attach_tray(tray_handle);

    {
        let app_open = app_handle.clone();
        controller.set_adhkar_opener(Arc::new(move |kind| {
            app_open.open();
            app_open.update(move |s, _tx| {
                s.tab = Tab::Adhkar;
                s.adhkar.open_collection(kind);
            });
            app_open.focus();
        }));
    }

    // Local Unix IPC server for single-instance activation and Omarchy bar widget.
    let _ipc_server = {
        let ctrl_ipc = controller.clone();
        let app_ipc = app_handle.clone();
        IpcServer::bind(socket_path(), move |req| match req {
            IpcRequest::Activate => {
                app_ipc.open();
                IpcResponse::ok()
            }
            IpcRequest::Status => {
                IpcResponse::with_status(ctrl_ipc.status_snapshot(Utc::now(), true))
            }
            IpcRequest::DismissAlert => {
                ctrl_ipc.dismiss_alert();
                app_ipc.update(|s, _tx| s.active_alert = None);
                IpcResponse::ok()
            }
            IpcRequest::ToggleMute => {
                let m = ctrl_ipc.toggle_mute();
                app_ipc.update(move |s, _tx| s.muted = m);
                IpcResponse::with_muted(m)
            }
            IpcRequest::SetMute { muted } => {
                let m = ctrl_ipc.set_muted(muted);
                app_ipc.update(move |s, _tx| s.muted = m);
                IpcResponse::with_muted(m)
            }
            IpcRequest::TestOverlay => {
                ctrl_ipc.trigger_test_overlay();
                IpcResponse::ok()
            }
            IpcRequest::OpenAdhkar { kind } => {
                app_ipc.open();
                let parsed = kind.as_deref().and_then(AdhkarCollectionKind::parse_slug);
                app_ipc.update(move |s, _tx| {
                    s.tab = Tab::Adhkar;
                    if let Some(k) = parsed {
                        s.adhkar.open_collection(k);
                    }
                });
                IpcResponse::ok()
            }
            IpcRequest::OpenCalendar => {
                app_ipc.open();
                app_ipc.update(|s, _tx| s.tab = Tab::Calendar);
                IpcResponse::ok()
            }
            IpcRequest::Quit => {
                ctrl_ipc.stop_audio();
                app_ipc.quit();
                IpcResponse::ok()
            }
        })
        .map_err(|err| eprintln!("samt-linux: IPC server failed ({err})"))
        .ok()
    };

    // Opt-outable startup update check (notice only; never self-installs).
    if initial_settings.auto_check_updates {
        let ctrl_upd = controller.clone();
        let app_upd = app_handle.clone();
        let _ = std::thread::Builder::new()
            .name("samt-startup-update".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                ctrl_upd.trigger_update_check(move |next_state| {
                    app_upd.update(move |s, _tx| s.update_state = next_state);
                });
            });
    }

    // Start 1-second background scheduler; updates Rune UI only while visible.
    {
        let ui_tick = app_handle.clone();
        controller.spawn_scheduler(move |muted, active_alert, update_state| {
            if ui_tick.is_visible() {
                ui_tick.update(move |s, _tx| {
                    if !s.fixed_clock {
                        s.now_utc = Utc::now();
                    }
                    s.muted = muted;
                    s.active_alert = active_alert;
                    if matches!(
                        update_state,
                        UpdateCheckState::Available { .. } | UpdateCheckState::UpToDate { .. }
                    ) || matches!(s.update_state, UpdateCheckState::Idle)
                    {
                        s.update_state = update_state;
                    }
                });
            }
        });
    }

    let ctrl_init = controller.clone();
    let ah_init = app_handle.clone();
    let oh_init = overlay_handle.clone();
    app.init(move || {
        State::new(
            initial_settings,
            false,
            Some(ctrl_init),
            Some(oh_init),
            Some(ah_init),
        )
    })
    .run();
}
