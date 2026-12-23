//! Diagnostics page (Phase 3, task C).

use rune::{El, col};

use crate::state::{State, Tab};
use crate::theme::Palette;

pub(crate) fn view(_s: &State, _p: Palette) -> El {
    col()
}

/// Snapshot scene `diagnostics`.
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Diagnostics;
}
