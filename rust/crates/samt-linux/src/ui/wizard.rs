//! First-run setup wizard (Phase 3, task D). Drawn instead of the tabs while
//! `State::wizard_step` is set.

use rune::{El, col};

use crate::state::State;
use crate::theme::Palette;

pub(crate) fn view(_s: &State, _p: Palette) -> El {
    col()
}

/// Snapshot scene `wizard_1`.
pub(crate) fn scene_1(s: &mut State) {
    s.wizard_step = Some(1);
}

/// Snapshot scene `wizard_2`.
pub(crate) fn scene_2(s: &mut State) {
    s.wizard_step = Some(2);
}

/// Snapshot scene `wizard_3`.
pub(crate) fn scene_3(s: &mut State) {
    s.wizard_step = Some(3);
}

/// Snapshot scene `wizard_4`.
pub(crate) fn scene_4(s: &mut State) {
    s.wizard_step = Some(4);
}
