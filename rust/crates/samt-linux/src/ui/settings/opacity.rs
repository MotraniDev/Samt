//! Window transparency control (Phase 3, task B).

use rune::{El, col};

use crate::state::State;
use crate::theme::Palette;

/// The transparency row inside the appearance card.
pub(crate) fn opacity_row(_s: &State, _p: Palette) -> El {
    col()
}
