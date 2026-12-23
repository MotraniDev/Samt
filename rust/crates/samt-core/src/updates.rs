use serde::{Deserialize, Serialize};

use crate::formatting::LatinDigits;

pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/MotraniDev/Samt/releases/latest/download/samt-release.json";
pub const RELEASES_PAGE_URL: &str = "https://github.com/MotraniDev/Samt/releases/latest";

/// GitHub Releases manifest schema matching `Samt_App.Services.ReleaseManifest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub min_os: Option<String>,
}

/// Outcome of evaluating a fetched release manifest against the running version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UpdateNotice {
    UpToDate {
        current: String,
        available: String,
    },
    UpdateAvailable {
        current: String,
        available: String,
        notes: Option<String>,
        release_url: String,
    },
}

/// Parse a `v`-prefixed or plain 2–4 part numeric version into `[u32; 4]`.
pub fn parse_version(raw: &str) -> Option<[u32; 4]> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('.').map(str::trim).collect();
    if !(2..=4).contains(&parts.len()) {
        return None;
    }
    let mut out = [0u32; 4];
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out[idx] = part.parse::<u32>().ok()?;
    }
    Some(out)
}

pub fn format_version(v: [u32; 4]) -> String {
    LatinDigits::ensure_latin(&format!("{}.{}.{}", v[0], v[1], v[2]))
}

/// Pure offline manifest evaluation (no HTTP, never downloads or installs binaries).
pub fn evaluate_manifest(
    current_version: &str,
    manifest_json: &str,
) -> Result<UpdateNotice, String> {
    let manifest: ReleaseManifest = serde_json::from_str(manifest_json)
        .map_err(|e| format!("Invalid release manifest JSON: {e}"))?;
    if manifest.version.trim().is_empty() {
        return Err("Release manifest missing version.".into());
    }
    let current = parse_version(current_version)
        .ok_or_else(|| format!("Invalid current version: {current_version}"))?;
    let remote = parse_version(&manifest.version)
        .ok_or_else(|| format!("Invalid remote version: {}", manifest.version))?;

    let current_str = format_version(current);
    let available_str = format_version(remote);
    if remote <= current {
        Ok(UpdateNotice::UpToDate {
            current: current_str,
            available: available_str,
        })
    } else {
        let notes = manifest
            .notes
            .map(|n| LatinDigits::ensure_latin(n.trim()))
            .filter(|n| !n.is_empty());
        Ok(UpdateNotice::UpdateAvailable {
            current: current_str,
            available: available_str,
            notes,
            release_url: RELEASES_PAGE_URL.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_compares_versions() {
        assert_eq!(parse_version("0.1.0"), Some([0, 1, 0, 0]));
        assert_eq!(parse_version("v2026.7.22"), Some([2026, 7, 22, 0]));
        assert_eq!(parse_version("2026.7"), Some([2026, 7, 0, 0]));
        assert_eq!(parse_version("invalid"), None);
        assert_eq!(parse_version("1"), None);
    }

    #[test]
    fn evaluates_update_available_and_up_to_date() {
        let json = r#"{"version":"v2026.7.22","notes":"Release 2026.7.22","downloadUrl":"https://example.invalid/app.exe"}"#;
        let notice = evaluate_manifest("0.1.0", json).unwrap();
        assert_eq!(
            notice,
            UpdateNotice::UpdateAvailable {
                current: "0.1.0".into(),
                available: "2026.7.22".into(),
                notes: Some("Release 2026.7.22".into()),
                release_url: RELEASES_PAGE_URL.into(),
            }
        );

        let same = evaluate_manifest("2026.7.22", json).unwrap();
        assert_eq!(
            same,
            UpdateNotice::UpToDate {
                current: "2026.7.22".into(),
                available: "2026.7.22".into(),
            }
        );
    }

    #[test]
    fn rejects_bad_manifest() {
        assert!(evaluate_manifest("0.1.0", "{}").is_err());
        assert!(evaluate_manifest("0.1.0", r#"{"version":"abc"}"#).is_err());
    }
}
