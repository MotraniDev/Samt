//! Silent pop-up for calendar reminders (Phase 2, task C).
//!
//! There is one pop-up window, so its cards wait in one process-wide queue.
//! The scheduler adds and expires cards once a second ([`refresh`]); the Close
//! button advances the same queue. A card's time is counted from when it
//! appears and Close names the card it was drawn on, so neither can dismiss the
//! card that follows.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use uuid::Uuid;

use rune::{
    Align, Availability, Cx, El, OverlayHandle, OverlaySpec, ScreenEdge, TextStyle, col, row, text,
};

use crate::i18n;
use crate::rtl::{align_start, ensure_latin_digits, logical_row};
use crate::state::State;
use crate::theme::{self, NUMERIC_FAMILY, Palette, ThemePackage, UI_FAMILY};

pub const POPUP_SIZE: (f32, f32) = (400.0, 220.0);
/// Distance from the screen's side and bottom edges.
const INSET: f32 = 28.0;
/// How long a card stays, as on Windows.
const AUTO_CLOSE: Duration = Duration::from_secs(12);
/// A card that has just taken another's place ignores Close this long, so a
/// double click, or a press aimed at the old card, does not dismiss it unread.
const SWAP_GUARD: Duration = Duration::from_millis(400);

/// One reminder to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderCard {
    /// The reminder it shows, so a deleted one can be dropped.
    pub reminder_id: Uuid,
    pub title: String,
    pub note: String,
    pub time_label: String,
    /// A desktop notification was also sent for it.
    pub notified: bool,
}

/// The language and colours in force when the card is drawn.
#[derive(Clone)]
pub struct Look {
    lang: String,
    palette: Palette,
}

impl Look {
    /// From the settings' language and theme values. The system theme is read
    /// from the desktop now, so it is right even if the window was never opened.
    pub fn resolve(language: &str, theme_setting: &str) -> Self {
        let palette = match ThemePackage::from_setting(theme_setting) {
            ThemePackage::NightMosque => theme::night_mosque_palette(),
            #[cfg(feature = "omarchy")]
            package => theme::resolve_palette(package, &omarchy_rune::Theme::load()),
            #[cfg(not(feature = "omarchy"))]
            package => theme::resolve_palette(package),
        };
        Self {
            lang: i18n::normalize_lang(language).to_string(),
            palette,
        }
    }
}

struct Shown {
    id: u64,
    card: ReminderCard,
    since: Instant,
    /// It replaced a card that was on screen.
    swapped: bool,
}

/// The card on screen and those waiting for it to go.
struct Queue {
    shown: Option<Shown>,
    waiting: VecDeque<ReminderCard>,
    last_id: u64,
}

impl Queue {
    const fn new() -> Self {
        Self {
            shown: None,
            waiting: VecDeque::new(),
            last_id: 0,
        }
    }

    fn is_idle(&self) -> bool {
        self.shown.is_none() && self.waiting.is_empty()
    }

    fn current(&self) -> Option<(u64, &ReminderCard)> {
        self.shown.as_ref().map(|s| (s.id, &s.card))
    }

    fn current_id(&self) -> Option<u64> {
        self.shown.as_ref().map(|s| s.id)
    }

    fn push(&mut self, card: ReminderCard, now: Instant) {
        self.waiting.push_back(card);
        if self.shown.is_none() {
            self.advance(now, false);
        }
    }

    /// Close the card `id`. Ignored when another card has taken its place.
    fn close(&mut self, id: u64, now: Instant) {
        let closable = self.shown.as_ref().is_some_and(|s| {
            s.id == id && !(s.swapped && now.saturating_duration_since(s.since) < SWAP_GUARD)
        });
        if closable {
            self.advance(now, true);
        }
    }

    /// Close the card on screen once it has had its full time.
    fn expire(&mut self, now: Instant) {
        if self
            .shown
            .as_ref()
            .is_some_and(|s| now.saturating_duration_since(s.since) >= AUTO_CLOSE)
        {
            self.advance(now, true);
        }
    }

    /// Drop the cards `keep` refuses: those waiting and the one on screen.
    fn retain(&mut self, keep: impl Fn(&ReminderCard) -> bool, now: Instant) {
        self.waiting.retain(&keep);
        if self.shown.as_ref().is_some_and(|s| !keep(&s.card)) {
            self.advance(now, true);
        }
    }

    /// Give up on every card, the one on screen first.
    fn drain(&mut self) -> Vec<ReminderCard> {
        let shown = self.shown.take().map(|s| s.card);
        shown.into_iter().chain(self.waiting.drain(..)).collect()
    }

    fn advance(&mut self, now: Instant, swapped: bool) {
        self.shown = self.waiting.pop_front().map(|card| {
            self.last_id += 1;
            Shown {
                id: self.last_id,
                card,
                since: now,
                swapped,
            }
        });
    }
}

struct Popups {
    queue: Queue,
    look: Option<Look>,
}

static POPUPS: Mutex<Popups> = Mutex::new(Popups {
    queue: Queue::new(),
    look: None,
});

/// Held only to edit the queue and to post overlay requests, which never wait
/// for the UI thread.
fn lock(popups: &Mutex<Popups>) -> MutexGuard<'_, Popups> {
    popups.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Nothing on screen and nothing waiting.
pub(crate) fn is_idle() -> bool {
    lock(&POPUPS).queue.is_idle()
}

/// Drop the cards of reminders that are not in `saved` any more, expire the card
/// on screen if its time is up, add `cards`, and bring the window up to date. Returns the cards that can't be shown because the desktop
/// refused the window; each new card tries it again.
pub(crate) fn refresh(
    handle: &OverlayHandle<PopupState>,
    look: Look,
    cards: Vec<ReminderCard>,
    saved: &HashSet<Uuid>,
    now: Instant,
) -> Vec<ReminderCard> {
    // Known only after a `show`, so it is about cards from an earlier turn.
    let refused = cards.is_empty() && handle.availability() == Availability::Unavailable;
    let mut state = lock(&POPUPS);
    let before = state.queue.current_id();
    let kept = |card: &ReminderCard| saved.contains(&card.reminder_id);
    state.queue.retain(kept, now);
    state.queue.expire(now);
    for card in cards.into_iter().filter(kept) {
        state.queue.push(card, now);
    }
    if refused {
        return state.queue.drain();
    }
    // The bottom corner at the logical end: the left one in Arabic.
    let align = if i18n::direction_for(&look.lang).is_rtl() {
        Align::Start
    } else {
        Align::End
    };
    state.look = Some(look);
    match state.queue.current_id() {
        Some(id) => {
            handle.set_align(align, INSET);
            // Redraw: the card, the language or the colours may have changed.
            handle.update(|_, _| {});
            if before != Some(id) {
                handle.show();
            }
        }
        None if before.is_some() => handle.hide(),
        None => {}
    }
    Vec::new()
}

/// The Close button of card `id`.
fn close_card(popups: &Mutex<Popups>, id: u64, handle: Option<&OverlayHandle<PopupState>>) {
    let mut state = lock(popups);
    state.queue.close(id, Instant::now());
    if state.queue.current().is_none()
        && let Some(handle) = handle
    {
        handle.hide();
    }
}

/// The pop-up window's own state.
#[derive(Default)]
pub struct PopupState {
    /// Lets the window close itself.
    pub self_handle: Arc<OnceLock<OverlayHandle<PopupState>>>,
}

/// The window never asks for the keyboard (Rune's default key policy).
pub fn spec() -> OverlaySpec<PopupState> {
    OverlaySpec {
        name: "samt-reminder-popup",
        size: POPUP_SIZE,
        edge: ScreenEdge::Bottom,
        margin: INSET,
        align: Align::End,
        inset: INSET,
        interactive: true,
        view: popup_view,
    }
}

fn close_button(lang: &str, p: Palette) -> El {
    let label = i18n::t(lang, "popup.close");
    row()
        .key("popup/close")
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .center()
        .py(5.0)
        .radius(10.0)
        .fill(p.surface_active)
        .border(1.0, p.gold.alpha(0.55))
        .child(
            text(label)
                .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(19.0))
                .color(p.ivory),
        )
}

/// The card, drawn by the pop-up window and by the snapshot scene. Long titles
/// stop after two lines and long notes after three.
fn card_view(card: &ReminderCard, lang: &str, p: Palette, close: El) -> El {
    let dir = i18n::direction_for(lang);

    let badge = row()
        .px(10.0)
        .py(2.0)
        .radius(999.0)
        .fill(p.badge_bg)
        .border(1.0, p.gold.alpha(0.5))
        .child(
            text(i18n::t(lang, "notify.user_reminder_title"))
                .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(18.0))
                .color(p.badge_fg),
        );
    let time = text(ensure_latin_digits(&card.time_label))
        .font(
            TextStyle::new(18.0, 600.0)
                .family(NUMERIC_FAMILY)
                .lh(24.0)
                .features("'tnum' 1"),
        )
        .color(p.gold_soft);
    let header = logical_row(dir, [badge, col().grow(1.0), time])
        .w_full()
        .items_center();

    let mut body = align_start(col().w_full().grow(1.0).min_h(0.0).gap(4.0), dir).child(
        text(ensure_latin_digits(&card.title))
            .font(TextStyle::new(16.0, 700.0).family(UI_FAMILY).lh(25.0))
            .color(p.ivory)
            .wrap_anywhere()
            .max_lines(2),
    );
    if !card.note.is_empty() {
        body = body.child(
            text(ensure_latin_digits(&card.note))
                .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(19.0))
                .color(p.ivory_muted)
                .wrap_anywhere()
                .max_lines(3),
        );
    }

    col()
        .w_full()
        .h_full()
        .px(18.0)
        .py(11.0)
        .gap(5.0)
        .radius(18.0)
        .linear_gradient(
            135.0,
            [
                (0.0, p.hero_top.alpha(0.97)),
                (0.55, p.hero_mid.alpha(0.97)),
                (1.0, p.hero_bottom.alpha(0.97)),
            ],
        )
        .border(1.5, p.gold.alpha(0.75))
        .child(header)
        .child(body)
        .child(close)
}

fn popup_view(_s: &PopupState, _cx: &mut Cx<PopupState>) -> El {
    window_view(&POPUPS)
}

/// The window's content for the card on screen; tests give it their own queue.
fn window_view(popups: &'static Mutex<Popups>) -> El {
    let (id, card, look) = {
        let state = lock(popups);
        match (state.queue.current(), &state.look) {
            (Some((id, card)), Some(look)) => (id, card.clone(), look.clone()),
            _ => return col(),
        }
    };
    let close = close_button(&look.lang, look.palette).on_press(move |s: &mut PopupState| {
        close_card(popups, id, s.self_handle.get());
    });
    // The root has no fill, so the rounded corners stay transparent.
    col()
        .w_full()
        .h_full()
        .padding(4.0)
        .child(card_view(&card, &look.lang, look.palette, close))
}

/// The pop-up card drawn in the main window, for snapshot scenes (headless
/// runs draw no overlays): an ordinary reminder, then one with long texts.
pub(crate) fn preview_view(s: &State) -> El {
    let p = s.palette();
    let lang = s.lang();
    let samples = [
        ReminderCard {
            reminder_id: Uuid::nil(),
            title: "موعد الطبيب".into(),
            note: "خذ معك التحاليل والملف الطبي".into(),
            time_label: "16:30".into(),
            notified: false,
        },
        ReminderCard {
            reminder_id: Uuid::nil(),
            title: "اجتماع أولياء التلاميذ في متوسطة الشهيد يوم ١٥ ديسمبر لمناقشة نتائج \
                    الفصل الأول وبرنامج العطلة الشتوية وتوزيع الكشوف على الأولياء"
                .into(),
            note: "لا تنس إحضار دفتر المراسلة ووصل الاشتراك. القاعة رقم 12 في الطابق الثاني، \
                   والدخول من الباب الخلفي: \
                   https://example.org/a/very/long/unbroken/address/that-has-to-wrap-and-then-stop-after-three-lines. وفي حال تعذر \
                   الحضور يرجى إبلاغ الإدارة قبل يومين على الأقل."
                .into(),
            time_label: "09:00".into(),
            notified: false,
        },
    ];
    let mut page = col()
        .w_full()
        .h_full()
        .items_center()
        .padding(24.0)
        .gap(24.0)
        .gradient(p.bg_top, p.bg_bottom);
    for card in &samples {
        page = page.child(
            col()
                .size(POPUP_SIZE.0, POPUP_SIZE.1)
                .padding(4.0)
                .child(card_view(card, lang, p, close_button(lang, p))),
        );
    }
    page
}

/// Snapshot scene `reminder_popup`.
pub(crate) fn scene(s: &mut State) {
    s.preview_popup_scene = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn card(title: &str) -> ReminderCard {
        ReminderCard {
            reminder_id: Uuid::nil(),
            title: title.into(),
            note: String::new(),
            time_label: "09:00".into(),
            notified: false,
        }
    }

    fn title(queue: &Queue) -> Option<&str> {
        queue.current().map(|(_, c)| c.title.as_str())
    }

    #[test]
    fn cards_show_one_after_another_in_arrival_order() {
        let t0 = Instant::now();
        let mut queue = Queue::new();
        assert!(queue.is_idle());
        for name in ["a", "b", "c"] {
            queue.push(card(name), t0);
        }
        assert_eq!(title(&queue), Some("a"));

        queue.close(queue.current_id().unwrap(), t0);
        assert_eq!(title(&queue), Some("b"));
        queue.close(queue.current_id().unwrap(), t0 + SWAP_GUARD);
        assert_eq!(title(&queue), Some("c"));
        queue.close(queue.current_id().unwrap(), t0 + SWAP_GUARD * 2);
        assert!(queue.is_idle());
    }

    #[test]
    fn a_deleted_reminder_leaves_no_card_behind() {
        let t0 = Instant::now();
        let mut queue = Queue::new();
        let of = |n: u128, name: &str| ReminderCard {
            reminder_id: Uuid::from_u128(n),
            ..card(name)
        };
        for waiting in [of(1, "a"), of(2, "b"), of(1, "a again"), of(3, "c")] {
            queue.push(waiting, t0);
        }

        // Waiting cards go quietly; the one on screen stays where it is.
        queue.retain(|c| c.reminder_id != Uuid::from_u128(2), t0);
        assert_eq!(title(&queue), Some("a"));
        // The card on screen goes too, and the next one kept takes its place.
        queue.retain(|c| c.reminder_id != Uuid::from_u128(1), t0);
        assert_eq!(title(&queue), Some("c"));
        queue.retain(|_| false, t0);
        assert!(queue.is_idle());
    }

    #[test]
    fn a_card_closes_itself_after_twelve_seconds() {
        let t0 = Instant::now();
        let mut queue = Queue::new();
        queue.push(card("a"), t0);
        queue.expire(t0 + Duration::from_millis(11_999));
        assert_eq!(title(&queue), Some("a"));
        queue.expire(t0 + Duration::from_secs(12));
        assert!(queue.is_idle());
    }

    #[test]
    fn a_queued_card_gets_its_own_twelve_seconds() {
        let t0 = Instant::now();
        let at = |secs| t0 + Duration::from_secs(secs);
        let mut queue = Queue::new();
        queue.push(card("a"), t0);
        queue.push(card("b"), t0);
        queue.push(card("c"), t0);

        // A long gap still takes only one card at a time.
        queue.expire(at(60));
        assert_eq!(title(&queue), Some("b"));
        queue.expire(at(71));
        assert_eq!(title(&queue), Some("b"));
        queue.expire(at(72));
        assert_eq!(title(&queue), Some("c"));

        // After a Close, the old card's deadline means nothing.
        queue.push(card("d"), at(72));
        queue.close(queue.current_id().unwrap(), at(80));
        queue.expire(at(84));
        assert_eq!(title(&queue), Some("d"));
        queue.expire(at(92));
        assert!(queue.is_idle());
    }

    #[test]
    fn close_never_takes_the_following_card() {
        let t0 = Instant::now();
        let mut queue = Queue::new();
        queue.push(card("a"), t0);
        queue.push(card("b"), t0);
        let a = queue.current_id().unwrap();

        // "a" expires just before the press on it arrives.
        queue.expire(t0 + AUTO_CLOSE);
        queue.close(a, t0 + AUTO_CLOSE);
        assert_eq!(title(&queue), Some("b"));

        // Nor does a click that lands on the card that has just replaced it.
        let b = queue.current_id().unwrap();
        queue.close(b, t0 + AUTO_CLOSE + Duration::from_millis(150));
        assert_eq!(title(&queue), Some("b"));
        queue.close(b, t0 + AUTO_CLOSE + SWAP_GUARD);
        assert!(queue.is_idle());
    }

    #[test]
    fn draining_returns_every_card_in_order() {
        let t0 = Instant::now();
        let mut queue = Queue::new();
        queue.push(card("a"), t0);
        queue.push(card("b"), t0);
        assert_eq!(queue.drain(), vec![card("a"), card("b")]);
        assert!(queue.is_idle());
    }

    /// The live view and its button, without a window.
    #[test]
    fn the_close_button_moves_the_window_to_the_next_card() {
        // Not the app's queue: scheduler tests running alongside use that one.
        static TEST: Mutex<Popups> = Mutex::new(Popups {
            queue: Queue::new(),
            look: None,
        });
        fn view(_s: &PopupState, _cx: &mut Cx<PopupState>) -> El {
            window_view(&TEST)
        }
        {
            let mut state = lock(&TEST);
            state.look = Some(Look::resolve("ar", "night"));
            state.queue.push(card("first"), Instant::now());
            state.queue.push(card("second"), Instant::now());
        }
        let mut window = Runtime::new(PopupState::default(), view, POPUP_SIZE, Env::default());
        let mut click = || {
            window.update(|_, _| {});
            window.frame(0.016);
            let Some((x, y)) = window.find("popup/close") else {
                return false;
            };
            window.pointer_move(x, y);
            window.pointer_down(x, y);
            window.pointer_up(x, y);
            // The press is handled with the next frame, as in the event loop.
            window.frame(0.016);
            true
        };
        let shown = || lock(&TEST).queue.current().map(|(_, c)| c.title.clone());

        assert!(click());
        assert_eq!(shown().as_deref(), Some("second"));
        assert!(click(), "a double click");
        assert_eq!(shown().as_deref(), Some("second"));
        std::thread::sleep(SWAP_GUARD);
        assert!(click());
        assert_eq!(shown(), None);
        assert!(!click(), "no button without a card");
    }
}
