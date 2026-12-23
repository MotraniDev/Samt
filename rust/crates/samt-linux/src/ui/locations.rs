use std::collections::BTreeMap;

use rune::{Align, El, TextEdit, TextStyle, col, text, text_input};
use samt_core::{
    AsrMadhab, CalculationMethods, FridayTimeMode, LocationProfile, LocationSource, PrayerEvent,
};
use uuid::Uuid;

use crate::i18n;
use crate::rtl::{Direction, align_start, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{danger_button, pill_button, section_card, small_stepper};

/// Inputs of the add-location form.
pub(crate) struct LocationForm {
    pub(crate) name: TextEdit,
    pub(crate) lat: TextEdit,
    pub(crate) lon: TextEdit,
    pub(crate) tz: TextEdit,
    pub(crate) error: Option<String>,
}

impl Default for LocationForm {
    fn default() -> Self {
        Self {
            name: TextEdit::new(""),
            lat: TextEdit::new(""),
            lon: TextEdit::new(""),
            tz: TextEdit::new("Africa/Algiers"),
            error: None,
        }
    }
}

/// Snapshot scene `location_edit` (task B).
pub(crate) fn scene_edit(s: &mut State) {
    s.tab = Tab::Locations;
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
                &s.loc_form.name,
                i18n::t(lang, "locations.name_placeholder"),
                false,
            )
            .on_edit(|s: &mut State| &mut s.loc_form.name),
        )
        .child(
            logical_row(
                Direction::Ltr,
                [
                    mk_input(
                        "add/lat",
                        &s.loc_form.lat,
                        i18n::t(lang, "locations.lat_placeholder"),
                        true,
                    )
                    .grow(1.0)
                    .on_edit(|s: &mut State| &mut s.loc_form.lat),
                    mk_input(
                        "add/lon",
                        &s.loc_form.lon,
                        i18n::t(lang, "locations.lon_placeholder"),
                        true,
                    )
                    .grow(1.0)
                    .on_edit(|s: &mut State| &mut s.loc_form.lon),
                ],
            )
            .w_full()
            .gap(8.0),
        )
        .child(
            mk_input(
                "add/tz",
                &s.loc_form.tz,
                i18n::t(lang, "locations.tz_placeholder"),
                true,
            )
            .on_edit(|s: &mut State| &mut s.loc_form.tz),
        );

    if let Some(err) = &s.loc_form.error {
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
            let name = s.loc_form.name.text.trim().to_string();
            let lat_s = ensure_latin_digits(s.loc_form.lat.text.trim());
            let lon_s = ensure_latin_digits(s.loc_form.lon.text.trim());
            let tz = s.loc_form.tz.text.trim().to_string();
            let (Ok(lat), Ok(lon)) = (lat_s.parse::<f64>(), lon_s.parse::<f64>()) else {
                s.loc_form.error = Some(i18n::t(s.lang(), "locations.invalid").into());
                return;
            };
            if name.is_empty()
                || tz.is_empty()
                || !(-90.0..=90.0).contains(&lat)
                || !(-180.0..=180.0).contains(&lon)
            {
                s.loc_form.error = Some(i18n::t(s.lang(), "locations.invalid").into());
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
            s.loc_form.name = TextEdit::new("");
            s.loc_form.lat = TextEdit::new("");
            s.loc_form.lon = TextEdit::new("");
            s.loc_form.error = None;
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
