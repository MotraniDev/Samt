use std::sync::Arc;

use rune::AppHandle;
use rune::tray::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::i18n;

/// Procedurally render a crisp 24x24 straight-RGBA SAMT tray icon
/// (quiet-gold crescent on a deep-navy rounded disc).
fn samt_tray_icon() -> TrayIcon {
    const SIZE: u32 = 24;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = (SIZE as f32 - 1.0) * 0.5;
    let outer_r = 10.8_f32;
    let crescent_r = 6.2_f32;
    let cutout_dx = 2.6_f32;
    let cutout_dy = -1.4_f32;
    let cutout_r = 5.4_f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * SIZE + x) * 4) as usize;

            if dist <= outer_r {
                let in_moon = dist <= crescent_r;
                let cdx = dx - cutout_dx;
                let cdy = dy - cutout_dy;
                let in_cutout = (cdx * cdx + cdy * cdy).sqrt() <= cutout_r;

                let (r, g, b) = if in_moon && !in_cutout {
                    (0xE0, 0xC9, 0x89) // SamtGoldSoft
                } else if dist >= outer_r - 1.2 {
                    (0xC4, 0xA3, 0x5A) // SamtGold ring
                } else {
                    (0x0B, 0x1F, 0x33) // SamtNavy
                };
                pixels[idx] = r;
                pixels[idx + 1] = g;
                pixels[idx + 2] = b;
                pixels[idx + 3] = 0xFF;
            }
        }
    }

    TrayIcon::rgba(SIZE, SIZE, pixels)
}

pub fn build_menu(lang: &str, muted: bool, has_active_alert: bool) -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", i18n::t(lang, "tray.show")),
        TrayItem::action("adhkar", i18n::t(lang, "tray.adhkar")),
        TrayItem::action(
            "toggle_mute",
            if muted {
                i18n::t(lang, "tray.unmute")
            } else {
                i18n::t(lang, "tray.mute")
            },
        ),
        TrayItem::action("dismiss", i18n::t(lang, "tray.dismiss")).enabled(has_active_alert),
        TrayItem::action("overlay", i18n::t(lang, "tray.test_overlay")),
        TrayItem::Separator,
        TrayItem::action("quit", i18n::t(lang, "tray.quit")),
    ]
}

pub fn start<S: 'static>(
    app_handle: AppHandle<S>,
    lang: &str,
    on_open_adhkar: Arc<dyn Fn() + Send + Sync>,
    on_toggle_mute: Arc<dyn Fn() + Send + Sync>,
    on_dismiss: Arc<dyn Fn() + Send + Sync>,
    on_test_overlay: Arc<dyn Fn() + Send + Sync>,
    on_quit: Arc<dyn Fn() + Send + Sync>,
) -> Option<Arc<Tray>> {
    let spec = TraySpec::new("samt-linux", "سَمت / SAMT", samt_tray_icon())
        .tooltip("سَمت / SAMT")
        .menu(build_menu(lang, false, false));

    match Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => {
            if let Some(tok) = token {
                app_handle.activate(tok);
            } else {
                app_handle.open();
            }
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => app_handle.open(),
            "adhkar" => on_open_adhkar(),
            "toggle_mute" => on_toggle_mute(),
            "dismiss" => on_dismiss(),
            "overlay" => on_test_overlay(),
            "quit" => on_quit(),
            _ => {}
        },
        _ => {}
    }) {
        Ok(tray) => Some(Arc::new(tray)),
        Err(err) => {
            eprintln!("samt-linux: SNI tray unavailable ({err:?}); continuing without tray.");
            None
        }
    }
}
