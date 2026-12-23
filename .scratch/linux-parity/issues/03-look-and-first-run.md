# 03 — Look and first run

Status: ready-for-human
Depends on: 02 (the wizard uses city search). Merge order: A, B, C, D.

## Prepare
- `Tab::Diagnostics`, its nav entry and `ui/diagnostics.rs` stub.
- `State.wizard_step: Option<u8>` and `ui/wizard.rs` stub drawn by `view()` instead of the tabs.
- `ui/settings/appearance.rs` calls `opacity_row(s, p)` from a new `ui/settings/opacity.rs` stub.

---

## A — Themes: Light, Ramadan, Algeria, Morocco
**Owns:** `theme.rs`, `ui/settings/appearance.rs`, hard-coded colours in `ui/today.rs`, `i18n/*/common.json`.
**Reference:** `src/Samt.App/Services/ThemeService.cs`.

| Package (`theme` value) | gold | navy (background) | green | surface |
|---|---|---|---|---|
| `light` | #8B6914 | #E8EEF5 | #2A6B50 | #F7F4EC |
| `ramadan` | #E5C276 | #1A0F24 | #3D2A1F | #241833 |
| `algeria` | #D4AF37 | #0A1F14 | #006233 | #0F2A1C |
| `morocco` | #C9A227 | #1A0A0A | #8B2500 | #2A1210 |

**Build:** one `Palette` per package (window, overlay, pop-up all follow it). `light` needs dark text. Stored `system` or `dark` keep showing Night Mosque and are not rewritten. Move `#F29E4C` (final ten minutes) into the palette.
**Tests:** every setting value maps to a package; text/background and countdown colours reach contrast 4.5:1 in every palette.
**Snapshots:** Today, Settings and overlay for each theme. Open and look at all of them.

## B — Window transparency
**Owns:** `ui/settings/opacity.rs`, window setup lines in `main.rs`, root fill in `view()`.
**Reference:** `src/Samt.App/Helpers/WindowChromeOpacity.cs` (range 0.30-1.0; overlay is independent).
**Step 1, spike:** check `transparent(true)` + root alpha works in Rune on Wayland. Headless cannot show compositor blending, so ask the lead to have the user look. If it does not work, stop and report (fallback: a documented Hyprland opacity rule using app id `samt-linux`).
**Step 2:** stepper 30-100% in steps of 5, stored in `window_opacity`, applied live to the window only.
**Tests:** clamping. **Done when:** the user confirms it on screen.

## C — Diagnostics page
**Owns:** `ui/diagnostics.rs`, `i18n/*/common.json` keys prefixed `diag.` (coordinate with A: append only).
**Reference:** `src/Samt.App/ViewModels/DiagnosticsViewModel.cs`, `Pages/DiagnosticsPage.xaml`.
**Build:** location, method, Asr, Hijri offset, date stepper; table of all computed times including Imsak and Midnight; coordinates and time zone; process line (memory from `/proc/self/status`, alerts left today, autostart state); "not an official source" disclaimer. As on Windows, changing location, method, Asr or Hijri offset **saves** the setting; the date only changes the table. Windows also repeats the autostart and missed-alert switches in this view model; Linux keeps those in Settings.
**Tests:** table for a fixed date equals the engine output; changing the date saves nothing.
**Snapshot:** scene `diagnostics`.

## D — Setup wizard
**Owns:** `ui/wizard.rs`, `i18n/*/common.json` keys prefixed `wizard.`, the first-run check in `main.rs`, a "Run setup again" button in `ui/settings/about.rs`.
**Reference:** `src/Samt.App/Overlay/SetupWizardWindow.xaml(.cs)`, `App.xaml.cs` around "First interactive launch". Strings: `Wizard*` in `LocalizationService.cs`.
**Build:** four steps with dots, Skip / Back / Next / Finish:
1. Location: Algeria seed cities, city search, or manual (opens Locations).
2. Method and Asr, with a live preview of today's five times.
3. Adhkar: master, morning, evening, after prayer, sleep, and times.
4. Short tour: tray, Today, alerts, Adhkar.

Skip, Finish and closing all set `setup_wizard_completed = true`; choices already made stay.
Show by itself **only** when there was no `settings.json` at startup and the start is not `--background`.
**Tests:** first-run decision table (new, existing, background); Skip and Finish.
**Snapshots:** `wizard_1` ... `wizard_4`, plus a `--script` run that clicks through to Finish.

---

## Live checklist (user)
Try each theme, set transparency to 80%, open Diagnostics, press "Run setup again".

2026-12-23: Built by four agents, merged, reviewed, tested and fixed on `linux-parity-p3`. Waiting for the live checklist (themes, transparency at 80% and 30%, Diagnostics, "Run setup again").
Known and left: transparency changes only the window background (cards and text stay solid); text on the background is hard to read at very low values over a light window; a settings file broken outside the reminders still loads as defaults, after a copy is kept.
