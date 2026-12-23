//! Silent pop-up for calendar reminders (Phase 2, task C).

use std::sync::{Arc, OnceLock};

use rune::{Align, Cx, El, OverlayHandle, OverlaySpec, ScreenEdge, col};

use crate::state::State;

pub const POPUP_SIZE: (f32, f32) = (400.0, 220.0);

/// The pop-up window's own state.
#[derive(Default)]
pub struct PopupState {
    /// Lets the window close itself.
    #[allow(dead_code)] // used by task C
    pub self_handle: Arc<OnceLock<OverlayHandle<PopupState>>>,
}

pub fn spec() -> OverlaySpec<PopupState> {
    OverlaySpec {
        name: "samt-reminder-popup",
        size: POPUP_SIZE,
        edge: ScreenEdge::Bottom,
        margin: 28.0,
        align: Align::End,
        inset: 28.0,
        interactive: true,
        view: popup_view,
    }
}

fn popup_view(_s: &PopupState, _cx: &mut Cx<PopupState>) -> El {
    col()
}

/// The pop-up card drawn in the main window, for snapshot scenes (headless
/// runs draw no overlays).
pub(crate) fn preview_view(_s: &State) -> El {
    col()
}

/// Snapshot scene `reminder_popup`.
pub(crate) fn scene(s: &mut State) {
    s.preview_popup_scene = true;
}
