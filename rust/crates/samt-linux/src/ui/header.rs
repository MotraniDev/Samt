use chrono::Datelike;
use rune::{Cx, El, TextStyle, col, row, text};
use samt_core::{KnownLocations, LatinDigits, ramadan};

use crate::i18n;
use crate::rtl::{align_end, align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::pill_button;

/// Every button of the navigation bar, by key.
const NAV_KEYS: [&str; 7] = [
    "nav/today",
    "nav/adhkar",
    "nav/calendar",
    "nav/locations",
    "nav/settings",
    "nav/diagnostics",
    "nav/hide",
];
const NAV_GAP: f32 = 5.0;

/// Whether buttons this wide fit one line of a bar `bar` wide. What has not been
/// laid out yet counts as not fitting, so nothing is ever cut off.
fn one_line_fits(bar: Option<f32>, buttons: impl Iterator<Item = Option<f32>>) -> bool {
    let gaps = NAV_GAP * (NAV_KEYS.len() - 1) as f32;
    let needed = buttons.sum::<Option<f32>>();
    matches!((bar, needed), (Some(bar), Some(needed)) if needed + gaps <= bar)
}

pub(crate) fn header_view(s: &State, p: Palette, cx: &Cx<State>) -> El {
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
            text(i18n::t(lang, s.package.label_key()))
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

    let tab = |key: &'static str, label: &str, tab: Tab| {
        pill_button(
            key,
            i18n::t(lang, label),
            s.tab == tab,
            p,
            move |s: &mut State| s.go_to(tab),
        )
    };
    let mut main_tabs = vec![
        tab("nav/today", "nav.today", Tab::Today),
        tab("nav/adhkar", "nav.adhkar", Tab::Adhkar),
        tab("nav/calendar", "nav.calendar", Tab::Calendar),
        tab("nav/locations", "nav.locations", Tab::Locations),
    ];
    let more_tabs = [
        tab("nav/settings", "nav.settings", Tab::Settings),
        tab("nav/diagnostics", "nav.diagnostics", Tab::Diagnostics),
    ];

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

    // One line where it fits; the last two destinations go below otherwise.
    let width = |key| cx.layout_size(key).map(|[w, _]| w);
    // Every width is read before any is judged: Rune only measures the keys that
    // were asked for, and a lazy sum would stop at the first unknown one.
    let buttons = NAV_KEYS.map(width);
    let one_line = one_line_fits(width("nav/bar"), buttons.into_iter());
    let mut second = None;
    if one_line {
        main_tabs.extend(more_tabs);
    } else {
        second = Some(logical_row(dir, more_tabs).gap(NAV_GAP).items_center());
    }
    let first = logical_row(
        dir,
        [
            logical_row(dir, main_tabs).gap(NAV_GAP).items_center(),
            hide_btn,
        ],
    )
    .w_full()
    .items_center()
    .justify_between();
    let mut nav = align_start(col().key("nav/bar").w_full().gap(5.0), dir).child(first);
    if let Some(second) = second {
        nav = nav.child(second);
    }

    col().w_full().gap(10.0).child(top).child(nav)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_needs_room_for_every_button_and_gap() {
        // Seven buttons of 60 and six gaps of 5 are 450.
        let buttons = || NAV_KEYS.into_iter().map(|_| Some(60.0));
        assert!(one_line_fits(Some(450.0), buttons()));
        assert!(!one_line_fits(Some(449.0), buttons()));
        assert!(!one_line_fits(None, buttons()));
        assert!(!one_line_fits(Some(900.0), [Some(60.0), None].into_iter()));
    }
}
