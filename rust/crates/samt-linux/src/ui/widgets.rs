//! Small reusable UI builders.

use rune::{El, TextEdit, TextStyle, col, row, text};
use samt_core::SettingsJson;

use crate::rtl::{Direction, align_start, ensure_latin_digits, logical_row};
use crate::state::State;
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};

pub(crate) fn pill_button(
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

pub(crate) fn danger_button(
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

pub(crate) fn section_card(title: &str, dir: Direction, p: Palette) -> El {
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

pub(crate) fn small_stepper(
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

/// Longest sound name shown on a pill.
const SOUND_LABEL_CHARS: usize = 24;

pub(crate) fn short_label(name: &str) -> String {
    let name = ensure_latin_digits(name);
    if name.chars().count() <= SOUND_LABEL_CHARS {
        return name;
    }
    let head: String = name.chars().take(SOUND_LABEL_CHARS - 1).collect();
    format!("{head}…")
}

pub(crate) fn step_clock_hm(raw: &str, delta_minutes: i32) -> String {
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

/// Applies `change` to a field while it is typed in, keeping the caret where it was in the
/// text. Used for Latin digits, as the Windows editors do.
pub(crate) fn rewrite_typed(edit: &mut TextEdit, change: fn(&str) -> String) {
    let changed = change(&edit.text);
    if changed != edit.text {
        let caret = change(&edit.text[..edit.focus]).len();
        edit.replace_text(changed);
        edit.set_caret(caret);
    }
}
