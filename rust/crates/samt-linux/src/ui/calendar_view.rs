use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use rune::{Align, El, TextEdit, TextStyle, col, edit_access, row, text, text_input};
use samt_core::{
    CalendarCountryResolver, CalendarPrimaryMode, HijriConverter, KnownLocations, LatinDigits,
    SettingsJson, SpecialDayMark, SpecialDayResolver, SpecialDaySource, UserCalendarReminder,
};
use uuid::Uuid;

use crate::i18n;
use crate::rtl::{align_start, bidi_isolate_ltr, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{danger_button, pill_button, rewrite_typed, section_card, small_stepper};

pub struct CalendarUiState {
    pub view_hijri_year: i32,
    pub view_hijri_month: i32,
    pub view_greg_year: i32,
    pub view_greg_month: u32,
    pub selected_civil: NaiveDate,
    pub rem_title: TextEdit,
    pub rem_time: TextEdit,
    pub rem_note: TextEdit,
    pub rem_repeat: TextEdit,
    pub rem_interval: TextEdit,
    pub rem_error: Option<String>,
    /// The reminder loaded into the form; `None` while adding a new one.
    pub editing: Option<Uuid>,
}

const DEFAULT_TIME: &str = "09:00";
const DEFAULT_REPEATS: i32 = 1;
const DEFAULT_INTERVAL: i32 = 5;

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
            rem_time: TextEdit::new(DEFAULT_TIME),
            rem_note: TextEdit::new(""),
            rem_repeat: TextEdit::new(DEFAULT_REPEATS.to_string()),
            rem_interval: TextEdit::new(DEFAULT_INTERVAL.to_string()),
            rem_error: None,
            editing: None,
        }
    }

    /// Empty the reminder form and leave edit mode.
    fn reset_form(&mut self) {
        self.rem_title = TextEdit::new("");
        self.rem_time = TextEdit::new(DEFAULT_TIME);
        self.rem_note = TextEdit::new("");
        self.rem_repeat = TextEdit::new(DEFAULT_REPEATS.to_string());
        self.rem_interval = TextEdit::new(DEFAULT_INTERVAL.to_string());
        self.rem_error = None;
        self.editing = None;
    }

    fn begin_edit(&mut self, reminder: &UserCalendarReminder) {
        self.rem_title = TextEdit::new(reminder.title.clone());
        self.rem_time = TextEdit::new(ensure_latin_digits(&reminder.time));
        self.rem_note = TextEdit::new(reminder.note.clone());
        self.rem_repeat = TextEdit::new(reminder.repeat_count.to_string());
        self.rem_interval = TextEdit::new(reminder.interval_minutes.to_string());
        self.rem_error = None;
        self.editing = Some(reminder.id);
    }

    /// Show another day. A reminder being edited belongs to the day left behind.
    fn select_day(&mut self, date: NaiveDate) {
        if date != self.selected_civil {
            if self.editing.is_some() {
                self.reset_form();
            }
            self.rem_error = None;
            self.selected_civil = date;
        }
    }

    pub fn jump_to_today(&mut self, today: NaiveDate, hijri_offset: i32) {
        let h = HijriConverter::from_gregorian(today, hijri_offset);
        self.view_hijri_year = h.year;
        self.view_hijri_month = h.month;
        self.view_greg_year = today.year();
        self.view_greg_month = today.month();
        self.select_day(today);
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

/// Run on every change of a form field: digits stay Latin and the last error no longer applies.
fn form_edited(cal: &mut CalendarUiState, field: fn(&mut CalendarUiState) -> &mut TextEdit) {
    rewrite_typed(field(cal), ensure_latin_digits);
    cal.rem_error = None;
}

/// What the reminder form holds, ready to store.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReminderDraft {
    title: String,
    note: String,
    time: String,
    repeat_count: i32,
    interval_minutes: i32,
}

impl ReminderDraft {
    /// `None` when the title is empty or the time is not a clock time.
    fn parse(title: &str, note: &str, time: &str, repeats: &str, interval: &str) -> Option<Self> {
        let title = title.trim();
        let time = SettingsJson::normalize_clock_time(Some(&ensure_latin_digits(time)), "");
        if title.is_empty() || time.is_empty() {
            return None;
        }
        let repeat_count = parse_clamped(repeats, DEFAULT_REPEATS, 1, 20);
        let mut interval_minutes = parse_clamped(interval, DEFAULT_INTERVAL, 0, 1440);
        // Repeats need a gap; storage applies the same rule.
        if repeat_count > 1 && interval_minutes == 0 {
            interval_minutes = DEFAULT_INTERVAL;
        }
        Some(Self {
            title: title.to_string(),
            note: note.trim().to_string(),
            time,
            repeat_count,
            interval_minutes,
        })
    }
}

/// Windows `ParseInt`: anything unreadable is the default, the rest is clamped.
fn parse_clamped(text: &str, fallback: i32, min: i32, max: i32) -> i32 {
    ensure_latin_digits(text)
        .trim()
        .parse()
        .unwrap_or(fallback)
        .clamp(min, max)
}

/// Add the draft on `civil_date`, or write it over the reminder `editing`,
/// which keeps its id, day, on/off state, sync data and unknown fields.
fn save_reminder(
    list: &mut Vec<UserCalendarReminder>,
    editing: Option<Uuid>,
    civil_date: NaiveDate,
    draft: ReminderDraft,
    now: DateTime<FixedOffset>,
) {
    let Some(id) = editing else {
        list.push(UserCalendarReminder {
            id: Uuid::new_v4(),
            title: draft.title,
            note: draft.note,
            civil_date,
            time: draft.time,
            repeat_count: draft.repeat_count,
            interval_minutes: draft.interval_minutes,
            enabled: true,
            google_event_id: None,
            local_updated_utc: Some(now),
            last_synced_utc: None,
            extra: BTreeMap::new(),
        });
        return;
    };
    if let Some(found) = list.iter_mut().find(|r| r.id == id) {
        found.title = draft.title;
        found.note = draft.note;
        found.time = draft.time;
        found.repeat_count = draft.repeat_count;
        found.interval_minutes = draft.interval_minutes;
        found.local_updated_utc = Some(now);
    }
}

/// The Add / Save button.
fn submit_reminder(st: &mut State) {
    let Some(draft) = ReminderDraft::parse(
        &st.cal.rem_title.text,
        &st.cal.rem_note.text,
        &st.cal.rem_time.text,
        &st.cal.rem_repeat.text,
        &st.cal.rem_interval.text,
    ) else {
        st.cal.rem_error = Some(i18n::t(st.lang(), "cal.invalid_reminder").into());
        return;
    };
    let editing = st.cal.editing;
    let day = st.cal.selected_civil;
    let now = Utc::now().fixed_offset();
    st.mutate_settings(|cfg| {
        save_reminder(&mut cfg.user_calendar_reminders, editing, day, draft, now)
    });
    st.cal.reset_form();
}

/// The list line: title, time and, when repeated, `(3× / 5 min)`.
fn reminder_line(reminder: &UserCalendarReminder) -> String {
    let mut line = format!("{} — {}", reminder.title, reminder.time);
    if reminder.repeat_count > 1 {
        line.push(' ');
        line.push_str(&bidi_isolate_ltr(&format!(
            "({}× / {} min)",
            reminder.repeat_count, reminder.interval_minutes
        )));
    }
    ensure_latin_digits(&line)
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
                        st.cal.select_day(civil);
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

    // Custom reminders for selected civil date, earliest first.
    let mut rem_card = section_card(i18n::t(lang, "cal.reminders_title"), dir, p);
    let mut day_reminders: Vec<&UserCalendarReminder> = s
        .settings
        .user_calendar_reminders
        .iter()
        .filter(|r| r.civil_date == sel)
        .collect();
    day_reminders.sort_by(|a, b| a.time.cmp(&b.time));

    if day_reminders.is_empty() {
        rem_card = rem_card.child(
            text(i18n::t(lang, "cal.no_reminders"))
                .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                .color(p.ivory_muted),
        );
    } else {
        for rem in day_reminders {
            let rid = rem.id;
            let is_editing = s.cal.editing == Some(rid);
            // Pressing the text loads the reminder into the form below.
            let info = align_start(col().gap(1.0), dir)
                .key(format!("cal/rem_edit/{rid}"))
                .role("button")
                .label(rem.title.as_str())
                .focusable(true)
                .grow(1.0)
                .w(0.0)
                .on_press(move |st: &mut State| {
                    if let Some(found) = st
                        .settings
                        .user_calendar_reminders
                        .iter()
                        .find(|r| r.id == rid)
                    {
                        st.cal.begin_edit(found);
                    }
                })
                .child(
                    text(reminder_line(rem))
                        .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                        .color(if rem.enabled { p.ivory } else { p.ivory_muted })
                        .wrap_anywhere(),
                );
            let info = if !rem.note.is_empty() {
                info.child(
                    text(ensure_latin_digits(&rem.note))
                        .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                        .color(p.ivory_muted)
                        .wrap_anywhere(),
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
                            if st.cal.editing == Some(rid) {
                                st.cal.reset_form();
                            }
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
                    .gap(8.0)
                    .radius(10.0)
                    .items_center()
                    .justify_between()
                    .fill(p.bg_top.alpha(0.45))
                    .border(
                        if is_editing { 1.25 } else { 1.0 },
                        if is_editing { p.gold } else { p.hairline },
                    ),
            );
        }
        rem_card = rem_card.child(
            text(i18n::t(lang, "cal.edit_hint"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(15.0))
                .color(p.ivory_muted)
                .wrap()
                .w_full(),
        );
    }

    // Add reminder form (with safe Align::Start workaround for empty Rune single-line inputs).
    let input_style = TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(18.0);
    let mk_input = |key: &'static str,
                    edit: &TextEdit,
                    field: fn(&mut CalendarUiState) -> &mut TextEdit,
                    placeholder: &str,
                    ltr: bool| {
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
            .on_edit(edit_access(move |st: &mut State| field(&mut st.cal)))
            .on_input_change(move |st: &mut State, _tx| form_edited(&mut st.cal, field))
    };

    if s.cal.editing.is_some() {
        rem_card = rem_card.child(
            text(i18n::t(lang, "cal.edit_reminder"))
                .font(TextStyle::new(12.5, 600.0).family(UI_FAMILY).lh(18.0))
                .color(p.gold_soft),
        );
    }

    // A labelled number field; two share one row.
    let number_field = |key: &'static str,
                        label: &str,
                        edit: &TextEdit,
                        field: fn(&mut CalendarUiState) -> &mut TextEdit| {
        align_start(col().grow(1.0).w(0.0).gap(3.0), dir)
            .child(
                text(label)
                    .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(15.0))
                    .color(p.ivory_muted)
                    .wrap()
                    .w_full(),
            )
            .child(mk_input(key, edit, field, "", false))
    };

    rem_card = rem_card
        .child(
            logical_row(
                dir,
                [
                    mk_input(
                        "cal/rem_title",
                        &s.cal.rem_title,
                        |c| &mut c.rem_title,
                        i18n::t(lang, "cal.title_placeholder"),
                        false,
                    )
                    .grow(1.0),
                    mk_input(
                        "cal/rem_time",
                        &s.cal.rem_time,
                        |c| &mut c.rem_time,
                        i18n::t(lang, "cal.time_placeholder"),
                        true,
                    )
                    .w(86.0),
                ],
            )
            .w_full()
            .gap(6.0),
        )
        .child(mk_input(
            "cal/rem_note",
            &s.cal.rem_note,
            |c| &mut c.rem_note,
            i18n::t(lang, "cal.note_placeholder"),
            false,
        ))
        .child(
            logical_row(
                dir,
                [
                    number_field(
                        "cal/rem_repeat",
                        i18n::t(lang, "cal.repeat_count"),
                        &s.cal.rem_repeat,
                        |c| &mut c.rem_repeat,
                    ),
                    number_field(
                        "cal/rem_interval",
                        i18n::t(lang, "cal.interval"),
                        &s.cal.rem_interval,
                        |c| &mut c.rem_interval,
                    ),
                ],
            )
            .w_full()
            .gap(6.0),
        );

    if let Some(err) = &s.cal.rem_error {
        rem_card = rem_card.child(
            text(err)
                .font(TextStyle::new(11.5, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.danger)
                .wrap()
                .w_full(),
        );
    }

    let form_actions = if s.cal.editing.is_some() {
        vec![
            pill_button(
                "cal/rem_save",
                i18n::t(lang, "cal.save_reminder"),
                true,
                p,
                submit_reminder,
            ),
            pill_button(
                "cal/rem_cancel",
                i18n::t(lang, "cal.cancel_edit"),
                false,
                p,
                |st: &mut State| st.cal.reset_form(),
            ),
        ]
    } else {
        vec![pill_button(
            "cal/rem_add",
            i18n::t(lang, "cal.add_reminder"),
            true,
            p,
            submit_reminder,
        )]
    };
    rem_card = rem_card.child(logical_row(dir, form_actions).gap(6.0));

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(cal_card)
        .child(day_sheet)
        .child(rem_card)
}

/// Snapshot scene `reminder_edit` (task B): a repeated reminder in the form.
pub(crate) fn scene_reminder_edit(s: &mut State) {
    s.tab = Tab::Calendar;
    let day = s.cal.selected_civil;
    let reminder = |n: u128, title: &str, note: &str, time: &str, repeat_count, interval| {
        UserCalendarReminder {
            id: Uuid::from_u128(n),
            title: title.into(),
            note: note.into(),
            civil_date: day,
            time: time.into(),
            repeat_count,
            interval_minutes: interval,
            enabled: true,
            google_event_id: None,
            local_updated_utc: None,
            last_synced_utc: None,
            extra: BTreeMap::new(),
        }
    };
    let edited = reminder(1, "موعد الطبيب", "أحضر نتائج التحاليل", "16:30", 3, 10);
    s.cal.begin_edit(&edited);
    // A pasted address has no spaces; it must wrap inside the card.
    let link = format!("https://example.org/{}", "unbroken-address".repeat(6));
    s.settings.user_calendar_reminders =
        vec![edited, reminder(2, "صلة الرحم", &link, "09:00", 1, 5)];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()
    }

    fn at(text: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(text).unwrap()
    }

    fn draft(title: &str, time: &str, repeats: &str, interval: &str) -> ReminderDraft {
        ReminderDraft::parse(title, "", time, repeats, interval).unwrap()
    }

    #[test]
    fn repeats_and_interval_are_clamped_like_windows() {
        let cases = [
            ("", "", 1, 5),
            ("0", "-3", 1, 0),
            ("99", "9999", 20, 1440),
            ("abc", "x", 1, 5),
            ("3", "0", 3, 5),
            ("١٢", "۳۰", 12, 30),
        ];
        for (repeats, interval, want_repeats, want_interval) in cases {
            let d = draft("t", "09:00", repeats, interval);
            assert_eq!(
                (d.repeat_count, d.interval_minutes),
                (want_repeats, want_interval),
                "{repeats:?} {interval:?}"
            );
        }
    }

    #[test]
    fn title_and_time_are_required_and_normalized() {
        assert_eq!(draft(" t ", " 7:05 ", "1", "5").title, "t");
        assert_eq!(draft("t", "7:05", "1", "5").time, "07:05");
        assert_eq!(draft("t", "١٦:٣٠", "1", "5").time, "16:30");
        for (title, time) in [("  ", "09:00"), ("t", ""), ("t", "24:00"), ("t", "soon")] {
            assert!(ReminderDraft::parse(title, "", time, "1", "5").is_none());
        }
    }

    #[test]
    fn edit_keeps_id_day_state_sync_data_and_unknown_fields() {
        let mut list = Vec::new();
        let first = at("2026-12-20T10:00:00Z");
        save_reminder(
            &mut list,
            None,
            day(),
            draft("old", "09:00", "1", "5"),
            first,
        );
        assert_eq!(list[0].local_updated_utc, Some(first));
        let id = list[0].id;
        list[0].enabled = false;
        list[0].google_event_id = Some("g1".into());
        list[0].extra.insert("color".into(), "red".into());

        let later = at("2026-12-21T10:00:00Z");
        let other_day = day().succ_opt().unwrap();
        save_reminder(
            &mut list,
            Some(id),
            other_day,
            draft("new", "10:15", "3", "7"),
            later,
        );

        assert_eq!(list.len(), 1);
        let edited = &list[0];
        assert_eq!(edited.id, id);
        assert_eq!(edited.civil_date, day());
        assert_eq!(edited.title, "new");
        assert_eq!(edited.time, "10:15");
        assert_eq!((edited.repeat_count, edited.interval_minutes), (3, 7));
        assert!(!edited.enabled);
        assert_eq!(edited.google_event_id.as_deref(), Some("g1"));
        assert_eq!(edited.extra["color"], "red");
        assert_eq!(edited.local_updated_utc, Some(later));
    }

    #[test]
    fn saving_a_reminder_that_is_gone_adds_nothing() {
        let mut list = Vec::new();
        let now = at("2026-12-20T10:00:00Z");
        save_reminder(
            &mut list,
            Some(Uuid::from_u128(9)),
            day(),
            draft("t", "09:00", "1", "5"),
            now,
        );
        assert!(list.is_empty());
    }

    #[test]
    fn cancel_and_day_change_leave_edit_mode() {
        let mut list = Vec::new();
        let now = at("2026-12-20T10:00:00Z");
        save_reminder(&mut list, None, day(), draft("t", "16:30", "3", "7"), now);

        let mut ui = CalendarUiState::new(day(), 0);
        ui.begin_edit(&list[0]);
        assert_eq!(ui.editing, Some(list[0].id));
        assert_eq!(
            (ui.rem_time.text.as_str(), ui.rem_repeat.text.as_str()),
            ("16:30", "3")
        );
        ui.select_day(day());
        assert!(ui.editing.is_some(), "the same day keeps the form");
        ui.select_day(day().succ_opt().unwrap());
        assert_eq!(ui.editing, None);
        assert_eq!(ui.rem_title.text, "");
        assert_eq!(
            (
                ui.rem_time.text.as_str(),
                ui.rem_repeat.text.as_str(),
                ui.rem_interval.text.as_str()
            ),
            ("09:00", "1", "5")
        );

        // A half-typed new reminder follows the user to another day.
        ui.rem_title = TextEdit::new("draft");
        ui.select_day(day());
        assert_eq!(ui.rem_title.text, "draft");
    }

    #[test]
    fn row_text_names_repeats_only_when_repeated() {
        let mut list = Vec::new();
        let now = at("2026-12-20T10:00:00Z");
        save_reminder(&mut list, None, day(), draft("a", "09:00", "1", "5"), now);
        save_reminder(&mut list, None, day(), draft("b", "09:00", "3", "5"), now);
        assert_eq!(reminder_line(&list[0]), "a — 09:00");
        assert_eq!(
            reminder_line(&list[1]),
            "b — 09:00 \u{2066}(3× / 5 min)\u{2069}"
        );
    }

    #[test]
    fn typing_keeps_latin_digits_and_drops_the_old_error() {
        let mut ui = CalendarUiState::new(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap(), 0);
        type Field = fn(&mut CalendarUiState) -> &mut TextEdit;
        let fields: [(Field, &str, &str); 5] = [
            (|c| &mut c.rem_time, "١٦:٣٠", "16:30"),
            (|c| &mut c.rem_repeat, "٣", "3"),
            (|c| &mut c.rem_interval, "۱۰", "10"),
            (|c| &mut c.rem_title, "موعد ٥", "موعد 5"),
            (|c| &mut c.rem_note, "plain", "plain"),
        ];
        for (field, typed, shown) in fields {
            let edit = field(&mut ui);
            *edit = TextEdit::new(typed);
            edit.set_caret(typed.len());
            ui.rem_error = Some("wrong".into());

            form_edited(&mut ui, field);

            let edit = field(&mut ui);
            assert_eq!(edit.text, shown);
            assert_eq!(edit.focus, shown.len(), "the caret stays at the end");
            assert_eq!(ui.rem_error, None);
        }
    }
}
