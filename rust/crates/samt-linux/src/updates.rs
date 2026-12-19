use std::process::Command;

use samt_core::{DEFAULT_MANIFEST_URL, UpdateNotice, evaluate_manifest};
use serde::{Deserialize, Serialize};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Outcome of an opt-outable Linux update-available check (never self-installs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate {
        current: String,
        available: String,
    },
    Available {
        current: String,
        available: String,
        notes: Option<String>,
        release_url: String,
    },
    Failed {
        message: String,
    },
}

/// Fetch `samt-release.json` over HTTPS using `curl` with strict timeout and size cap.
/// Never downloads binaries or executes fetched content (see ADR 0004).
pub fn check_for_updates(url: &str) -> UpdateCheckState {
    let user_agent = format!("SAMT-Linux/{CURRENT_VERSION} (+https://github.com/MotraniDev/Samt)");
    let output = match Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "10",
            "--max-filesize",
            "262144",
            "-A",
            &user_agent,
            url,
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => {
            return UpdateCheckState::Failed {
                message: format!("curl unavailable: {err}"),
            };
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr.trim();
        return UpdateCheckState::Failed {
            message: if msg.is_empty() {
                format!("HTTP/curl exit {}", output.status)
            } else {
                msg.chars().take(140).collect()
            },
        };
    }

    let body = String::from_utf8_lossy(&output.stdout);
    match evaluate_manifest(CURRENT_VERSION, &body) {
        Ok(UpdateNotice::UpToDate { current, available }) => {
            UpdateCheckState::UpToDate { current, available }
        }
        Ok(UpdateNotice::UpdateAvailable {
            current,
            available,
            notes,
            release_url,
        }) => UpdateCheckState::Available {
            current,
            available,
            notes,
            release_url,
        },
        Err(message) => UpdateCheckState::Failed { message },
    }
}

pub fn check_default_updates() -> UpdateCheckState {
    check_for_updates(DEFAULT_MANIFEST_URL)
}
