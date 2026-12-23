# Linux support via Rust/Rune standalone app, dual-core golden fixtures, and optional Omarchy bar widget

SAMT currently ships on Windows as `Samt.Core` (pure `net9.0`) + `Samt.App` (WinUI 3). We want SAMT to run on Linux (Arch / Omarchy-first, keeping Windows + Linux parity) as a **standalone desktop app** with an **optional shell bar widget** rather than a desktop-only plugin, while adopting **Rune UI** (`anomalyco/rune` + `omarchy-rune`).

## Decision

1. **Product surface & lifecycle (`App::keep_running` + native SNI tray + Wayland layer-shell overlay):**
   - Ship a standalone Linux desktop app driven via `rune::App::new(omarchy_rune::app(spec))` (not `omarchy_rune::run`) so we can chain `.keep_running()`, `.release_gpu_when_closed()`, `.on_close(...)`, and `.overlay(...)`.
   - Closing the window hides to Rune's built-in Linux `org.kde.StatusNotifierItem` (`com.canonical.dbusmenu`) tray and releases GPU resources while hidden; full quit is via tray **Quit** or explicit exit action. Duplicate tray may be suppressed when the optional bar widget is connected. Autostart (`--background` / `.windowless()`, optional `systemd --user`) stays resident.
   - Single-instance activation uses `$XDG_RUNTIME_DIR/samt/ipc.sock`: launching a second instance signals the running process to `AppHandle::open()` and exits cleanly.
   - Prayer-start alerts use D-Bus/libnotify + Rune's native transparent Wayland layer-shell bottom-dock overlay (`zwlr_layer_shell_v1`, honoring Reduce Motion) + in-process MP3 adhan playback (`rodio` + `symphonia` for instant stop on Dismiss).
   - Suspend/resume clock jumps are detected on every scheduler tick so missed prayers emit a summary toast (`ShowMissedAlertOnResume`) rather than playing a stale late adhan.
   - Follow the standalone app with an optional **Omarchy QML/Quickshell shell bar widget** connected over the same local Unix socket plus `samt status --json` for read-only snapshots and future actions (mute, snooze).

2. **Temporary dual-core locked by comprehensive golden parity fixtures & lossless JSON schema:**
   - Place a Rust Cargo workspace in the same repository under `rust/` (`samt-core`, `samt-ipc`, `samt-linux`) sharing `testdata/` and runtime assets.
   - `Samt.Core` (C# / `net9.0`) remains canonical on Windows for now. Before porting `samt-core`, generate expanded **golden parity fixtures** under `testdata/parity/` directly from `Samt.Core` covering all calculation methods, Standard/Hanafi Asr, high-latitude rules, DST transitions, `NotificationPlanner` (pre-alerts, Fajr exception, Jumu‘ah modes), `PrayerTimeline` midnight rollover, and `SettingsJson` normalization.
   - Linux persists `settings.json` on XDG paths (`~/.config/samt/`, `~/.local/share/samt/`) using the **same JSON schema** as Windows:
     - Map Windows timezone IDs (e.g., `"W. Central Africa Standard Time"`) to IANA IDs (`"Africa/Algiers"`) on load, mirroring `KnownLocations.ToIanaTimeZoneId`.
     - Preserve unimplemented Windows fields losslessly via `#[serde(flatten)]` extra-field maps so copying `settings.json` across platforms never wipes Phase 8/9 data.
     - Accept Windows-named enum wire values (such as `"WindowsToast"`) as serde aliases.

3. **Arabic RTL + Latin digits gate & logical layout rules:**
   - **Static rendering gate passed:** Verified via headless PNG snapshots (`parley` + `harfrust`) with bundled `Cairo`, `Amiri`, `Noto Naskh Arabic`, and `Family::SystemMono` (`'tnum' 1`) — joined Arabic shaping, diacritics, lam-alef ligatures, right-aligned wrapped RTL paragraphs, and Latin digits (`0–9`) all render accurately.
   - **Interactive & layout rules:** Because Rune flexbox does not provide WinUI-style container `FlowDirection::RightToLeft`, all multi-element rows and headers must use logical layout helpers (`rtl::Direction`, `logical_row`, `bidi_isolate_ltr`, `ensure_latin_digits`) rather than manual child reversal. Interactive Arabic `TextEdit` typing, live Hyprland window hide/reopen, and layer-shell overlay behavior must be verified live on Hyprland before expanding screens. If an unresolvable Rune blocker appears, pivot the Linux UI to **Qt/QML** (Omarchy-native) or **Avalonia** (.NET).

4. **Themes, assets, and non-Omarchy Linux fallback:**
   - Preserve SAMT's curated **Theme packages** (default: **Night Mosque**, quiet gold on deep navy) and offer an optional curated **System (Omarchy)** theme package via `omarchy-rune`.
   - Gate Omarchy live-theme tracking behind a Cargo feature (`default = ["omarchy"]`) with graceful fallback to **Night Mosque** on plain Arch / non-Omarchy Linux desktops.
   - Small OFL fonts may be embedded or installed under `/usr/share/samt/fonts/`; large audio assets (~10.5 MB MP3 library) must NOT be embedded via `include_bytes!` — resolve audio at runtime via `$SAMT_ASSETS_DIR` → `/usr/share/samt/audio` → repo dev fallback (`src/Samt.App/Assets/Audio`).
   - Do not duplicate `Samt.App`'s 106 KB C# translation dictionaries into Rust code; store Linux UI copy in structured data files (`i18n/{ar,en,fr,es}/<area>.json`) reusable across platforms later.

5. **Updates & packaging:**
   - ADR 0001's SHA-256 self-installer flow applies to Windows. On Arch Linux (`PKGBUILD` / package-managed installs), the package manager owns updates; the Linux app shows an opt-outable update-available notice only and never self-installs.

6. **Sequencing & explicit post-Milestone-1 convergence checkpoint:**
   - 1) Live Hyprland verification (tray, layer-shell overlay, Arabic `TextEdit`, logical RTL/LTR mirroring) → 2) Expanded `testdata/parity/` golden fixtures → 3) `samt-core` + `samt-ipc` + `samt-linux` Milestone 1 (core prayer loop) → 4) Optional Omarchy QML/Quickshell bar widget.
   - **Convergence checkpoint:** After living with Milestone 1 + the Omarchy widget, explicitly decide whether Rust + Rune should eventually unify Windows too (replacing WinUI 3, using Rune's native Win32/tray/DirectWrite backend) or stay a lean Linux prayer/adhkar companion while Windows stays full-featured — before duplicating Phase 8/9 complexity (Adhkar, Hijri Calendar, Google Calendar sync).

## Why not the alternatives

- **Omarchy shell plugin only:** Fast for one desktop, but cannot run as a standalone app on GNOME/KDE/other distros and complicates full surfaces (Adhkar, Calendar, Settings).
- **Keep `Samt.Core` (.NET) behind a daemon/IPC for Rune:** Avoids duplicating `Samt.Core`, but adds a .NET runtime dependency and cross-process lifecycle complexity when evaluating a native single-binary Rust/Rune app. Core prayer + notification + storage logic is ~2,200 lines, making a fixture-locked port feasible for Milestone 1.
- **`omarchy_rune::run(spec)` directly:** Hides `rune::App`'s `.keep_running()`, `.release_gpu_when_closed()`, `.on_close()`, and `.overlay()` builders needed for tray residency and bottom-dock overlays.
- **Unify immediately by rewriting Windows or adding C ABI FFI:** Premature before live Hyprland verification and real daily use of Milestone 1.
- **Embedding 10.5 MB of MP3s or duplicating 106 KB of C# localization code:** Bloats builds, breaks Arch packaging conventions, and maximizes dual-maintenance drift.
- **Widget calculating independently:** Duplicates scheduling, mute, and reminder state across two processes.

See glossary terms in `CONTEXT.md`: Theme package, Update check, Shell bar widget, Golden parity fixtures.
