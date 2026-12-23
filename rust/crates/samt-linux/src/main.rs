mod audio;
mod cli;
mod i18n;
mod notify;
mod overlay;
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
use rune::{App as RuneApp, AppSpec, Cx, El, ScrollSpec, TextStyle, col, row, text};
use samt_core::{AdhkarCollectionKind, PrayerEvent, SettingsJson, SettingsStore};
use samt_ipc::{IpcRequest, IpcResponse, IpcServer, send_request, socket_path};

use crate::audio::AudioController;
use crate::cli::handle_cli;
use crate::overlay::OverlayState;
use crate::rtl::{ensure_latin_digits, logical_row};
use crate::scheduler::RuntimeController;
use crate::state::{State, Tab};
use crate::theme::{SAMT_FONTS, UI_FAMILY, env_reduce_motion};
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

fn view(s: &State, cx: &mut Cx<State>) -> El {
    if env_reduce_motion() {
        cx.reduced_motion(true);
    }
    let p = s.palette();
    let dir = s.dir();
    let lang = s.lang();

    if s.preview_overlay_scene {
        let dismiss_label = i18n::t(lang, "action.dismiss");
        let dismiss_btn = row()
            .px(14.0)
            .py(6.0)
            .radius(10.0)
            .fill(p.surface_active)
            .border(1.0, p.gold.alpha(0.55))
            .child(
                text(dismiss_label)
                    .font(TextStyle::new(13.0, 600.0).family(UI_FAMILY).lh(18.0))
                    .color(p.ivory),
            );
        return col()
            .w_full()
            .h_full()
            .center()
            .padding(24.0)
            .gradient(p.bg_top, p.bg_bottom)
            .child(
                col()
                    .size(overlay::OVERLAY_SIZE.0, overlay::OVERLAY_SIZE.1)
                    .child(overlay::overlay_card(
                        i18n::t(lang, "overlay.badge_start"),
                        i18n::prayer_name(lang, PrayerEvent::Asr),
                        &s.settings
                            .get_active_location()
                            .map(|l| l.display_name.clone())
                            .unwrap_or_default(),
                        "15:42",
                        dismiss_label,
                        dir,
                        p,
                        dismiss_btn,
                    )),
            );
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
    };

    col()
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(12.0)
        .gradient(p.bg_top, p.bg_bottom)
        .child(header_view(s, p))
        .child(body)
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
    let initial_settings = if is_headless {
        SettingsJson::create_default()
    } else {
        store.load_or_default()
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
    ];

    #[cfg(feature = "omarchy")]
    let app_spec = omarchy_rune::app(spec);
    #[cfg(not(feature = "omarchy"))]
    let app_spec = spec;

    // Wayland app_id / X11 WM_CLASS; matches StartupWMClass in packaging/linux/samt.desktop.
    rune::set_app_id("samt-linux");

    let mut app = RuneApp::new(app_spec)
        .args(rune_args)
        .keep_running()
        .release_gpu_when_closed()
        .on_close(|_s, _tx| {
            // Closing hides to SNI tray; full quit via tray Quit or Settings Exit button.
        });

    if start_background && !is_headless {
        app = app.windowless();
    }

    let overlay_self = Arc::new(OnceLock::new());
    let dismiss_cb_slot: Arc<OnceLock<Arc<dyn Fn() + Send + Sync>>> = Arc::new(OnceLock::new());
    let overlay_handle = app.overlay(
        overlay::spec(),
        OverlayState::sample(overlay_self.clone(), dismiss_cb_slot.clone()),
    );
    let _ = overlay_self.set(overlay_handle.clone());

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
        store,
    );
    {
        let ctrl_dismiss = controller.clone();
        let _ = dismiss_cb_slot.set(Arc::new(move || ctrl_dismiss.dismiss_alert()));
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
                app_adhkar.update(|s, _tx| s.tab = Tab::Adhkar);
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
                s.tab = Tab::Adhkar;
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
                    s.tab = Tab::Adhkar;
                    if let Some(k) = parsed {
                        s.adhkar.open_collection(k);
                    }
                });
                IpcResponse::ok()
            }
            IpcRequest::OpenCalendar => {
                app_ipc.open();
                app_ipc.update(|s, _tx| s.tab = Tab::Calendar);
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
        State::new(
            initial_settings,
            false,
            Some(ctrl_init),
            Some(oh_init),
            Some(ah_init),
        )
    })
    .run();
}
