use rune::{Align, El, TextStyle, col, row, text};
use samt_core::{
    AdhkarAutoAdvance, AdhkarBasmala, AdhkarCatalog, AdhkarCollectionKind, AdhkarItem,
    AdhkarLibraryGroup, AdhkarReadingSession,
};

use crate::i18n;
use crate::rtl::{align_start, ensure_latin_digits, logical_row};
use crate::state::State;
use crate::theme::{DISPLAY_FAMILY, NASKH_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::pill_button;

/// Dots per row in the reader's item path.
const DOTS_PER_ROW: usize = 15;
/// Brief hold so the completed count is visible before moving on.
const AUTO_ADVANCE_DELAY: std::time::Duration = std::time::Duration::from_millis(400);

#[derive(Clone, Debug, Default)]
pub struct AdhkarUiState {
    pub selected_group: Option<AdhkarLibraryGroup>,
    pub active_collection: Option<AdhkarCollectionKind>,
    pub active_index: usize,
    pub session: AdhkarReadingSession,
}

impl AdhkarUiState {
    pub fn open_collection(&mut self, kind: AdhkarCollectionKind) {
        self.active_collection = Some(kind);
        self.active_index = 0;
        self.session.bind(kind, true);
    }

    pub fn close_reader(&mut self) {
        self.active_collection = None;
        self.active_index = 0;
    }
}

pub fn view(s: &State, p: Palette) -> El {
    if let Some(kind) = s.adhkar.active_collection {
        reader_view(s, kind, p)
    } else {
        library_view(s, p)
    }
}

fn library_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    let mut filter_pills = vec![pill_button(
        "adhkar/grp/all",
        i18n::t(lang, "adhkar.group.all"),
        s.adhkar.selected_group.is_none(),
        p,
        |st: &mut State| st.adhkar.selected_group = None,
    )];
    for grp in AdhkarLibraryGroup::ALL {
        let key = format!("adhkar/grp/{}", grp as u8);
        let active = s.adhkar.selected_group == Some(grp);
        filter_pills.push(pill_button(
            key,
            i18n::t(lang, grp.i18n_key()),
            active,
            p,
            move |st: &mut State| st.adhkar.selected_group = Some(grp),
        ));
    }

    // Wrap into two compact rows so pills never overflow on 460–560px widths.
    let row1: Vec<El> = filter_pills.iter().take(3).cloned().collect();
    let row2: Vec<El> = filter_pills.into_iter().skip(3).collect();

    let mut cards = col().w_full().gap(6.0);
    for coll in AdhkarCatalog::all() {
        if let Some(grp) = s.adhkar.selected_group
            && coll.group != grp
        {
            continue;
        }
        let kind = coll.kind;
        let title = i18n::t(lang, &coll.title_key);
        let count_text = ensure_latin_digits(&format!(
            "{} {}",
            coll.items.len(),
            i18n::t(lang, "adhkar.items_unit")
        ));

        let mut meta_items = vec![
            text(count_text)
                .font(
                    TextStyle::new(11.5, 400.0)
                        .family(UI_FAMILY)
                        .lh(16.0)
                        .features("'tnum' 1"),
                )
                .color(p.ivory_muted),
        ];
        if coll.is_schedulable {
            meta_items.push(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(999.0)
                    .fill(p.badge_bg)
                    .border(1.0, p.gold.alpha(0.45))
                    .child(
                        text(i18n::t(lang, "adhkar.schedulable"))
                            .font(TextStyle::new(10.5, 600.0).family(UI_FAMILY).lh(14.0))
                            .color(p.badge_fg),
                    ),
            );
        }

        let start_col = align_start(col().gap(2.0), dir)
            .child(
                text(ensure_latin_digits(title))
                    .font(
                        TextStyle::new(if dir.is_rtl() { 16.5 } else { 14.0 }, 600.0)
                            .family(UI_FAMILY)
                            .lh(22.0),
                    )
                    .color(p.ivory),
            )
            .child(logical_row(dir, meta_items).items_center().gap(6.0));

        let arrow = text(if dir.is_rtl() { "‹" } else { "›" })
            .font(TextStyle::new(18.0, 600.0).family(UI_FAMILY).lh(20.0))
            .color(p.gold_soft);

        cards = cards.child(
            logical_row(dir, [start_col, arrow])
                .key(format!("adhkar/open/{}", kind.slug()))
                .role("button")
                .label(title)
                .focusable(true)
                .w_full()
                .px(14.0)
                .py(10.0)
                .radius(12.0)
                .items_center()
                .justify_between()
                .fill(p.surface)
                .border(1.0, p.hairline)
                .on_press(move |st: &mut State| st.adhkar.open_collection(kind)),
        );
    }

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(
            align_start(col().w_full().gap(6.0), dir)
                .child(
                    text(i18n::t(lang, "adhkar.title"))
                        .font(TextStyle::new(16.0, 700.0).family(UI_FAMILY).lh(22.0))
                        .color(p.gold_soft),
                )
                .child(logical_row(dir, row1).gap(6.0))
                .child(logical_row(dir, row2).gap(6.0)),
        )
        .child(cards)
        .child(
            text(i18n::t(lang, "adhkar.disclaimer"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted.alpha(0.75))
                .wrap()
                .align(Align::Center)
                .w_full(),
        )
}

fn reader_view(s: &State, kind: AdhkarCollectionKind, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let coll = AdhkarCatalog::get(kind);
    let total = coll.items.len();
    let idx = s.adhkar.active_index.min(total.saturating_sub(1));
    let item = &coll.items[idx];

    let count = s.adhkar.session.get_count(&item.id);
    let target = AdhkarReadingSession::get_target(item);
    let is_complete = count >= target;

    let progress_label = format!("{}/{}", idx + 1, total);
    let reps_label = format!(
        "{}/{}",
        s.adhkar.session.completed_repetitions(),
        s.adhkar.session.total_repetitions()
    );

    let top_bar = logical_row(
        dir,
        [
            pill_button(
                "adhkar/back",
                i18n::t(lang, "adhkar.back"),
                false,
                p,
                |st: &mut State| st.adhkar.close_reader(),
            ),
            text(ensure_latin_digits(&progress_label))
                .font(
                    TextStyle::new(13.0, 600.0)
                        .family(NUMERIC_FAMILY)
                        .lh(18.0)
                        .features("'tnum' 1"),
                )
                .color(p.gold_soft),
            pill_button(
                "adhkar/reset",
                i18n::t(lang, "adhkar.reset"),
                false,
                p,
                |st: &mut State| st.adhkar.session.reset(),
            ),
        ],
    )
    .w_full()
    .items_center()
    .justify_between();

    let title_row = logical_row(
        dir,
        [
            text(i18n::t(lang, &coll.title_key))
                .font(TextStyle::new(18.0, 700.0).family(UI_FAMILY).lh(25.0))
                .color(p.ivory),
            text(ensure_latin_digits(&reps_label))
                .font(
                    TextStyle::new(12.0, 600.0)
                        .family(NUMERIC_FAMILY)
                        .lh(17.0)
                        .features("'tnum' 1"),
                )
                .color(p.ivory_muted),
        ],
    )
    .w_full()
    .items_center()
    .justify_between();

    let body_text = ensure_latin_digits(AdhkarBasmala::body_arabic(item));
    // Use Amiri for Quranic surahs, Ayat al-Kursi, and any item with U+06DD (end-of-ayah):
    // NotoNaskhArabic-Regular.ttf gives U+06DD adv=189 vs glyph_w=1118 (overlapping letters),
    // while Amiri-Regular.ttf gives proper adv=1279 and crisp Quranic pause marks.
    let use_quran_font = AdhkarBasmala::shows_basmala(item) || body_text.contains('\u{06DD}');

    // Numbered path: jump to any item, ticks mark the finished ones.
    let dots: Vec<El> = coll
        .items
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let done = s.adhkar.session.is_item_complete(entry);
            let current = i == idx;
            let (fill, ink) = if current {
                (p.gold, p.bg_top)
            } else if done {
                (p.gold.alpha(0.4), p.ivory)
            } else {
                (p.surface_active, p.ivory_muted)
            };
            row()
                .key(format!("adhkar/dot/{i}"))
                .role("button")
                .label((i + 1).to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .radius(11.0)
                .center()
                .fill(fill)
                .on_press(move |st: &mut State| st.adhkar.active_index = i)
                .child(
                    text(if done {
                        "✓".to_string()
                    } else {
                        (i + 1).to_string()
                    })
                    .font(TextStyle::new(11.0, 600.0).family(NUMERIC_FAMILY).lh(14.0))
                    .color(ink),
                )
        })
        .collect();
    let mut path = col().w_full().items_center().gap(4.0);
    for chunk in dots.chunks(DOTS_PER_ROW) {
        path = path.child(logical_row(dir, chunk.to_vec()).gap(4.0));
    }

    let completed = s.adhkar.session.completed_item_count();
    let progress = logical_row(
        dir,
        [
            align_start(col().grow(1.0).radius(999.0).fill(p.hairline), dir).child(
                row()
                    .w_frac(s.adhkar.session.item_progress() as f32)
                    .h(6.0)
                    .radius(999.0)
                    .fill(p.gold),
            ),
            text(format!("{completed}/{total}"))
                .font(TextStyle::new(12.0, 600.0).family(NUMERIC_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        ],
    )
    .w_full()
    .items_center()
    .gap(10.0);

    let item_for_card = item.clone();
    let mut body_card = col()
        .key("adhkar/card")
        .on_press(move |st: &mut State| count_once(st, &item_for_card, idx, total))
        .w_full()
        .min_w(0.0)
        .items_center()
        .px(24.0)
        .py(22.0)
        .radius(16.0)
        .gap(12.0)
        .fill(p.surface)
        .border(
            1.0,
            if is_complete {
                p.gold.alpha(0.75)
            } else {
                p.hairline
            },
        );

    if AdhkarBasmala::shows_istiadhah(item) {
        body_card = body_card.child(
            text(AdhkarBasmala::ISTIADHAH_CHROME_TEXT)
                .font(TextStyle::new(16.0, 400.0).family(DISPLAY_FAMILY).lh(26.0))
                .color(p.gold_soft)
                .align(Align::Center)
                .w_full(),
        );
    }
    if AdhkarBasmala::shows_basmala(item) {
        body_card = body_card.child(
            text(AdhkarBasmala::CHROME_TEXT)
                .font(TextStyle::new(18.0, 700.0).family(DISPLAY_FAMILY).lh(30.0))
                .color(p.gold_soft)
                .align(Align::Center)
                .w_full(),
        );
    }

    let body_style = if use_quran_font {
        TextStyle::new(24.0, 400.0).family(DISPLAY_FAMILY).lh(46.0)
    } else {
        TextStyle::new(20.0, 400.0).family(NASKH_FAMILY).lh(36.0)
    };

    body_card = body_card.child(
        text(body_text)
            .font(body_style)
            .color(p.ivory)
            .wrap()
            .align(Align::Center)
            .w_full(),
    );

    if item.benefit_text.is_some() || item.reference.is_some() {
        body_card = body_card.child(row().w_full().h(1.0).fill(p.hairline));
    }

    if let Some(benefit) = &item.benefit_text {
        body_card = body_card.child(
            text(ensure_latin_digits(benefit))
                .font(TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(19.0))
                .color(p.ivory_muted)
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    }
    if let Some(reference) = &item.reference {
        body_card = body_card.child(
            text(ensure_latin_digits(reference))
                .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(16.0))
                .color(p.gold_soft.alpha(0.85))
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    }

    let counter_label = i18n::t(
        lang,
        if is_complete {
            "adhkar.completed"
        } else {
            "adhkar.tap_count"
        },
    );
    let counter_digits = ensure_latin_digits(&format!("{count}/{target}"));

    let item_for_tap = item.clone();
    let count_btn = logical_row(
        dir,
        [
            text(counter_label)
                .font(TextStyle::new(15.5, 700.0).family(UI_FAMILY).lh(22.0))
                .color(if is_complete { p.gold_soft } else { p.ivory }),
            text(counter_digits)
                .font(
                    TextStyle::new(16.5, 700.0)
                        .family(NUMERIC_FAMILY)
                        .lh(22.0)
                        .features("'tnum' 1"),
                )
                .color(p.gold_soft),
        ],
    )
    .key("adhkar/tap")
    .role("button")
    .label(i18n::t(lang, "adhkar.tap_count"))
    .focusable(true)
    .w_full()
    .py(14.0)
    .gap(10.0)
    .radius(14.0)
    .center()
    .fill(if is_complete {
        p.badge_bg
    } else {
        p.surface_active
    })
    .border(1.5, p.gold.alpha(if is_complete { 0.85 } else { 0.5 }))
    .on_press(move |st: &mut State| count_once(st, &item_for_tap, idx, total));

    let item_for_done = item.clone();
    let mark_done = logical_row(
        dir,
        [pill_button(
            "adhkar/mark_done",
            i18n::t(lang, "adhkar.mark_done"),
            false,
            p,
            move |st: &mut State| {
                st.adhkar.session.mark_complete(&item_for_done);
                advance_if_done(st, &item_for_done, idx, total);
            },
        )],
    )
    .w_full()
    .justify_center();

    let nav_row = logical_row(
        dir,
        [
            pill_button(
                "adhkar/prev",
                i18n::t(lang, "adhkar.prev"),
                false,
                p,
                move |st: &mut State| {
                    st.adhkar.active_index = idx.saturating_sub(1);
                },
            ),
            pill_button(
                "adhkar/auto_advance",
                &format!(
                    "{}: {}",
                    i18n::t(lang, "adhkar.auto_advance"),
                    i18n::t(
                        lang,
                        if s.settings.adhkar_auto_advance_enabled {
                            "settings.on"
                        } else {
                            "settings.off"
                        }
                    )
                ),
                s.settings.adhkar_auto_advance_enabled,
                p,
                |st: &mut State| {
                    st.mutate_settings(|cfg| {
                        cfg.adhkar_auto_advance_enabled = !cfg.adhkar_auto_advance_enabled
                    });
                },
            ),
            pill_button(
                "adhkar/next",
                i18n::t(lang, "adhkar.next"),
                false,
                p,
                move |st: &mut State| {
                    if idx + 1 < total {
                        st.adhkar.active_index = idx + 1;
                    }
                },
            ),
        ],
    )
    .w_full()
    .items_center()
    .justify_between();

    let inner = col()
        .w_full()
        .max_w(720.0)
        .gap(10.0)
        .child(top_bar)
        .child(title_row)
        .child(path)
        .child(progress)
        .child(body_card)
        .child(count_btn)
        .child(mark_done)
        .child(nav_row)
        .child(
            text(i18n::t(lang, "adhkar.disclaimer"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted.alpha(0.75))
                .wrap()
                .align(Align::Center)
                .w_full(),
        );

    col().w_full().items_center().padding(2.0).child(inner)
}

/// One tap on the card or the counter.
fn count_once(st: &mut State, item: &AdhkarItem, idx: usize, total: usize) {
    if st.adhkar.session.is_item_complete(item) {
        return;
    }
    st.adhkar.session.increment(item);
    advance_if_done(st, item, idx, total);
}

fn advance_if_done(st: &mut State, item: &AdhkarItem, idx: usize, total: usize) {
    let done = st.adhkar.session.is_item_complete(item);
    if !AdhkarAutoAdvance::should_advance(st.settings.adhkar_auto_advance_enabled, done, idx, total)
    {
        return;
    }
    let Some(app) = st.app_handle.clone() else {
        st.adhkar.active_index = idx + 1;
        return;
    };
    let collection = st.adhkar.active_collection;
    let item = item.clone();
    std::thread::spawn(move || {
        std::thread::sleep(AUTO_ADVANCE_DELAY);
        app.update(move |st, _tx| {
            // Skip if the reader moved or was reset in the meantime.
            if st.adhkar.active_collection == collection
                && st.adhkar.active_index == idx
                && st.adhkar.session.is_item_complete(&item)
            {
                st.adhkar.active_index = idx + 1;
            }
        });
    });
}
