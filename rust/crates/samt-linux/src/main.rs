mod audio;
mod autostart;
mod cli;
mod i18n;
mod notify;
mod overlay;
mod places;
mod popup;
mod rtl;
mod scheduler;
mod sounds;
mod state;
mod theme;
mod tray;
mod ui;
mod updates;

use std::sync::{Arc, OnceLock};

use chrono::Utc;
use rune::{App as RuneApp, AppSpec, Cx, El, ScrollSpec, TextStyle, col, text};
use samt_core::alert_rules::disable_orphan_exceptions;
use samt_core::{AdhkarCollectionKind, SettingsJson, SettingsStore};
use samt_ipc::{IpcRequest, IpcResponse, IpcServer, send_request, socket_path};

use crate::audio::AudioController;
use crate::cli::handle_cli;
use crate::overlay::OverlayState;
use crate::rtl::{ensure_latin_digits, logical_row};
use crate::scheduler::RuntimeController;
use crate::state::{State, Tab};
use crate::theme::{Palette, SAMT_FONTS, UI_FAMILY, env_reduce_motion};
use crate::ui::header::header_view;
use crate::ui::locations::locations_view;
use crate::ui::scenes::{
    scene_adhan_now, scene_adhkar, scene_adhkar_reader, scene_adhkar_surah, scene_calendar,
    scene_english, scene_final_minutes, scene_locations, scene_omarchy, scene_overlay,
    scene_overlay_omarchy, scene_settings, scene_user_sound,
};
use crate::ui::settings::settings_view;
use crate::ui::today::today_view;
use crate::ui::widgets::pill_button;
use crate::ui::{adhkar_view, calendar_view};
use crate::updates::UpdateCheckState;

/// The window background's alpha for a `window_opacity` setting, in the Windows range.
fn window_alpha(setting: f64) -> f32 {
    setting.clamp(0.30, 1.0) as f32
}

/// The window's root background. Only this turns see-through; cards and text stay as they are.
fn window_fill(root: El, p: Palette, opacity: f64) -> El {
    let a = window_alpha(opacity);
    root.gradient(
        p.bg_top.alpha(p.bg_top.a * a),
        p.bg_bottom.alpha(p.bg_bottom.a * a),
    )
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    if env_reduce_motion() {
        cx.reduced_motion(true);
    }
    let p = s.palette();
    // Text fields take their caret and selection from this; Rune's own are white.
    cx.foreground(p.ivory);
    let dir = s.dir();
    let lang = s.lang();

    if s.preview_overlay_scene {
        return overlay::preview_view(s);
    }
    if s.preview_popup_scene {
        return popup::preview_view(s);
    }

    if s.wizard_step.is_some() {
        let root = col()
            .w_full()
            .h_full()
            .padding(18.0)
            .child(ui::wizard::view(s, p));
        return window_fill(root, p, s.settings.window_opacity);
    }

    let body = match s.tab {
        Tab::Today => {
            let mut today_col = col().w_full().gap(8.0);
            if !s.update_banner_dismissed
                && let UpdateCheckState::Available { available, .. } = &s.update_state
            {
                let msg = ensure_latin_digits(&format!(
                    "{}: v{} — {}",
                    i18n::t(lang, "updates.available"),
                    available,
                    i18n::t(lang, "updates.package_hint")
                ));
                today_col = today_col.child(
                    logical_row(
                        dir,
                        [
                            text(msg)
                                .font(TextStyle::new(11.5, 600.0).family(UI_FAMILY).lh(16.0))
                                .color(p.badge_fg)
                                .grow(1.0),
                            pill_button(
                                "today/update_dismiss",
                                i18n::t(lang, "updates.dismiss"),
                                false,
                                p,
                                |st: &mut State| st.update_banner_dismissed = true,
                            ),
                        ],
                    )
                    .w_full()
                    .px(12.0)
                    .py(7.0)
                    .radius(10.0)
                    .items_center()
                    .gap(8.0)
                    .fill(p.badge_bg)
                    .border(1.0, p.gold.alpha(0.5)),
                );
            }
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(today_col.child(today_view(s, p)))
        }
        Tab::Adhkar => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(adhkar_view::view(s, p)),
        Tab::Calendar => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(calendar_view::view(s, p)),
        Tab::Locations => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(locations_view(s, p)),
        Tab::Settings => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(settings_view(s, p)),
        Tab::Diagnostics => col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(ui::diagnostics::view(s, p)),
    };

    let root = col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .child(header_view(s, p, cx))
        .child(body);
    window_fill(root, p, s.settings.window_opacity)
}

fn init_placeholder() -> State {
    State::new(SettingsJson::create_default(), true, None, None, None)
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = handle_cli(&raw_args) {
        std::process::exit(code);
    }

    let is_headless = raw_args
        .iter()
        .any(|a| a == "--snap" || a == "--tree" || a == "--script");
    let start_background = raw_args
        .iter()
        .any(|a| a == "--background" || a == "--autostart");
    let no_tray = raw_args.iter().any(|a| a == "--no-tray");
    let rune_args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--background" && a != "--autostart" && a != "--no-tray")
        .collect();

    // Single-instance check: if a daemon is already listening, activate it and exit.
    if !is_headless
        && let Ok(resp) = send_request(&socket_path(), &IpcRequest::Activate)
        && resp.ok
    {
        return;
    }

    let store = SettingsStore::new(SettingsStore::default_path());
    // Asked before anything can write the file.
    let first_run = !is_headless && ui::wizard::shows_by_itself(store.path(), start_background);
    let initial_settings = if is_headless {
        let mut defaults = SettingsJson::create_default();
        // Snapshots can ask for any theme.
        if let Ok(theme) = std::env::var("SAMT_SNAP_THEME") {
            defaults.theme = theme;
        }
        defaults
    } else {
        let mut loaded = store.load_or_default();
        // What the alert cards show as off must not fire.
        loaded.notification_rules = disable_orphan_exceptions(loaded.notification_rules);
        loaded
    };

    let mut spec = AppSpec::new("سَمت / SAMT", (560.0, 820.0), init_placeholder, view);
    spec.min_size = Some((460.0, 680.0));
    spec.fonts = SAMT_FONTS;
    spec.families = ("Cairo", "ui-monospace");
    spec.scenes = &[
        ("omarchy", scene_omarchy),
        ("english", scene_english),
        ("adhkar", scene_adhkar),
        ("adhkar_reader", scene_adhkar_reader),
        ("adhkar_surah", scene_adhkar_surah),
        ("calendar", scene_calendar),
        ("locations", scene_locations),
        ("settings", scene_settings),
        ("overlay", scene_overlay),
        ("overlay_omarchy", scene_overlay_omarchy),
        ("final_minutes", scene_final_minutes),
        ("adhan_now", scene_adhan_now),
        ("user_sound", scene_user_sound),
        ("alerts", ui::settings::alerts::scene),
        ("location_edit", ui::locations::scene_edit),
        ("methods", ui::locations::scene_methods),
        ("ramadan", ui::today::scene_ramadan),
        ("overlay_muted", overlay::scene_muted),
        ("about", ui::settings::about::scene),
        ("place_search", ui::locations::scene_place_search),
        ("reminder_edit", ui::calendar_view::scene_reminder_edit),
        ("calendar_delivery", ui::settings::calendar::scene_delivery),
        ("reminder_popup", popup::scene),
        ("diagnostics", ui::diagnostics::scene),
        ("wizard_1", ui::wizard::scene_1),
        ("wizard_2", ui::wizard::scene_2),
        ("wizard_3", ui::wizard::scene_3),
        ("wizard_4", ui::wizard::scene_4),
    ];

    #[cfg(feature = "omarchy")]
    let app_spec = omarchy_rune::app(spec);
    #[cfg(not(feature = "omarchy"))]
    let app_spec = spec;

    // Wayland app_id / X11 WM_CLASS; matches StartupWMClass in packaging/linux/samt.desktop.
    rune::set_app_id("samt-linux");

    let mut app = RuneApp::new(app_spec)
        // Fixed when the window is created, so always on; `window_fill` sets how see-through.
        // Overlays have their own surfaces and are not affected.
        .window_options(rune::WindowOptions {
            transparent: true,
            ..Default::default()
        })
        .args(rune_args)
        .keep_running()
        .release_gpu_when_closed()
        .on_close(|s, _tx| {
            // Closing hides to SNI tray; full quit via tray Quit or Settings Exit button.
            // Closing the setup wizard also completes it, as on Windows.
            ui::wizard::finish(s);
        });

    if start_background && !is_headless {
        app = app.windowless();
    }

    let overlay_self = Arc::new(OnceLock::new());
    let dismiss_cb_slot: Arc<OnceLock<Arc<dyn Fn() + Send + Sync>>> = Arc::new(OnceLock::new());
    let mute_cb_slot: overlay::MuteCallback = Arc::new(OnceLock::new());
    let overlay_handle = app.overlay(
        overlay::spec(),
        OverlayState::sample(
            overlay_self.clone(),
            dismiss_cb_slot.clone(),
            mute_cb_slot.clone(),
        ),
    );
    let _ = overlay_self.set(overlay_handle.clone());

    let popup_self = Arc::new(OnceLock::new());
    let popup_handle = app.overlay(
        popup::spec(),
        popup::PopupState {
            self_handle: popup_self.clone(),
        },
    );
    let _ = popup_self.set(popup_handle.clone());

    if is_headless {
        let oh = overlay_handle.clone();
        app.init(move || State::new(initial_settings, true, None, Some(oh), None))
            .run();
        return;
    }

    let audio = AudioController::start();
    let controller = RuntimeController::new(
        initial_settings.clone(),
        audio,
        overlay_handle.clone(),
        popup_handle,
        store,
    );
    {
        let ctrl_dismiss = controller.clone();
        let _ = dismiss_cb_slot.set(Arc::new(move || ctrl_dismiss.dismiss_alert()));
        let ctrl_mute = controller.clone();
        let _ = mute_cb_slot.set(Arc::new(move || ctrl_mute.toggle_alert_mute()));
    }

    let app_handle = app.handle();

    let tray_handle = if no_tray {
        None
    } else {
        let app_adhkar = app_handle.clone();
        let ctrl_mute = controller.clone();
        let ctrl_dismiss = controller.clone();
        let ctrl_overlay = controller.clone();
        let ctrl_quit = controller.clone();
        let ui_sync_mute = app_handle.clone();
        let ui_sync_dismiss = app_handle.clone();
        let app_quit = app_handle.clone();
        tray::start(
            app_handle.clone(),
            &initial_settings.language,
            Arc::new(move || {
                app_adhkar.open();
                app_adhkar.update(|s, _tx| s.go_to(Tab::Adhkar));
            }),
            Arc::new(move || {
                let m = ctrl_mute.toggle_mute();
                ui_sync_mute.update(move |s, _tx| s.muted = m);
            }),
            Arc::new(move || {
                ctrl_dismiss.dismiss_alert();
                ui_sync_dismiss.update(|s, _tx| s.active_alert = None);
            }),
            Arc::new(move || ctrl_overlay.trigger_test_overlay()),
            Arc::new(move || {
                ctrl_quit.stop_audio();
                app_quit.quit();
            }),
        )
    };
    controller.attach_tray(tray_handle);

    {
        let app_open = app_handle.clone();
        controller.set_adhkar_opener(Arc::new(move |kind| {
            app_open.open();
            app_open.update(move |s, _tx| {
                s.go_to(Tab::Adhkar);
                s.adhkar.open_collection(kind);
            });
            app_open.focus();
        }));
    }

    // Local Unix IPC server for single-instance activation and Omarchy bar widget.
    let _ipc_server = {
        let ctrl_ipc = controller.clone();
        let app_ipc = app_handle.clone();
        IpcServer::bind(socket_path(), move |req| match req {
            IpcRequest::Activate => {
                app_ipc.open();
                IpcResponse::ok()
            }
            IpcRequest::Status => {
                IpcResponse::with_status(ctrl_ipc.status_snapshot(Utc::now(), true))
            }
            IpcRequest::DismissAlert => {
                ctrl_ipc.dismiss_alert();
                app_ipc.update(|s, _tx| s.active_alert = None);
                IpcResponse::ok()
            }
            IpcRequest::ToggleMute => {
                let m = ctrl_ipc.toggle_mute();
                app_ipc.update(move |s, _tx| s.muted = m);
                IpcResponse::with_muted(m)
            }
            IpcRequest::SetMute { muted } => {
                let m = ctrl_ipc.set_muted(muted);
                app_ipc.update(move |s, _tx| s.muted = m);
                IpcResponse::with_muted(m)
            }
            IpcRequest::TestOverlay => {
                ctrl_ipc.trigger_test_overlay();
                IpcResponse::ok()
            }
            IpcRequest::OpenAdhkar { kind } => {
                app_ipc.open();
                let parsed = kind.as_deref().and_then(AdhkarCollectionKind::parse_slug);
                app_ipc.update(move |s, _tx| {
                    s.go_to(Tab::Adhkar);
                    if let Some(k) = parsed {
                        s.adhkar.open_collection(k);
                    }
                });
                IpcResponse::ok()
            }
            IpcRequest::OpenCalendar => {
                app_ipc.open();
                app_ipc.update(|s, _tx| s.go_to(Tab::Calendar));
                IpcResponse::ok()
            }
            IpcRequest::Quit => {
                ctrl_ipc.stop_audio();
                app_ipc.quit();
                IpcResponse::ok()
            }
        })
        .map_err(|err| eprintln!("samt-linux: IPC server failed ({err})"))
        .ok()
    };

    // Opt-outable startup update check (notice only; never self-installs).
    if initial_settings.auto_check_updates {
        let ctrl_upd = controller.clone();
        let app_upd = app_handle.clone();
        let _ = std::thread::Builder::new()
            .name("samt-startup-update".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                ctrl_upd.trigger_update_check(move |next_state| {
                    app_upd.update(move |s, _tx| s.update_state = next_state);
                });
            });
    }

    // Start 1-second background scheduler; updates Rune UI only while visible.
    {
        let ui_tick = app_handle.clone();
        controller.spawn_scheduler(move |muted, active_alert, update_state| {
            if ui_tick.is_visible() {
                ui_tick.update(move |s, _tx| {
                    if !s.fixed_clock {
                        s.now_utc = Utc::now();
                    }
                    s.muted = muted;
                    s.active_alert = active_alert;
                    if matches!(
                        update_state,
                        UpdateCheckState::Available { .. } | UpdateCheckState::UpToDate { .. }
                    ) || matches!(s.update_state, UpdateCheckState::Idle)
                    {
                        s.update_state = update_state;
                    }
                });
            }
        });
    }

    let ctrl_init = controller.clone();
    let ah_init = app_handle.clone();
    let oh_init = overlay_handle.clone();
    app.init(move || {
        let mut state = State::new(
            initial_settings,
            false,
            Some(ctrl_init),
            Some(oh_init),
            Some(ah_init),
        );
        if first_run {
            ui::wizard::start(&mut state);
        }
        state
    })
    .run();
}
