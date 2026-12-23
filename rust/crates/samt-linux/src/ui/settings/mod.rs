//! The Settings page: one card per module, composed here in display order.

pub(crate) mod about;
pub(crate) mod adhkar;
pub(crate) mod alerts;
mod appearance;
pub(crate) mod calendar;
mod opacity;
mod sounds;
mod updates;

use rune::{El, col};

use crate::i18n;
use crate::rtl::logical_row;
use crate::state::State;
use crate::theme::Palette;
use crate::ui::widgets::danger_button;

use self::about::about_card;
use self::adhkar::adhkar_card;
use self::alerts::{before_card, start_card};
use self::appearance::appearance_card;
use self::calendar::calendar_card;
use self::sounds::sound_card;
use self::updates::updates_card;

pub(crate) fn settings_view(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    // Snapshot scene `about`: a default-size window would not reach the card.
    if s.preview_about {
        return col().w_full().padding(2.0).child(about_card(s, p));
    }
    // Snapshot scene `calendar_delivery`, for the same reason.
    if s.preview_delivery {
        return col().w_full().padding(2.0).child(calendar_card(s, p));
    }

    let start_card = start_card(s, p);
    let before_card = before_card(s, p);
    let adhkar_card = adhkar_card(s, p);
    let cal_cfg_card = calendar_card(s, p);
    let sound_card = sound_card(s, p);
    let updates_card = updates_card(s, p);
    let appearance_card = appearance_card(s, p);
    let about_card = about_card(s, p);

    let exit_row = logical_row(
        dir,
        [danger_button(
            "settings/exit",
            i18n::t(lang, "action.exit"),
            p,
            |s: &mut State| {
                if let Some(ctrl) = &s.controller {
                    ctrl.stop_audio();
                }
                if let Some(app) = &s.app_handle {
                    app.quit();
                }
            },
        )],
    )
    .w_full();

    col()
        .w_full()
        .gap(10.0)
        .padding(2.0)
        .child(start_card)
        .child(before_card)
        .child(adhkar_card)
        .child(cal_cfg_card)
        .child(sound_card)
        .child(updates_card)
        .child(appearance_card)
        .child(about_card)
        .child(exit_row)
}
