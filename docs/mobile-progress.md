# Samt for Android: progress

Branch `android-v1` (worktree `~/Projects/Samt-android`). Plan: [mobile-plan.md](mobile-plan.md).

| Milestone | State |
|---|---|
| Plan | done |
| Core and prayer times | done |
| Screens | done, seen on an emulator |
| Alerts and Adhan | done, tested on an emulator |
| Challenge mode | done, tested on an emulator |
| Tests on emulator | done (Android 15); not tried on a real phone |

Test APK: `android/dist/samt-0.2.0-test.apk` (release build, signed with this PC's debug key; not for publishing).

## Seen working on the emulator

- Setup, Today, dark and light, Arabic, French, very large text.
- A real Isha alarm; a Fajr alarm with the screen off; Stop; a phone call stops the Adhan; "missed" notice; alarms return after a reboot.
- Challenge: tick tasks, Tasbih to 100, evening Adhkar ticks its task, daily-goal reward.
- Adhkar, calendar, Qibla screen, timetable print preview, backup and restore, help, crash question.

Found there and fixed: no Adhan from the background (sound focus refused), finished challenges kept counting, the app closed when Android took back the web view.

## English, small screens and excused days (2026-12-29)

Debug build on the emulator, screens of 360x640 dp and 320x569 dp.

- English: setup, Today, Path, Tasbih counter, Adhkar and reader, More and each screen under it, Help, the Adhan test notification, both widgets.
- French at 320 dp: setup, Today, Path, Adhkar reader, alerts, calendar, timetable, settings, backup, contact.
- Arabic at 320 dp: Today, Path, badges, excused days, Adhkar reader.
- Excused days: from today and from yesterday; the goal shrinks (70 to 33); the streak holds over four days with nothing noted; switching off brings back the prayers and the goal. With only the prayers switched on there is no goal that day.

Found and fixed (seen again on the emulator after the fix):

- The excused-days question put its three buttons in a confusing order; now stacked.
- Badge dates of neighbours ran together.
- "Tasks: 0 of 0" on Today when a day has no task.
- French called the Path "la Voie" in places while the tab says "Parcours".
- A saved place's name on two lines was aligned away from its button.
- French timetable: "Lever du soleil" was cut; the column says "Lever".
- Adhkar reader on a short screen: the counter is lower, so more text shows.

Left as it is: under about 360 dp the timetable scrolls sideways to reach Isha (as designed).

## Not tried yet

- A real phone: sound you can hear, vibration, compass, battery saving overnight.
- Sending from "Contact us" (email, WhatsApp).

## Before publishing

- Check the rights of the 5 Adhan recordings (`src/Samt.App/Assets/Audio/library/SOURCES.md`).
- Make a release signing key and keep it outside git.

## Log

- 2026-12-28: plan and questions written. Emulator download started. No phone use.
- 2026-12-28: challenge rules (`rust/crates/samt-challenge`) reviewed and merged.
- 2026-12-28: the user answered question 1: no board for now.
- 2026-12-28: the user answered "yes to all" to questions 2-6: direct APK, Adhan files for own tests, challenge rules accepted, phone install allowed at the end. The contact address is still needed.
- 2026-12-28: the user gave the contact email and WhatsApp number. No open questions.
- 2026-12-28 evening: foundation merged (Rust bridge, Today, setup, settings, ar/fr/en, debug APK for 3 ABIs). Wave 2 started: alerts, challenge screens, Adhkar/calendar/Qibla. Nothing has run on an emulator yet.
- 2026-12-28 about 18:40: alerts, challenge screens and Adhkar/calendar/Qibla reviewed and merged; `just check` passes. Wave 3 started (print, backup, help, contact). Emulator image still downloading.
- 2026-12-28 19:08: print, backup, help and contact reviewed and merged; `just check` passes with no KNOWN GAP. All features are in. Waiting for the emulator image to finish downloading, then device tests.
- 2026-12-28 20:00: emulator tests done, three faults fixed, test APK built. Nothing pushed, phone not touched.
- 2026-12-28: the master session installed the test APK on the user's phone (SM-A137F, Android 14) at the user's request. Installed only, not launched.
- 2026-12-28: two home screen widgets added (version 0.2.0): the five prayer times and the Hijri month. Seen on the emulator: Arabic and French, light and dark, large text, a tap opens the app, midnight, restart. Not tried on a real phone. Test APK: `android/dist/samt-0.2.0-test.apk` (same test key as 0.1.0, so it installs over it and keeps the data).
- 2026-12-28: the master session installed 0.2.0 on the user's phone after the user said to install (it reports versionName 0.2.0). Widgets not yet tried there.
- 2026-12-29: English, French and Arabic on small screens and excused days tested on the emulator, seven display faults fixed, `just check` passes. The test APK in `android/dist/` and the one on the phone do not have these fixes yet. Nothing pushed, phone not touched.
