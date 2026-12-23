use rune::{El, TextStyle, text};

use crate::i18n;
use crate::rtl::{ensure_latin_digits, logical_row};
use crate::state::State;
use crate::theme::{Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card};
use crate::updates::{self, UpdateCheckState};

// Updates card (opt-outable notice only; never self-installs on Arch/Linux).
pub(crate) fn updates_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();

    let update_status_line = match &s.update_state {
        UpdateCheckState::Idle => format!("v{}", ensure_latin_digits(updates::CURRENT_VERSION)),
        UpdateCheckState::Checking => i18n::t(lang, "updates.checking").to_string(),
        UpdateCheckState::UpToDate { current, .. } => format!(
            "{} (v{})",
            i18n::t(lang, "updates.up_to_date"),
            ensure_latin_digits(current)
        ),
        UpdateCheckState::Available {
            current, available, ..
        } => format!(
            "{}: v{} → v{}",
            i18n::t(lang, "updates.available"),
            ensure_latin_digits(current),
            ensure_latin_digits(available)
        ),
        UpdateCheckState::Failed { message } => format!(
            "{}: {}",
            i18n::t(lang, "updates.failed"),
            ensure_latin_digits(message)
        ),
    };

    section_card(i18n::t(lang, "updates.title"), dir, p)
        .child(
            logical_row(
                dir,
                [
                    text(i18n::t(lang, "updates.auto_check"))
                        .font(TextStyle::new(13.0, 400.0).family(UI_FAMILY).lh(18.0))
                        .color(p.ivory),
                    pill_button(
                        "updates/auto",
                        i18n::t(
                            lang,
                            if s.settings.auto_check_updates {
                                "settings.on"
                            } else {
                                "settings.off"
                            },
                        ),
                        s.settings.auto_check_updates,
                        p,
                        |s: &mut State| {
                            s.mutate_settings(|cfg| {
                                cfg.auto_check_updates = !cfg.auto_check_updates
                            });
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            logical_row(
                dir,
                [
                    text(ensure_latin_digits(&update_status_line))
                        .font(TextStyle::new(12.0, 400.0).family(UI_FAMILY).lh(17.0))
                        .color(p.gold_soft),
                    pill_button(
                        "updates/check",
                        i18n::t(lang, "updates.check_now"),
                        false,
                        p,
                        |s: &mut State| {
                            if let (Some(ctrl), Some(app)) = (&s.controller, &s.app_handle) {
                                let app_cb = app.clone();
                                s.update_banner_dismissed = false;
                                ctrl.trigger_update_check(move |next_state| {
                                    app_cb.update(move |st, _tx| {
                                        st.update_state = next_state;
                                    });
                                });
                            }
                        },
                    ),
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        )
        .child(
            text(i18n::t(lang, "updates.package_hint"))
                .font(TextStyle::new(11.0, 400.0).family(UI_FAMILY).lh(16.0))
                .color(p.ivory_muted),
        )
}
