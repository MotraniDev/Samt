use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate, NaiveTime};
use rune::{Align, El, TextEdit, TextStyle, col, row, text, text_input};
use samt_core::{
    CalendarCountryResolver, CalendarPrimaryMode, HijriConverter, KnownLocations, LatinDigits,
    SettingsJson, SpecialDayMark, SpecialDayResolver, SpecialDaySource, UserCalendarReminder,
};
use uuid::Uuid;

use crate::i18n;
use crate::rtl::{align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{danger_button, pill_button, section_card, small_stepper};

pub struct CalendarUiState {
    pub view_hijri_year: i32,
    pub view_hijri_month: i32,
    pub view_greg_year: i32,
    pub view_greg_month: u32,
    pub selected_civil: NaiveDate,
    pub rem_title: TextEdit,
    pub rem_time: TextEdit,
    pub rem_note: TextEdit,
    pub rem_error: Option<String>,
}

impl CalendarUiState {
    pub fn new(today: NaiveDate, hijri_offset: i32) -> Self {
        let h = HijriConverter::from_gregorian(today, hijri_offset);
        Self {
            view_hijri_year: h.year,
            view_hijri_month: h.month,
            view_greg_year: today.year(),
            view_greg_month: today.month(),
            selected_civil: today,
            rem_title: TextEdit::new(""),
            rem_time: TextEdit::new("09:00"),
            rem_note: TextEdit::new(""),
            rem_error: None,
        }
    }

    pub fn jump_to_today(&mut self, today: NaiveDate, hijri_offset: i32) {
        let h = HijriConverter::from_gregorian(today, hijri_offset);
        self.view_hijri_year = h.year;
        self.view_hijri_month = h.month;
        self.view_greg_year = today.year();
        self.view_greg_month = today.month();
        self.selected_civil = today;
    }

    pub fn step_month(&mut self, mode: CalendarPrimaryMode, delta: i32) {
        match mode {
            CalendarPrimaryMode::Hijri => {
                let mut m = self.view_hijri_month + delta;
                let mut y = self.view_hijri_year;
                while m < 1 {
                    m += 12;
                    y -= 1;
                }
                while m > 12 {
                    m -= 12;
                    y += 1;
                }
                self.view_hijri_year = y;
                self.view_hijri_month = m;
            }
            CalendarPrimaryMode::Gregorian => {
                let mut m = self.view_greg_month as i32 + delta;
                let mut y = self.view_greg_year;
                while m < 1 {
                    m += 12;
                    y -= 1;
                }
                while m > 12 {
                    m -= 12;
                    y += 1;
                }
                self.view_greg_year = y;
                self.view_greg_month = m as u32;
            }
        }
    }
}

fn days_in_gregorian_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
    next.pred_opt().unwrap().day()
}

pub fn view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let mode = s.settings.calendar_primary_mode;
    let offset = s.settings.hijri_day_offset;
    let tz = s
        .settings
        .get_active_location()
        .map(|l| KnownLocations::resolve_timezone(&l.time_zone_id, l.country_code.as_deref()))
        .unwrap_or(chrono_tz::UTC);
    let today = s.now_utc.with_timezone(&tz).date_naive();
    let country = CalendarCountryResolver::resolve(
        s.settings.calendar_country_override.as_deref(),
        s.settings
            .get_active_location()
            .and_then(|l| l.country_code.as_deref()),
    );

    let month_title = match mode {
        CalendarPrimaryMode::Hijri => ensure_latin_digits(&format!(
            "{} {}",
            i18n::hijri_month_name(lang, s.cal.view_hijri_month),
            s.cal.view_hijri_year
        )),
        CalendarPrimaryMode::Gregorian => ensure_latin_digits(&format!(
            "{} {}",
            i18n::gregorian_month_short(lang, s.cal.view_greg_month),
            s.cal.view_greg_year
        )),
    };

    let nav_header = logical_row(
        dir,
        [
            pill_button("cal/prev", "‹", false, p, move |st: &mut State| {
                st.cal.step_month(mode, -1);
            }),
            text(&month_title)
                .font(TextStyle::new(16.0, 700.0).family(UI_FAMILY).lh(22.0))
                .color(p.gold_soft),
            logical_row(
                dir,
                [
                    pill_button(
                        "cal/today",
                        i18n::t(lang, "cal.today"),
                        false,
                        p,
                        move |st: &mut State| {
                            let off = st.settings.hijri_day_offset;
                            let t = today;
                            st.cal.jump_to_today(t, off);
                        },
                    ),
                    pill_button("cal/next", "›", false, p, move |st: &mut State| {
                        st.cal.step_month(mode, 1);
                    }),
                ],
            )
            .gap(4.0),
        ],
    )
    .w_full()
    .items_center()
    .justify_between();

    let mode_and_offset = logical_row(
        dir,
        [
            logical_row(
                dir,
                [
                    pill_button(
                        "cal/mode_hijri",
                        i18n::t(lang, "cal.mode_hijri"),
                        mode == CalendarPrimaryMode::Hijri,
                        p,
                        |st: &mut State| {
                            st.mutate_settings(|cfg| {
                                cfg.calendar_primary_mode = CalendarPrimaryMode::Hijri
                            });
                        },
                    ),
                    pill_button(
                        "cal/mode_greg",
                        i18n::t(lang, "cal.mode_greg"),
                        mode == CalendarPrimaryMode::Gregorian,
                        p,
                        |st: &mut State| {
                            st.mutate_settings(|cfg| {
                                cfg.calendar_primary_mode = CalendarPrimaryMode::Gregorian
                            });
                        },
                    ),
                ],
            )
            .gap(4.0),
            row().child(small_stepper(
                "cal/offset",
                i18n::t(lang, "cal.offset"),
                &bidi_isolate_ltr(&if offset > 0 {
                    format!("+{offset}")
                } else {
                    offset.to_string()
                }),
                dir,
                p,
                |st: &mut State| {
                    st.mutate_settings(|cfg| {
                        cfg.hijri_day_offset =
                            HijriConverter::clamp_day_offset(cfg.hijri_day_offset - 1)
                    });
                },
                |st: &mut State| {
                    st.mutate_settings(|cfg| {
                        cfg.hijri_day_offset =
                            HijriConverter::clamp_day_offset(cfg.hijri_day_offset + 1)
                    });
                },
            )),
        ],
    )
    .w_full()
    .items_center()
    .justify_between()
    .gap(8.0);

    // Weekday headers (Sunday..Saturday matching calendar grid).
    let mut weekday_els = Vec::with_capacity(7);
    for wd in 0..7 {
        let key = format!("cal.day.{wd}");
        weekday_els.push(
            row().grow(1.0).w(0.0).center().py(2.0).child(
                text(i18n::t(lang, &key))
                    .font(TextStyle::new(11.0, 600.0).family(UI_FAMILY).lh(15.0))
                    .color(p.ivory_muted),
            ),
        );
    }
    let weekday_row = logical_row(dir, weekday_els).w_full().gap(4.0);

    type DayCell = (NaiveDate, i32, i32, bool, SpecialDayMark);

    // Build month cells: (civil, primary_num, secondary_num, is_ramadan, mark)
    let raw_cells: Vec<DayCell> = match mode {
        CalendarPrimaryMode::Hijri => SpecialDayResolver::for_hijri_month(
            s.cal.view_hijri_year,
            s.cal.view_hijri_month,
            offset,
            Some(&country),
        )
        .into_iter()
        .map(|cell| {
            let mark = cell.mark();
            (
                cell.civil_date,
                cell.hijri.day,
                cell.civil_date.day() as i32,
                cell.is_ramadan(),
                mark,
            )
        })
        .collect(),
        CalendarPrimaryMode::Gregorian => {
            let count = days_in_gregorian_month(s.cal.view_greg_year, s.cal.view_greg_month);
            (1..=count)
                .map(|day| {
                    let civil =
                        NaiveDate::from_ymd_opt(s.cal.view_greg_year, s.cal.view_greg_month, day)
                            .unwrap();
                    let h = HijriConverter::from_gregorian(civil, offset);
                    let mark = SpecialDayResolver::for_civil_date(civil, offset, Some(&country))
                        .map(|d| d.mark())
                        .unwrap_or(SpecialDayMark::None);
                    (civil, day as i32, h.day, h.is_ramadan(), mark)
                })
                .collect()
        }
    };

    let lead_blanks = raw_cells
        .first()
        .map(|(d, _, _, _, _)| d.weekday().num_days_from_sunday() as usize)
        .unwrap_or(0);

    let mut slots: Vec<Option<DayCell>> = vec![None; lead_blanks];
    slots.extend(raw_cells.into_iter().map(Some));
    while !slots.len().is_multiple_of(7) {
        slots.push(None);
    }

    let mut grid = col().w_full().gap(4.0).child(weekday_row);
    for week in slots.chunks(7) {
        let mut cells = Vec::with_capacity(7);
        for slot in week {
            if let Some((civil, prim, sec, is_ram, mark)) = *slot {
                let is_today = civil == today;
                let is_sel = civil == s.cal.selected_civil;
                let dot_color = match mark {
                    SpecialDayMark::Islamic => Some(p.gold_soft),
                    SpecialDayMark::Country => Some(p.danger),
                    SpecialDayMark::Both => Some(p.gold),
                    SpecialDayMark::None => None,
                };
                let mut cell_col = col()
                    .key(format!("cal/day/{civil}"))
                    .role("button")
                    .focusable(true)
                    .grow(1.0)
                    .w(0.0)
                    .py(5.0)
                    .px(2.0)
                    .radius(9.0)
                    .items_center()
                    .gap(1.0)
                    .fill(if is_sel {
                        p.surface_active
                    } else if is_ram {
                        p.badge_bg.alpha(0.55)
                    } else {
                        p.bg_top.alpha(0.45)
                    })
                    .border(
                        if is_sel || is_today { 1.25 } else { 0.75 },
                        if is_sel {
                            p.gold
                        } else if is_today {
                            p.gold_soft.alpha(0.7)
                        } else {
                            p.hairline
                        },
                    )
                    .on_press(move |st: &mut State| {
                        st.cal.selected_civil = civil;
                    })
                    .child(
                        text(ensure_latin_digits(&prim.to_string()))
                            .font(
                                TextStyle::new(
                                    13.5,
                                    if is_sel || is_today { 700.0 } else { 600.0 },
                                )
                                .family(NUMERIC_FAMILY)
                                .lh(17.0)
                                .features("'tnum' 1"),
                            )
                            .color(if is_sel { p.gold_soft } else { p.ivory }),
                    )
                    .child(
                        text(ensure_latin_digits(&sec.to_string()))
                            .font(
                                TextStyle::new(9.5, 400.0)
                                    .family(NUMERIC_FAMILY)
                                    .lh(12.0)
                                    .features("'tnum' 1"),
                            )
                            .color(p.ivory_muted.alpha(0.75)),
                    );

                if let Some(dc) = dot_color {
                    cell_col = cell_col.child(row().size(5.0, 5.0).radius(999.0).fill(dc));
                } else {
                    cell_col = cell_col.child(row().size(5.0, 5.0));
                }
                cells.push(cell_col);
            } else {
                cells.push(row().grow(1.0).w(0.0).py(5.0));
            }
        }
        grid = grid.child(logical_row(dir, cells).w_full().gap(4.0));
    }

    let cal_card = col()
        .w_full()
        .px(12.0)
        .py(12.0)
        .radius(14.0)
        .gap(8.0)
        .fill(p.surface)
        .border(1.0, p.hairline)
        .child(nav_header)
        .child(mode_and_offset)
        .child(grid);

    // Selected day sheet: dual date, special days + mute, custom reminders.
    let sel = s.cal.selected_civil;
    let sel_h = HijriConverter::from_gregorian(sel, offset);
    let dual_title = ensure_latin_digits(&format!(
        "{}  ·  {}",
        LatinDigits::hijri(
            sel_h.day,
            i18n::hijri_month_name(lang, sel_h.month),
            sel_h.year
        ),
        sel.format("%Y-%m-%d")
    ));

    let mut day_sheet = section_card(&dual_title, dir, p);
    if let Some(resolved) = SpecialDayResolver::for_civil_date(sel, offset, Some(&country)) {
        for def in resolved.definitions {
            let def_id = def.id;
            let is_muted = s
                .settings
                .special_day_muted_ids
                .iter()
                .any(|m| m.eq_ignore_ascii_case(def_id));
            let source_label = if def.source == SpecialDaySource::Islamic {
                i18n::t(lang, "cal.source_islamic")
            } else {
                i18n::t(lang, "cal.source_country")
            };
            let title_line = if def.is_commonly_observed {
                format!(
                    "{} ({})",
                    i18n::t(lang, def.display_key),
                    i18n::t(lang, "cal.commonly_observed")
                )
            } else {
                i18n::t(lang, def.display_key).to_string()
            };

            let info = align_start(col().gap(2.0), dir)
                .child(
                    text(ensure_latin_digits(&title_line))
                        .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                        .color(if is_muted { p.ivory_muted } else { p.ivory }),
                )
                .child(
                    text(source_label)
                        .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(15.0))
                        .color(p.gold_soft.alpha(0.85)),
                );

            let mute_btn = pill_button(
                format!("cal/mute/{def_id}"),
                i18n::t(
                    lang,
                    if is_muted {
                        "cal.unmute_day"
                    } else {
                        "cal.mute_day"
                    },
                ),
                is_muted,
                p,
                move |st: &mut State| {
                    st.mutate_settings(|cfg| {
                        if let Some(pos) = cfg
                            .special_day_muted_ids
                            .iter()
                            .position(|m| m.eq_ignore_ascii_case(def_id))
                        {
                            cfg.special_day_muted_ids.remove(pos);
                        } else {
                            cfg.special_day_muted_ids.push(def_id.to_string());
                        }
                    });
                },
            );

            day_sheet = day_sheet.child(
                logical_row(dir, [info, mute_btn])
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .radius(10.0)
                    .items_center()
                    .justify_between()
                    .fill(p.bg_top.alpha(0.45))
                    .border(1.0, p.hairline),
            );
        }
    } else {
        day_sheet = day_sheet.child(
            text(i18n::t(lang, "cal.no_special"))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        );
    }

    // Custom reminders for selected civil date.
    let mut rem_card = section_card(i18n::t(lang, "cal.reminders_title"), dir, p);
    let todays_rems: Vec<UserCalendarReminder> = s
        .settings
        .user_calendar_reminders
        .iter()
        .filter(|r| r.civil_date == sel)
        .cloned()
        .collect();

    if todays_rems.is_empty() {
        rem_card = rem_card.child(
            text(i18n::t(lang, "cal.no_reminders"))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        );
    } else {
        for rem in todays_rems {
            let rid = rem.id;
            let info = align_start(col().gap(1.0), dir).child(
                text(ensure_latin_digits(&format!(
                    "{} — {}",
                    rem.title, rem.time
                )))
                .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                .color(if rem.enabled { p.ivory } else { p.ivory_muted }),
            );
            let info = if !rem.note.is_empty() {
                info.child(
                    text(ensure_latin_digits(&rem.note))
                        .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                        .color(p.ivory_muted),
                )
            } else {
                info
            };

            let actions = logical_row(
                dir,
                [
                    pill_button(
                        format!("cal/rem_toggle/{rid}"),
                        i18n::t(
                            lang,
                            if rem.enabled {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        rem.enabled,
                        p,
                        move |st: &mut State| {
                            st.mutate_settings(|cfg| {
                                if let Some(found) =
                                    cfg.user_calendar_reminders.iter_mut().find(|r| r.id == rid)
                                {
                                    found.enabled = !found.enabled;
                                }
                            });
                        },
                    ),
                    danger_button(
                        format!("cal/rem_del/{rid}"),
                        i18n::t(lang, "action.delete"),
                        p,
                        move |st: &mut State| {
                            st.mutate_settings(|cfg| {
                                cfg.user_calendar_reminders.retain(|r| r.id != rid);
                            });
                        },
                    ),
                ],
            )
            .gap(4.0);

            rem_card = rem_card.child(
                logical_row(dir, [info, actions])
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .radius(10.0)
                    .items_center()
                    .justify_between()
                    .fill(p.bg_top.alpha(0.45))
                    .border(1.0, p.hairline),
            );
        }
    }

    // Add reminder form (with safe Align::Start workaround for empty Rune single-line inputs).
    let input_style = TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(18.0);
    let mk_input = |key: &'static str, edit: &TextEdit, placeholder: &str, ltr: bool| {
        let align = if ltr || !dir.is_rtl() || edit.text.is_empty() {
            Align::Start
        } else {
            Align::End
        };
        text_input(edit, input_style)
            .key(key)
            .single_line()
            .w_full()
            .px(10.0)
            .py(6.0)
            .radius(9.0)
            .fill(p.bg_top.alpha(0.65))
            .border(1.0, p.hairline)
            .color(p.ivory)
            .align(align)
            .placeholder(placeholder, p.ivory_muted.alpha(0.6))
    };

    rem_card = rem_card
        .child(
            logical_row(
                dir,
                [
                    mk_input(
                        "cal/rem_title",
                        &s.cal.rem_title,
                        i18n::t(lang, "cal.title_placeholder"),
                        false,
                    )
                    .grow(1.0)
                    .on_edit(|st: &mut State| &mut st.cal.rem_title),
                    mk_input(
                        "cal/rem_time",
                        &s.cal.rem_time,
                        i18n::t(lang, "cal.time_placeholder"),
                        true,
                    )
                    .w(86.0)
                    .on_edit(|st: &mut State| &mut st.cal.rem_time),
                ],
            )
            .w_full()
            .gap(6.0),
        )
        .child(
            mk_input(
                "cal/rem_note",
                &s.cal.rem_note,
                i18n::t(lang, "cal.note_placeholder"),
                false,
            )
            .on_edit(|st: &mut State| &mut st.cal.rem_note),
        );

    if let Some(err) = &s.cal.rem_error {
        rem_card = rem_card.child(
            text(err)
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.danger),
        );
    }

    rem_card = rem_card.child(pill_button(
        "cal/rem_add",
        i18n::t(lang, "cal.add_reminder"),
        true,
        p,
        move |st: &mut State| {
            let title = st.cal.rem_title.text.trim().to_string();
            let raw_time = ensure_latin_digits(st.cal.rem_time.text.trim());
            let parsed_time = NaiveTime::parse_from_str(&raw_time, "%H:%M")
                .or_else(|_| NaiveTime::parse_from_str(&raw_time, "%-H:%M"));
            if title.is_empty() || parsed_time.is_err() {
                st.cal.rem_error = Some(i18n::t(st.lang(), "cal.invalid_reminder").into());
                return;
            }
            let norm_time = SettingsJson::normalize_clock_time(Some(&raw_time), "09:00");
            let note = st.cal.rem_note.text.trim().to_string();
            let new_rem = UserCalendarReminder {
                id: Uuid::new_v4(),
                title,
                note,
                civil_date: sel,
                time: norm_time,
                repeat_count: 1,
                interval_minutes: 5,
                enabled: true,
                google_event_id: None,
                local_updated_utc: Some(chrono::Utc::now().fixed_offset()),
                last_synced_utc: None,
                extra: BTreeMap::new(),
            };
            st.mutate_settings(|cfg| cfg.user_calendar_reminders.push(new_rem));
            st.cal.rem_title = TextEdit::new("");
            st.cal.rem_note = TextEdit::new("");
            st.cal.rem_error = None;
        },
    ));

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(cal_card)
        .child(day_sheet)
        .child(rem_card)
}

/// Snapshot scene `reminder_edit` (task B).
pub(crate) fn scene_reminder_edit(s: &mut State) {
    s.tab = Tab::Calendar;
}
