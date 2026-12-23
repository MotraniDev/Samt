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
    /// The alert has a sound playing, so there is something to mute.
    pub has_sound: bool,
    /// That sound is silent, by this overlay or by the global Mute.
    pub muted: bool,
    /// Global Mute is on, which the overlay can't undo.
    pub mute_locked: bool,
    /// Toggles the current alert's sound and returns the new muted state.
    pub mute_cb: MuteCallback,
}

/// What the overlay needs to know about the alert's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertSound {
    pub playing: bool,
    pub muted: bool,
    /// Global Mute is on.
    pub locked: bool,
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
            has_sound: false,
            muted: false,
            mute_locked: false,
            mute_cb,
        }
    }

    /// Returns whether anything the view reads changed.
    pub fn set_sound(&mut self, sound: AlertSound) -> bool {
        let next = (sound.playing, sound.muted, sound.locked);
        let changed = (self.has_sound, self.muted, self.mute_locked) != next;
        (self.has_sound, self.muted, self.mute_locked) = next;
        changed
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
    dir: Direction,
    p: Palette,
    actions: Vec<El>,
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

    let title_block = align_start(col().gap(2.0).shrink(), dir)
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
                .color(p.ivory)
                .truncate(),
        )
        .child(
            text(subtitle)
                .font(TextStyle::new(12.5, 400.0).family(UI_FAMILY).lh(18.0))
                .color(p.ivory_muted)
                .truncate(),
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
        .child(logical_row(dir, actions).gap(8.0));

    logical_row(dir, [title_block, time_block])
        .w_full()
        .h_full()
        .px(22.0)
        .py(18.0)
        .radius(18.0)
        .items_center()
        .justify_between()
        .gap(12.0)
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

fn action_button(label: &'static str, p: Palette) -> El {
    row()
        .px(12.0)
        .py(6.0)
        .radius(10.0)
        .fill(p.surface_active)
        .border(1.0, p.gold.alpha(0.55))
        .label(label)
        .child(
            text(label)
                .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                .color(p.ivory),
        )
}

/// Mute or Unmute for this alert; dimmed and inert while the global Mute is on.
fn sound_button(lang: &str, muted: bool, locked: bool, p: Palette) -> El {
    // The global Mute can't be undone from here, so the inert button names the
    // state, with the word of the header badge, and offers no action.
    let key = match (locked, muted) {
        (true, _) => "action.muted_badge",
        (false, true) => "overlay.unmute",
        (false, false) => "overlay.mute",
    };
    let button = action_button(i18n::t(lang, key), p)
        .key("overlay/mute")
        .role("button");
    if locked {
        button.disabled(true).opacity(0.45)
    } else {
        button.focusable(true)
    }
}

fn overlay_view(s: &OverlayState, _cx: &mut Cx<OverlayState>) -> El {
    let p = s.palette;
    let badge_text = if s.is_before {
        i18n::t(&s.lang, "overlay.badge_before")
    } else {
        i18n::t(&s.lang, "overlay.badge_start")
    };

    let mut actions = Vec::new();
    if s.has_sound {
        let mut mute_btn = sound_button(&s.lang, s.muted, s.mute_locked, p);
        if !s.mute_locked {
            mute_btn = mute_btn.on_press(|s: &mut OverlayState| {
                if let Some(cb) = s.mute_cb.get() {
                    s.muted = cb();
                }
            });
        }
        actions.push(mute_btn);
    }
    actions.push(
        action_button(i18n::t(&s.lang, "action.dismiss"), p)
            .key("overlay/dismiss")
            .role("button")
            .focusable(true)
            .on_press(|s: &mut OverlayState| {
                if let Some(cb) = s.dismiss_cb.get() {
                    cb();
                }
                if let Some(handle) = s.self_handle.get() {
                    handle.hide();
                }
            }),
    );

    // Root container has no fill so rounded corners stay transparent on Wayland layer-shell.
    col().w_full().h_full().padding(4.0).child(overlay_card(
        badge_text,
        &s.prayer_title,
        &s.subtitle,
        &s.time_label,
        s.dir,
        p,
        actions,
    ))
}

/// The overlay card drawn in the main window, for snapshot scenes (headless
/// runs draw no overlays).
pub(crate) fn preview_view(s: &State) -> El {
    let p = s.palette();
    let dir = s.dir();
    let lang = s.lang();

    let actions = vec![
        sound_button(lang, s.preview_overlay_muted || s.muted, s.muted, p),
        action_button(i18n::t(lang, "action.dismiss"), p),
    ];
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
                    dir,
                    p,
                    actions,
                )),
        )
}

/// Snapshot scene `overlay_muted` (task D).
pub(crate) fn scene_muted(s: &mut State) {
    s.preview_overlay_scene = true;
    s.preview_overlay_muted = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_state_reports_only_real_changes() {
        let mut ov = OverlayState::sample(Arc::default(), Arc::default(), Arc::default());
        let sound = AlertSound {
            playing: true,
            muted: false,
            locked: false,
        };
        assert!(ov.set_sound(sound));
        assert!(!ov.set_sound(sound));
        assert!(ov.has_sound && !ov.muted && !ov.mute_locked);

        assert!(ov.set_sound(AlertSound {
            muted: true,
            locked: true,
            ..sound
        }));
        assert!(ov.muted && ov.mute_locked);
    }
}
