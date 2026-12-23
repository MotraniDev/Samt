# 01 — Daily essentials

Status: done
Depends on: 00. Merge order: A, B, C, D, E.

## Prepare (before builders)
- Empty functions `ui::settings::about::about_card`, `autostart.rs` module, registered in `settings/mod.rs`.
- `OverlayState` gains `muted: bool` and `mute_cb: Arc<OnceLock<Arc<dyn Fn() -> bool + Send + Sync>>>`, wired in `main.rs` next to `dismiss_cb` to a new `RuntimeController::toggle_alert_mute()` stub.

---

## A — Prayer alerts
**Owns:** `ui/settings/alerts.rs`, `i18n/*/alerts.json`, new `samt-core/tests/alert_rules.rs`.
**Reference:** `src/Samt.App/ViewModels/AlertsViewModel.cs` (load and save), `src/Samt.App/Pages/AlertsPage.xaml`, `src/Samt.Core/Notifications/NotificationRulesComposer.cs`. The composer is already ported in `samt-core/src/notifications.rs`; do not change its ids.

**Build:**
- "At prayer time" card: on/off, channels (notification, overlay, sound), and one toggle per prayer (Fajr, Dhuhr, Asr, Maghrib, Isha).
- "Before prayer" card: on/off, channels (notification, overlay, sound; default notification + overlay), general minutes (0-180, step 5), one toggle per prayer, and per-prayer minutes with a "same as general" state.
- Saving rules (as Windows):
  - prayer switched off → `before_exceptions[p] = None`;
  - minutes empty or equal to general → no exception row;
  - otherwise `Some(m)` with `1..=180`.
- Fix: `update_rules` today replaces the chosen prayers with all five while alerts are off. Pass the chosen sets straight to `compose`, so off then on keeps the choices.
- Known composer behaviour: an empty prayer set reads back as all five, with the rule disabled. Show it as "off".

**Tests:** round trip for each rule above; off/on keeps choices; `NotificationPlanner` emits nothing for a switched-off prayer and the right time for an override.
**Snapshot:** scene `alerts`.
**Done when:** every control on the Windows Alerts page has a Linux equivalent (sounds are already on Linux).

## B — Friday and location editing
**Owns:** `ui/locations.rs`, `i18n/*/locations.json`, new tests in `samt-core/tests/`.
**Reference:** `src/Samt.App/ViewModels/LocationsViewModel.cs` (`SaveManualAsync`, `TryParseFridayFields`, `DeleteSelectedAsync`), `Pages/LocationsPage.xaml`. Engine support exists (`calculation.rs`, `FridayTimeMode::FixedTime`).

**Build:**
- "Edit" on each saved location loads it into the form; Save updates it in place (same id, `source` becomes `Manual`, as Windows). "New" clears the form.
- Fields: name, latitude, longitude, time zone, country code (default `DZ`), Friday mode (follow Dhuhr / fixed time), fixed time `HH:mm` (default 13:00, only when fixed), "no Dhuhr alert on Friday" (default on).
- Delete any location except the last one (today only manual ones can be deleted). Deleting the active one activates another.
- New locations must get the country code (today it is `None`).

**Tests:** fixed Friday time appears in the schedule on a Friday and not on other days; Dhuhr suppression in the planner; validation of bad time, latitude, longitude, time zone.
**Snapshot:** scene `location_edit` (fixed Friday time shown).
**Done when:** a Friday with a fixed time shows it on Today and alerts at that time.

## C — Ramadan on Today
**Owns:** `ui/today.rs`, `ui/header.rs`, `i18n/*/today.json`.
**Reference:** `src/Samt.App/ViewModels/TodayViewModel.cs` (`IsRamadan`, `FormatPrayerName`).
**Build:** when the Hijri month (with `hijri_day_offset`) is 9: a "رمضان / Ramadan" badge in the header, and Maghrib labelled "Maghrib (Iftar)" in the list and countdown.
**Tests:** Ramadan start and end days with offsets -1, 0, +1 (pure helper in `samt-core`, injected date).
**Snapshot:** scene `ramadan`.

## D — Mute button on the overlay
**Owns:** `overlay.rs`, `scheduler/alerts.rs`, `audio.rs`.
**Reference:** `src/Samt.App/Services/OverlayService.cs` (`MuteToggleRequested`): it mutes **this playback only**, not the global Mute.
**Build:** Mute / Unmute button beside Dismiss. `toggle_alert_mute()` silences or restores the current alert and returns the new state. The next alert plays with sound. The global Mute is unchanged; unmuting while global Mute is on does nothing. The track keeps its timing, so the overlay and Adhkar still wait for its end. Check both languages fit `OVERLAY_SIZE`.
**Tests:** extend the silent scheduler rig: mute alert → still active; end → Adhkar open; next alert not muted.
**Snapshot:** scene `overlay` (both button states).

## E — About and start with session
**Owns:** `ui/settings/about.rs`, `autostart.rs`, `i18n/*/about.json`.
**Reference:** `src/Samt.App/Pages/SettingsPage.xaml(.cs)` (About, community), `Services/AutoStartService.cs`.
**Build:**
- About card: SAMT, publisher MotraniSoft (logo from `src/Samt.App/Assets/Publisher/` if Rune can draw PNG, else text), version `updates::CURRENT_VERSION`, "GitHub" button using `tx.open_url("https://github.com/MotraniDev/Samt")`.
- "Start with my session" switch: reads `systemctl --user is-enabled samt.service`; toggles with `enable` / `disable` (never `--now`); stores `auto_start_enabled`. Unit not installed → switch disabled with a hint.
- Put the command runner behind a trait so tests never call real `systemctl`.
**Tests:** enabled, disabled, not-found, command failure.
**Snapshot:** scene `about`.

---

## Live checklist (user)
1. Switch Asr alert off; set Maghrib reminder to 20 minutes.
2. Set a fixed Friday time and check Today on a Friday (or in the list).
3. Test Adhan → Mute, then Unmute on the overlay.
4. About → GitHub opens the browser; switch autostart off and on.

## Comments

2026-12-23: Built by five agents, integrated, reviewed and tested on `linux-parity-p1` (ba1d1ac). Waiting for the live checklist before merging into `linux-parity`.

Kept as Windows does, not fixed: with "no Dhuhr alert on Friday" off, nothing sounds at a fixed Friday time (hint added). Per-prayer pre-alert minutes are 1 or a multiple of 5 (Windows allows any value 1-180).

2026-12-23: Installed and tried by the user ("Everything is working as it should"). Merged into `linux-parity` together with the follow-up fixes (official Algeria times, 22 methods, complete Adhkar texts, no fatwa footnote).
