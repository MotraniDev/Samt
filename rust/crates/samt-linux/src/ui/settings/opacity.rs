//! Window transparency control (Phase 3, task B).

use rune::El;

use crate::i18n;
use crate::state::State;
use crate::theme::Palette;
use crate::ui::widgets::small_stepper;
use crate::window_alpha;

/// One press of the stepper, in percent.
const STEP: i32 = 5;

/// The setting as the percentage the window really shows.
fn percent(setting: f64) -> i32 {
    (window_alpha(setting) * 100.0).round() as i32
}

/// The next multiple of [`STEP`] up or down, as the value to store.
fn step(setting: f64, up: bool) -> f64 {
    let now = percent(setting);
    let next = if up {
        now - now % STEP + STEP
    } else {
        (now + STEP - 1) / STEP * STEP - STEP
    };
    f64::from(percent(f64::from(next) / 100.0)) / 100.0
}

/// The transparency row inside the appearance card.
pub(crate) fn opacity_row(s: &State, p: Palette) -> El {
    small_stepper(
        "opacity",
        i18n::t(s.lang(), "opacity.title"),
        &format!("{}%", percent(s.settings.window_opacity)),
        s.dir(),
        p,
        |s: &mut State| {
            s.mutate_settings(|cfg| cfg.window_opacity = step(cfg.window_opacity, false));
        },
        |s: &mut State| {
            s.mutate_settings(|cfg| cfg.window_opacity = step(cfg.window_opacity, true));
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_stays_in_the_windows_range() {
        assert_eq!(window_alpha(1.0), 1.0);
        assert_eq!(window_alpha(0.8), 0.8);
        assert_eq!(window_alpha(0.0), 0.3);
        assert_eq!(window_alpha(-2.0), 0.3);
        assert_eq!(window_alpha(7.0), 1.0);
    }

    #[test]
    fn steps_of_five_stop_at_both_ends() {
        assert_eq!(step(1.0, false), 0.95);
        assert_eq!(step(0.95, true), 1.0);
        assert_eq!(step(1.0, true), 1.0);
        assert_eq!(step(0.35, false), 0.3);
        assert_eq!(step(0.3, false), 0.3);
    }

    #[test]
    fn a_value_between_steps_moves_to_the_nearest_step_that_way() {
        // The Windows slider stores any whole percent.
        assert_eq!(step(0.73, true), 0.75);
        assert_eq!(step(0.73, false), 0.70);
    }

    #[test]
    fn a_full_run_down_and_up_stays_on_whole_steps() {
        let mut value = 1.0;
        for expected in (30..100).rev().filter(|n| n % 5 == 0) {
            value = step(value, false);
            assert_eq!(percent(value), expected);
        }
        for expected in (35..=100).filter(|n| n % 5 == 0) {
            value = step(value, true);
            assert_eq!(percent(value), expected);
        }
    }
}
