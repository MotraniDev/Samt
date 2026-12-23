//! About card (Phase 1, task E).

use std::sync::{Arc, OnceLock};

use rune::{Color, El, ImageCache, Pixels, TextStyle, col, text};

use crate::autostart::{self, AutostartState, UnitStatus, UserSystemd};
use crate::i18n;
use crate::rtl::{align_start, ensure_latin_digits, logical_row};
use crate::state::{State, Tab};
use crate::theme::{DISPLAY_FAMILY, Palette, UI_FAMILY};
use crate::ui::widgets::{pill_button, section_card};
use crate::ui::wizard;
use crate::updates;

const GITHUB_URL: &str = "https://github.com/MotraniDev/Samt";
const LOGO_DARK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../src/Samt.App/Assets/Publisher/motrani-logo-dark.png"
));
const LOGO_LIGHT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../src/Samt.App/Assets/Publisher/motrani-logo-light.jpg"
));

pub(crate) fn about_card(s: &State, p: Palette) -> El {
    let dir = s.dir();
    let lang = s.lang();
    let line = |content: String, size: f32, color: Color| {
        text(ensure_latin_digits(&content))
            .font(TextStyle::new(size, 400.0).family(UI_FAMILY).lh(size + 5.0))
            .color(color)
    };

    let details = align_start(col().gap(2.0), dir)
        .child(
            text("سَمت / SAMT")
                .font(TextStyle::new(22.0, 700.0).family(DISPLAY_FAMILY).lh(36.0))
                .color(p.gold_soft),
        )
        .child(line(
            format!("{}: MotraniSoft", i18n::t(lang, "about.publisher")),
            13.0,
            p.ivory,
        ))
        .child(line(
            format!(
                "{}: {}",
                i18n::t(lang, "about.version"),
                updates::CURRENT_VERSION
            ),
            12.0,
            p.ivory_muted,
        ));
    let mut brand = Vec::new();
    if let Some(logo) = publisher_logo(is_light(p.surface)) {
        brand.push(col().w(96.0).h(96.0).radius(10.0).pixels(&logo));
    }
    brand.push(details);

    let on = s.autostart.is_on();
    let mut switch = pill_button(
        "about/autostart",
        i18n::t(lang, if on { "settings.on" } else { "settings.off" }),
        on,
        p,
        toggle_autostart,
    )
    .role("switch")
    .label(i18n::t(lang, "about.autostart"))
    .checked(on);
    if !s.autostart.can_toggle() {
        switch = switch.disabled(true).opacity(0.45);
    }

    let mut card = section_card(i18n::t(lang, "about.title"), dir, p)
        .child(logical_row(dir, brand).gap(14.0).items_center())
        .child(
            logical_row(
                dir,
                [
                    line(i18n::t(lang, "about.autostart").to_string(), 13.0, p.ivory),
                    switch,
                ],
            )
            .w_full()
            .items_center()
            .justify_between(),
        );
    if let Some(key) = s.autostart.hint_key() {
        let color = if s.autostart.failed {
            p.danger
        } else {
            p.ivory_muted
        };
        card = card.child(line(i18n::t(lang, key).to_string(), 12.0, color).wrap());
    }

    card = card.child(logical_row(
        dir,
        [pill_button(
            "about/setup",
            i18n::t(lang, "wizard.run_again"),
            false,
            p,
            wizard::start,
        )],
    ));

    let github = pill_button(
        "about/github",
        i18n::t(lang, "about.github"),
        false,
        p,
        |_: &mut State| {},
    )
    .on_press_tx(|_: &mut State, tx| {
        if let Err(err) = tx.open_url(GITHUB_URL) {
            eprintln!("samt-linux: could not open {GITHUB_URL} ({err})");
        }
    });
    card.child(line(
        i18n::t(lang, "about.community").to_string(),
        12.0,
        p.ivory_muted,
    ))
    .child(logical_row(dir, [github]))
}

/// Runs `systemctl` on a thread, since it reloads systemd. Does nothing
/// without a live app, so headless scripts cannot change the real service.
fn toggle_autostart(s: &mut State) {
    let Some(app) = s.app_handle.clone() else {
        return;
    };
    if !s.autostart.can_toggle() {
        return;
    }
    let on = !s.autostart.is_on();
    s.autostart.busy = true;
    s.autostart.failed = false;
    let spawned = std::thread::Builder::new()
        .name("samt-autostart".into())
        .spawn(move || {
            let next = autostart::set_enabled(&UserSystemd, on);
            app.update(move |s, _tx| finish_toggle(s, on, next));
        });
    if let Err(err) = spawned {
        eprintln!("samt-linux: could not change autostart ({err})");
        s.autostart.busy = false;
        s.autostart.failed = true;
    }
}

/// Shows what systemd now says, and stores the choice if it took effect.
fn finish_toggle(s: &mut State, on: bool, next: AutostartState) {
    let failed = next.failed;
    s.autostart = next;
    if !failed {
        s.mutate_settings(|cfg| cfg.auto_start_enabled = on);
    }
}

fn is_light(c: Color) -> bool {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b > 0.4
}

/// The publisher logo for a dark or light surface, decoded once. `None` leaves
/// the card with text only.
fn publisher_logo(light: bool) -> Option<Pixels> {
    static DARK: OnceLock<Option<Pixels>> = OnceLock::new();
    static LIGHT: OnceLock<Option<Pixels>> = OnceLock::new();
    let (slot, bytes) = if light {
        (&LIGHT, LOGO_LIGHT)
    } else {
        (&DARK, LOGO_DARK)
    };
    slot.get_or_init(|| {
        let image = ImageCache::new(Arc::new(|| {})).load(bytes);
        // Waiting keeps snapshots complete; it takes milliseconds, once.
        if let Err(err) = image.wait() {
            eprintln!("samt-linux: could not read the publisher logo ({err})");
            return None;
        }
        Some(image.pixels().clone())
    })
    .clone()
}

/// Snapshot scene `about`.
pub(crate) fn scene(s: &mut State) {
    s.tab = Tab::Settings;
    s.preview_about = true;
    s.autostart.status = UnitStatus::Enabled;
}

#[cfg(test)]
mod tests {
    use samt_core::SettingsJson;

    use super::*;

    fn headless() -> State {
        State::new(SettingsJson::create_default(), true, None, None, None)
    }

    fn answer(status: UnitStatus, failed: bool) -> AutostartState {
        AutostartState {
            status,
            failed,
            ..Default::default()
        }
    }

    #[test]
    fn a_successful_change_is_stored() {
        let mut s = headless();
        assert!(s.settings.auto_start_enabled);
        finish_toggle(&mut s, false, answer(UnitStatus::Disabled, false));
        assert!(!s.settings.auto_start_enabled);
        assert_eq!(s.autostart.status, UnitStatus::Disabled);
    }

    #[test]
    fn a_failed_change_is_not_stored() {
        let mut s = headless();
        finish_toggle(&mut s, false, answer(UnitStatus::Enabled, true));
        assert!(s.settings.auto_start_enabled);
        assert!(s.autostart.failed);
    }

    #[test]
    fn without_a_live_app_the_switch_changes_nothing() {
        let mut s = headless();
        scene(&mut s);
        toggle_autostart(&mut s);
        assert!(s.autostart.is_on() && !s.autostart.busy);
    }

    #[test]
    fn both_logos_decode() {
        assert!(publisher_logo(false).is_some());
        assert!(publisher_logo(true).is_some());
    }
}
