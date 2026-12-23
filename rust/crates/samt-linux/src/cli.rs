//! Command-line subcommands, sent to the running daemon over IPC.

use chrono::Utc;
use samt_core::SettingsStore;
use samt_ipc::{IpcRequest, IpcResponse, build_status_snapshot, send_request, socket_path};

use crate::updates::{self, UpdateCheckState};

/// Handle CLI subcommands (`--help`, `--version`, `status [--json]`, `activate`, `toggle-mute`, `dismiss-alert`, `test-overlay`, `open-adhkar`, `open-calendar`, `check-updates`, `quit`).
/// Returns `Some(exit_code)` when handled without starting the GUI.
pub(crate) fn handle_cli(args: &[String]) -> Option<i32> {
    let cmd = args.first()?.as_str();
    let sock = socket_path();
    match cmd {
        "-h" | "--help" | "help" => {
            println!(
                "samt-linux {ver} — Offline prayer times, countdown, and adhan alerts\n\
                 \n\
                 Usage:\n\
                 \x20 samt-linux [OPTIONS]\n\
                 \x20 samt-linux <COMMAND>\n\
                 \n\
                 Options:\n\
                 \x20 --background, --autostart   Start windowless in the SNI tray\n\
                 \x20 --no-tray                   Disable SNI tray registration\n\
                 \x20 -h, --help                  Print this help message\n\
                 \x20 -V, --version               Print version information\n\
                 \n\
                 Commands:\n\
                 \x20 status [--json]             Print current prayer schedule snapshot as JSON\n\
                 \x20 activate                    Show/focus the running SAMT window\n\
                 \x20 open-adhkar [SLUG]          Open the Adhkar library or reader\n\
                 \x20 open-calendar               Open the Hijri calendar page\n\
                 \x20 check-updates               Check GitHub Releases manifest (notice only)\n\
                 \x20 toggle-mute                 Toggle adhan/alert mute state\n\
                 \x20 dismiss-alert               Hide active overlay and stop audio playback\n\
                 \x20 test-overlay                Trigger a test prayer-start overlay\n\
                 \x20 quit                        Stop audio and quit the running daemon",
                ver = env!("CARGO_PKG_VERSION")
            );
            Some(0)
        }
        "-V" | "--version" | "version" => {
            println!("samt-linux {}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        "status" => {
            let resp = send_request(&sock, &IpcRequest::Status).ok();
            let snapshot = if let Some(IpcResponse {
                status: Some(snap), ..
            }) = resp
            {
                snap
            } else {
                let store = SettingsStore::new(SettingsStore::default_path());
                let settings = store.load_or_default();
                build_status_snapshot(&settings, Utc::now(), false, None, false)
            };
            println!("{}", serde_json::to_string_pretty(&snapshot).unwrap());
            Some(0)
        }
        "activate" => send_cli_cmd(&sock, IpcRequest::Activate),
        "open-adhkar" => send_cli_cmd(
            &sock,
            IpcRequest::OpenAdhkar {
                kind: args.get(1).cloned(),
            },
        ),
        "open-calendar" => send_cli_cmd(&sock, IpcRequest::OpenCalendar),
        "check-updates" => {
            let state = updates::check_default_updates();
            println!("{}", serde_json::to_string_pretty(&state).unwrap());
            Some(if matches!(state, UpdateCheckState::Failed { .. }) {
                1
            } else {
                0
            })
        }
        "toggle-mute" => send_cli_cmd(&sock, IpcRequest::ToggleMute),
        "dismiss-alert" => send_cli_cmd(&sock, IpcRequest::DismissAlert),
        "test-overlay" => send_cli_cmd(&sock, IpcRequest::TestOverlay),
        "quit" => send_cli_cmd(&sock, IpcRequest::Quit),
        _ => None,
    }
}

fn send_cli_cmd(sock: &std::path::Path, req: IpcRequest) -> Option<i32> {
    match send_request(sock, &req) {
        Ok(resp) => {
            println!("{}", serde_json::to_string(&resp).unwrap());
            Some(if resp.ok { 0 } else { 1 })
        }
        Err(err) => {
            let resp = IpcResponse::err(format!("SAMT daemon not reachable: {err}"));
            println!("{}", serde_json::to_string(&resp).unwrap());
            Some(1)
        }
    }
}
