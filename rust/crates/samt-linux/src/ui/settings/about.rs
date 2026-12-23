//! About card (Phase 1, task E).

use rune::{El, col};

use crate::state::{State, Tab};
use crate::theme::Palette;

pub(crate) fn about_card(_s: &State, _p: Palette) -> El {
    col()
}

/// Snapshot scene `about`.
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Settings;
}
