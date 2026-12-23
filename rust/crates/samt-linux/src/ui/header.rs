use chrono::Datelike;
use rune::{El, TextStyle, col, row, text};
use samt_core::{KnownLocations, LatinDigits, ramadan};

use crate::i18n;
use crate::rtl::{align_end, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::pill_button;

pub(crate) fn header_view(s: &State, p: Palette) -> El {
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

    let mut title = vec![
        text(i18n::t(lang, "app.name"))
            .font(
                TextStyle::new(if is_rtl { 30.0 } else { 24.0 }, 700.0)
                    .family(if is_rtl { DISPLAY_FAMILY } else { UI_FAMILY })
                    .lh(38.0),
            )
            .color(p.gold),
    ];
    if ramadan::is_ramadan(local_date, s.settings.hijri_day_offset) {
        title.push(
            row()
                .px(10.0)
                .py(2.0)
                .radius(999.0)
                .fill(p.badge_bg)
                .border(1.0, p.gold.alpha(0.5))
                .child(
                    text(i18n::t(lang, "ramadan.badge"))
                        .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(18.0))
                        .color(p.badge_fg),
                ),
        );
    }

    let brand = align_start(col().gap(0.0), dir)
        .child(logical_row(dir, title).items_center().gap(8.0))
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
            pill_button(
                "nav/diagnostics",
                i18n::t(lang, "nav.diagnostics"),
                s.tab == Tab::Diagnostics,
                p,
                |s: &mut State| s.tab = Tab::Diagnostics,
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
