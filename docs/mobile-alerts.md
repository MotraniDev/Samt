# Samt for Android: Adhan and alerts

Code: `rust/crates/samt-android/src/ops/alerts.rs` and
`android/app/src/main/kotlin/com/motranisoft/samt/feature/alerts/`.

## How it runs

- `alerts.plan` (Rust, on `samt-core`'s planner) says what comes when. Kotlin never
  computes a time.
- Every run of `AlertScheduler` does the same thing: ring what is due, then set the next
  12 alarms. Runs happen when an alarm fires, after boot, update, clock or time zone change,
  on a change of settings, and when the app comes or goes.
- Only an alarm that was set can ring or be reported missed, and each alert rings once.
- Late: a prayer alarm more than 5 minutes late becomes a quiet "missed" notification
  (switchable). A reminder before a prayer is dropped once the prayer has begun. Adhkar
  may come up to an hour late.
- Prayer start uses `setAlarmClock` (never delayed by Doze; the phone shows its alarm icon).

## Silent mode and Do Not Disturb

The Adhan plays with alarm usage, like an alarm clock:

- Ringer on silent or vibrate: **the Adhan is still heard**, at the alarm volume.
- Do Not Disturb: the phone's own "alarms" switch decides. Samt asks for no bypass.
- Alarm volume at zero, or Do Not Disturb with total silence: the Alerts screen says so.
- The in-app mute, a silent sound or volume zero: notification only.
- A phone call, another app taking the sound, Stop or a swipe end the playback.

## Permissions

- `USE_EXACT_ALARM` (Android 13+): granted at install and not revocable. Google Play allows
  it for alarm and calendar apps only; review this before any Play release.
- `SCHEDULE_EXACT_ALARM` (Android 12 only): the screen offers the settings page if refused.
- `POST_NOTIFICATIONS`: asked in the first run and on the Alerts screen.
- Battery optimisation: a hint and a button to the system list. No exemption is requested.

## Known limits

- After a reboot nothing is scheduled until the phone is unlocked once.
- Android does not let audio start from the boot broadcast: an alert due right then sounds
  with the phone's notification sound instead of the Adhan.
- "Force stop" cancels every alarm until the app is opened again.
- The recordings in `src/Samt.App/Assets/Audio/library` are for the user's own tests. Their
  rights must be checked before any APK is published (see `SOURCES.md` there).

## Sound focus (found on the emulator, 2026-12-28)

Android 15 refuses the sound focus to an app that an alarm woke in the background, even with
the media foreground service running. The Adhan is played anyway (asked twice, one second
apart); before this fix it stayed silent. So another app's music may go on under the Adhan.
A phone call still stops it: that is told by the audio mode.
