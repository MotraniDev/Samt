# Samt for Android: progress

Branch `android-v1` (worktree `~/Projects/Samt-android`). Plan: [mobile-plan.md](mobile-plan.md).

| Milestone | State |
|---|---|
| Plan | done 2026-12-28 |
| Core and prayer times | done and merged; `just check` passes |
| Screens | Today, setup, settings, Adhkar, Hijri calendar, Qibla merged (not yet seen on a device); print, backup, help, contact merged |
| Alerts and Adhan | merged; needs emulator tests |
| Challenge mode | rules, screens and Tasbih merged; needs emulator tests |
| Tests on emulator | emulator installing |

## Log

- 2026-12-28: plan and questions written. Emulator download started. No phone use.
- 2026-12-28: challenge rules (`rust/crates/samt-challenge`) reviewed and merged.
- 2026-12-28: the user answered question 1: no board for now.
- 2026-12-28: the user answered "yes to all" to questions 2-6: direct APK, Adhan files for own tests, challenge rules accepted, phone install allowed at the end. The contact address is still needed.
- 2026-12-28: the user gave the contact email and WhatsApp number. No open questions.
- 2026-12-28 evening: foundation merged (Rust bridge, Today, setup, settings, ar/fr/en, debug APK for 3 ABIs). Wave 2 started: alerts, challenge screens, Adhkar/calendar/Qibla. Nothing has run on an emulator yet.
- 2026-12-28 about 18:40: alerts, challenge screens and Adhkar/calendar/Qibla reviewed and merged; `just check` passes. Wave 3 started (print, backup, help, contact). Emulator image still downloading.
- 2026-12-28 19:08: print, backup, help and contact reviewed and merged; `just check` passes with no KNOWN GAP. All features are in. Waiting for the emulator image to finish downloading, then device tests.
