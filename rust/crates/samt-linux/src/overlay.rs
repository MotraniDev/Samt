use std::sync::{Arc, OnceLock};

use rune::{Align, Cx, El, OverlayHandle, OverlaySpec, ScreenEdge, TextStyle, col, row, text};

use samt_core::PrayerEvent;

use crate::i18n;
use crate::rtl::{Direction, align_start, ensure_latin_digits, logical_row};
use crate::state::State;
use crate::theme::{DISPLAY_FAMILY, NUMERIC_FAMILY, Palette, UI_FAMILY, night_mosque_palette};

pub const OVERLAY_SIZE: (f32, f32) = (448.0, 152.0);

pub struct OverlayState {
    pub prayer_title: String,
    pub subtitle: String,
    pub time_label: String,
    pub is_before: bool,
    pub lang: String,
    pub dir: Direction,
    pub palette: Palette,
    pub self_handle: Arc<OnceLock<OverlayHandle<OverlayState>>>,
    pub dismiss_cb: Arc<OnceLock<Arc<dyn Fn() + Send + Sync>>>,
    /// This alert's sound is muted (the global Mute is separate).
    #[allow(dead_code)] // drawn by task D
    pub muted: bool,
    /// Toggles the current alert's sound and returns the new muted state.
    #[allow(dead_code)] // pressed by task D
    pub mute_cb: MuteCallback,
}

pub type MuteCallback = Arc<OnceLock<Arc<dyn Fn() -> bool + Send + Sync>>>;

impl OverlayState {
    pub fn sample(
        self_handle: Arc<OnceLock<OverlayHandle<OverlayState>>>,
        dismiss_cb: Arc<OnceLock<Arc<dyn Fn() + Send + Sync>>>,
        mute_cb: MuteCallback,
    ) -> Self {
        Self {
            prayer_title: "صلاة العصر".into(),
            subtitle: "القنادسة / Kennadsa".into(),
            time_label: "15:42".into(),
            is_before: false,
            lang: "ar".into(),
            dir: Direction::Rtl,
            palette: night_mosque_palette(),
            self_handle,
            dismiss_cb,
            muted: false,
            mute_cb,
        }
    }
}

pub fn spec() -> OverlaySpec<OverlayState> {
    OverlaySpec {
        name: "samt-adhan-overlay",
        size: OVERLAY_SIZE,
        edge: ScreenEdge::Bottom,
        margin: 28.0,
        align: Align::Center,
        inset: 0.0,
        interactive: true,
        view: overlay_view,
    }
}

/// Reusable Adhan overlay card view (used both by the live Wayland layer-shell
/// overlay and by the headless `--scene overlay` snapshot).
#[allow(clippy::too_many_arguments)]
pub fn overlay_card(
    badge_text: &str,
    prayer_title: &str,
    subtitle: &str,
    time_latin: &str,
    dismiss_label: &str,
    dir: Direction,
    p: Palette,
    dismiss_btn: El,
) -> El {
    let time_clean = ensure_latin_digits(time_latin);
    let badge = row()
        .px(12.0)
        .py(4.0)
        .radius(999.0)
        .fill(p.badge_bg)
        .border(1.0, p.gold.alpha(0.5))
        .child(
            text(badge_text)
                .font(TextStyle::new(12.0, 600.0).family(UI_FAMILY).lh(18.0))
                .color(p.badge_fg),
        );

    let title_block = align_start(col().gap(2.0), dir)
        .child(badge)
        .child(
            text(prayer_title)
                .font(
                    TextStyle::new(if dir.is_rtl() { 26.0 } else { 22.0 }, 700.0)
                        .family(if dir.is_rtl() {
                            DISPLAY_FAMILY
                        } else {
                            UI_FAMILY
                        })
                        .lh(34.0),
                )
                .color(p.ivory),
        )
        .child(
            text(subtitle)
                .font(TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(18.0))
                .color(p.ivory_muted),
        );

    let time_block = col()
        .items_center()
        .gap(8.0)
        .child(
            text(time_clean)
                .font(
                    TextStyle::new(29.0, 600.0)
                        .family(NUMERIC_FAMILY)
                        .lh(36.0)
                        .features("'tnum' 1"),
                )
                .color(p.gold_soft),
        )
        .child(dismiss_btn.label(dismiss_label));

    logical_row(dir, [title_block, time_block])
        .w_full()
        .h_full()
        .px(22.0)
        .py(18.0)
        .radius(18.0)
        .items_center()
        .justify_between()
        .linear_gradient(
            135.0,
            [
                (0.0, p.hero_top.alpha(0.95)),
                (0.55, p.hero_mid.alpha(0.95)),
                (1.0, p.hero_bottom.alpha(0.95)),
            ],
        )
        .border(1.5, p.gold.alpha(0.75))
}

fn overlay_view(s: &OverlayState, _cx: &mut Cx<OverlayState>) -> El {
    let p = s.palette;
    let badge_text = if s.is_before {
        i18n::t(&s.lang, "overlay.badge_before")
    } else {
        i18n::t(&s.lang, "overlay.badge_start")
    };
    let dismiss_label = i18n::t(&s.lang, "action.dismiss");

    let dismiss_btn = row()
        .key("overlay/dismiss")
        .role("button")
        .focusable(true)
        .px(14.0)
        .py(6.0)
        .radius(10.0)
        .fill(p.surface_active)
        .border(1.0, p.gold.alpha(0.55))
        .on_press(|s: &mut OverlayState| {
            if let Some(cb) = s.dismiss_cb.get() {
                cb();
            }
            if let Some(handle) = s.self_handle.get() {
                handle.hide();
            }
        })
        .child(
            text(dismiss_label)
                .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                .color(p.ivory),
        );

    // Root container has no fill so rounded corners stay transparent on Wayland layer-shell.
    col().w_full().h_full().padding(4.0).child(overlay_card(
        badge_text,
        &s.prayer_title,
        &s.subtitle,
        &s.time_label,
        dismiss_label,
        s.dir,
        p,
        dismiss_btn,
    ))
}

/// The overlay card drawn in the main window, for snapshot scenes (headless
/// runs draw no overlays).
pub(crate) fn preview_view(s: &State) -> El {
    let p = s.palette();
    let dir = s.dir();
    let lang = s.lang();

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
    col()
        .w_full()
        .h_full()
        .center()
        .padding(24.0)
        .gradient(p.bg_top, p.bg_bottom)
        .child(
            col()
                .size(OVERLAY_SIZE.0, OVERLAY_SIZE.1)
                .child(overlay_card(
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
        )
}

/// Snapshot scene `overlay_muted` (task D).
pub(crate) fn scene_muted(s: &mut State) {
    s.preview_overlay_scene = true;
    s.preview_overlay_muted = true;
}
