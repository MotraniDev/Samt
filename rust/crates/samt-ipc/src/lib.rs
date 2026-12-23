use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::{DateTime, Datelike, TimeDelta, Utc, Weekday};
use samt_core::{
    AppSettings, HijriConverter, KnownLocations, LatinDigits, PrayerEngine, PrayerEvent,
    PrayerTimeline, QiblaCalculator,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("empty IPC response")]
    EmptyResponse,
}

/// Default Unix domain socket path (`$XDG_RUNTIME_DIR/samt/ipc.sock`).
pub fn socket_path() -> PathBuf {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR")
        && !runtime.trim().is_empty()
    {
        return PathBuf::from(runtime).join("samt").join("ipc.sock");
    }
    let uid = std::env::var("UID").unwrap_or_else(|_| "0".into());
    PathBuf::from(format!("/tmp/samt-{uid}/ipc.sock"))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Activate,
    Status,
    DismissAlert,
    ToggleMute,
    SetMute {
        muted: bool,
    },
    TestOverlay,
    OpenAdhkar {
        #[serde(default)]
        kind: Option<String>,
    },
    OpenCalendar,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HijriDateSnapshot {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrayerEntrySnapshot {
    pub id: String,
    pub name_ar: String,
    pub name_en: String,
    pub time_hm: String,
    pub iso_time: String,
    pub is_next: bool,
    pub is_passed: bool,
    pub adjustment_minutes: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveAlertSnapshot {
    pub kind: String,
    pub prayer_id: String,
    pub prayer_name_ar: String,
    pub prayer_name_en: String,
    pub time_hm: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatusSnapshot {
    pub daemon_running: bool,
    pub location_name: String,
    pub country_code: Option<String>,
    pub timezone_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub method_id: String,
    pub asr_madhab: String,
    pub language: String,
    pub theme: String,
    pub gregorian_date: String,
    pub hijri_date: HijriDateSnapshot,
    pub qibla_bearing_deg: f64,
    pub qibla_distance_km: f64,
    pub qibla_octant: String,
    pub next_prayer_id: Option<String>,
    pub next_prayer_name_ar: Option<String>,
    pub next_prayer_name_en: Option<String>,
    pub next_prayer_time_hm: Option<String>,
    pub next_prayer_epoch_ms: Option<i64>,
    /// The prayer the countdown started from, for the progress line.
    #[serde(default)]
    pub prev_prayer_name_ar: Option<String>,
    #[serde(default)]
    pub prev_prayer_name_en: Option<String>,
    #[serde(default)]
    pub prev_prayer_time_hm: Option<String>,
    #[serde(default)]
    pub prev_prayer_epoch_ms: Option<i64>,
    pub countdown_hms: String,
    pub countdown_seconds: i64,
    pub muted: bool,
    pub active_alert: Option<ActiveAlertSnapshot>,
    pub prayers: Vec<PrayerEntrySnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
}

impl IpcResponse {
    pub fn ok() -> Self {
        Self {
            ok: true,
            error: None,
            status: None,
            muted: None,
        }
    }

    pub fn with_status(status: StatusSnapshot) -> Self {
        Self {
            ok: true,
            error: None,
            muted: Some(status.muted),
            status: Some(status),
        }
    }

    pub fn with_muted(muted: bool) -> Self {
        Self {
            ok: true,
            error: None,
            status: None,
            muted: Some(muted),
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(msg.into()),
            status: None,
            muted: None,
        }
    }
}

pub fn prayer_names(event: PrayerEvent) -> (&'static str, &'static str) {
    match event {
        PrayerEvent::Fajr => ("الفجر", "Fajr"),
        PrayerEvent::Sunrise => ("الشروق", "Sunrise"),
        PrayerEvent::Dhuhr => ("الظهر", "Dhuhr"),
        PrayerEvent::Asr => ("العصر", "Asr"),
        PrayerEvent::Maghrib => ("المغرب", "Maghrib"),
        PrayerEvent::Isha => ("العشاء", "Isha"),
        PrayerEvent::Imsak => ("الإمساك", "Imsak"),
        PrayerEvent::Midnight => ("منتصف الليل", "Midnight"),
        PrayerEvent::Jumuah => ("الجمعة", "Jumu'ah"),
    }
}

/// Build a read-only `StatusSnapshot` from `samt-core` (used by both the live
/// daemon and the offline `samt-linux status --json` fallback).
pub fn build_status_snapshot(
    settings: &AppSettings,
    now_utc: DateTime<Utc>,
    muted: bool,
    active_alert: Option<ActiveAlertSnapshot>,
    daemon_running: bool,
) -> StatusSnapshot {
    let location = settings
        .get_active_location()
        .cloned()
        .unwrap_or_else(KnownLocations::kennadsa);
    let profile = settings.get_active_calculation_profile();
    let tz =
        KnownLocations::resolve_timezone(&location.time_zone_id, location.country_code.as_deref());
    let now_local_tz = now_utc.with_timezone(&tz);
    let now_fixed = now_local_tz.fixed_offset();
    let today = now_fixed.date_naive();
    let tomorrow = today + TimeDelta::days(1);

    let today_sched = PrayerEngine::calculate(today, &location, &profile, Some(tz));
    let tomorrow_sched = PrayerEngine::calculate(tomorrow, &location, &profile, Some(tz));
    let next = PrayerTimeline::get_next_with_tomorrow(&today_sched, &tomorrow_sched, now_fixed);

    let yesterday_sched =
        PrayerEngine::calculate(today - TimeDelta::days(1), &location, &profile, Some(tz));
    let previous =
        PrayerTimeline::get_previous_with_yesterday(&yesterday_sched, &today_sched, now_fixed);

    let hijri = HijriConverter::from_gregorian(today, settings.hijri_day_offset);
    let qibla = QiblaCalculator::calculate(location.latitude, location.longitude);
    let octant = QiblaCalculator::compass_octant_key(qibla.bearing_degrees).to_string();

    let is_friday = today.weekday() == Weekday::Fri;
    let display_events: [PrayerEvent; 6] = [
        PrayerEvent::Fajr,
        PrayerEvent::Sunrise,
        if is_friday && today_sched.times.contains_key(&PrayerEvent::Jumuah) {
            PrayerEvent::Jumuah
        } else {
            PrayerEvent::Dhuhr
        },
        PrayerEvent::Asr,
        PrayerEvent::Maghrib,
        PrayerEvent::Isha,
    ];

    let prayers = display_events
        .into_iter()
        .filter_map(|event| {
            let dt = today_sched.get(event)?;
            let (name_ar, name_en) = prayer_names(event);
            let is_next = next.is_some_and(|n| n.event == event && n.time.date_naive() == today);
            Some(PrayerEntrySnapshot {
                id: event.as_str().to_string(),
                name_ar: name_ar.to_string(),
                name_en: name_en.to_string(),
                time_hm: LatinDigits::time_hm(dt),
                iso_time: dt.to_rfc3339(),
                is_next,
                is_passed: dt <= now_fixed,
                adjustment_minutes: settings.get_minute_adjustment(event),
            })
        })
        .collect();

    let (
        next_prayer_id,
        next_prayer_name_ar,
        next_prayer_name_en,
        next_prayer_time_hm,
        next_prayer_epoch_ms,
        countdown_hms,
        countdown_seconds,
    ) = if let Some(n) = next {
        let (ar, en) = prayer_names(n.event);
        (
            Some(n.event.as_str().to_string()),
            Some(ar.to_string()),
            Some(en.to_string()),
            Some(LatinDigits::time_hm(n.time)),
            Some(n.time.timestamp_millis()),
            LatinDigits::duration_hms(n.remaining),
            n.remaining.num_seconds().max(0),
        )
    } else {
        (None, None, None, None, None, "00:00:00".to_string(), 0)
    };

    StatusSnapshot {
        daemon_running,
        location_name: LatinDigits::ensure_latin(&location.display_name),
        country_code: location.country_code,
        timezone_id: location.time_zone_id,
        latitude: location.latitude,
        longitude: location.longitude,
        method_id: profile.id,
        asr_madhab: format!("{:?}", profile.asr_madhab),
        language: settings.language.clone(),
        theme: settings.theme.clone(),
        gregorian_date: LatinDigits::date_iso(today),
        hijri_date: HijriDateSnapshot {
            year: hijri.year,
            month: hijri.month,
            day: hijri.day,
        },
        qibla_bearing_deg: (qibla.bearing_degrees * 10.0).round() / 10.0,
        qibla_distance_km: qibla.distance_km.round(),
        qibla_octant: octant,
        next_prayer_id,
        next_prayer_name_ar,
        next_prayer_name_en,
        next_prayer_time_hm,
        next_prayer_epoch_ms,
        prev_prayer_name_ar: previous.map(|(event, _)| prayer_names(event).0.to_string()),
        prev_prayer_name_en: previous.map(|(event, _)| prayer_names(event).1.to_string()),
        prev_prayer_time_hm: previous.map(|(_, time)| LatinDigits::time_hm(time)),
        prev_prayer_epoch_ms: previous.map(|(_, time)| time.timestamp_millis()),
        countdown_hms,
        countdown_seconds,
        muted,
        active_alert,
        prayers,
    }
}

/// Send one newline-delimited JSON request to the running SAMT daemon.
pub fn send_request(path: &Path, request: &IpcRequest) -> Result<IpcResponse, IpcError> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut payload = serde_json::to_string(request)?;
    payload.push('\n');
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;

    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    if line.trim().is_empty() {
        return Err(IpcError::EmptyResponse);
    }
    Ok(serde_json::from_str(&line)?)
}

/// Blocking Unix domain socket server running on a dedicated background thread.
pub struct IpcServer {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl IpcServer {
    pub fn bind<F>(path: PathBuf, handler: F) -> Result<Self, IpcError>
    where
        F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
    {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Remove stale socket file if nothing is listening on it.
        if path.exists() {
            if UnixStream::connect(&path).is_err() {
                let _ = fs::remove_file(&path);
            } else {
                return Err(IpcError::Io(std::io::Error::new(
                    std::io::ErrorKind::AddrInUse,
                    "another SAMT instance is already listening",
                )));
            }
        }

        let listener = UnixListener::bind(&path)?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let handler = Arc::new(handler);

        let handle = thread::Builder::new()
            .name("samt-ipc".into())
            .spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let mut line = String::new();
                            let mut reader = BufReader::new(&stream);
                            let resp = match reader.read_line(&mut line) {
                                Ok(0) => continue,
                                Ok(_) => match serde_json::from_str::<IpcRequest>(&line) {
                                    Ok(req) => handler(req),
                                    Err(err) => IpcResponse::err(format!("invalid request: {err}")),
                                },
                                Err(err) => IpcResponse::err(format!("read error: {err}")),
                            };
                            if let Ok(mut json) = serde_json::to_string(&resp) {
                                json.push('\n');
                                let _ = stream.write_all(json.as_bytes());
                                let _ = stream.flush();
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(50));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(100));
                        }
                    }
                }
            })?;

        Ok(Self {
            path,
            stop,
            handle: Some(handle),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use samt_core::SettingsJson;
    use std::sync::Mutex;

    #[test]
    fn ipc_server_roundtrip_and_stale_socket_recovery() {
        let dir = std::env::temp_dir().join(format!("samt-ipc-test-{}", std::process::id()));
        let sock = dir.join("ipc.sock");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Create a stale regular file pretending to be a dead socket.
        fs::write(&sock, b"").unwrap();

        let muted = Arc::new(Mutex::new(false));
        let activated = Arc::new(AtomicBool::new(false));
        let muted_cb = muted.clone();
        let activated_cb = activated.clone();

        let server = IpcServer::bind(sock.clone(), move |req| match req {
            IpcRequest::Activate => {
                activated_cb.store(true, Ordering::SeqCst);
                IpcResponse::ok()
            }
            IpcRequest::ToggleMute => {
                let mut m = muted_cb.lock().unwrap();
                *m = !*m;
                IpcResponse::with_muted(*m)
            }
            IpcRequest::Status => {
                let settings = SettingsJson::create_default();
                let now = Utc.with_ymd_and_hms(2025, 1, 15, 12, 0, 0).unwrap();
                let m = *muted_cb.lock().unwrap();
                IpcResponse::with_status(build_status_snapshot(&settings, now, m, None, true))
            }
            IpcRequest::DismissAlert
            | IpcRequest::TestOverlay
            | IpcRequest::OpenAdhkar { .. }
            | IpcRequest::OpenCalendar
            | IpcRequest::Quit => IpcResponse::ok(),
            IpcRequest::SetMute { muted: val } => {
                *muted_cb.lock().unwrap() = val;
                IpcResponse::with_muted(val)
            }
        })
        .unwrap();

        assert!(
            send_request(server.path(), &IpcRequest::Activate)
                .unwrap()
                .ok
        );
        assert!(activated.load(Ordering::SeqCst));

        let mute_resp = send_request(server.path(), &IpcRequest::ToggleMute).unwrap();
        assert_eq!(mute_resp.muted, Some(true));

        let status_resp = send_request(server.path(), &IpcRequest::Status).unwrap();
        let snap = status_resp.status.expect("status snapshot");
        assert!(snap.daemon_running);
        assert!(snap.muted);
        assert_eq!(snap.prayers.len(), 6);
        assert!(snap.prev_prayer_epoch_ms < snap.next_prayer_epoch_ms);
        assert!(snap.prev_prayer_name_en.is_some());
        assert!(!LatinDigits::contains_indic_digits(&snap.countdown_hms));
        assert!(!LatinDigits::contains_indic_digits(&snap.gregorian_date));
        for p in &snap.prayers {
            assert!(!LatinDigits::contains_indic_digits(&p.time_hm));
        }

        drop(server);
        assert!(!sock.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
