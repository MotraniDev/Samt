# Samt for Android: plan (2026-12-28)

Branch `android-v1`, from `linux-parity-p3`. Nothing is pushed.

## Stack

- Kotlin + Jetpack Compose, in `android/`. Min Android 8 (API 26), target API 35.
- **`samt-core` (Rust) is reused** through JNI, so prayer times, alert planning, Hijri dates and Adhkar are the same code the Linux app uses and `testdata/` checks.
- New crates: `rust/crates/samt-android` (the JNI bridge) and `rust/crates/samt-challenge` (challenge rules, pure and tested).
- Offline. No internet permission. Latin digits. Arabic first (right to left), plus French and English. Light and dark.

## Screens

| Tab | Screens |
|---|---|
| Today | Next prayer countdown, the day's prayers, Hijri and civil date, today's challenge progress |
| Challenge (الدرب) | Today's tasks, streak, path of days, badges, Tasbih counter |
| Adhkar | Collections and reader |
| More | Hijri calendar, Qibla, monthly timetable (print), settings, backup, help, contact |

First start: location (GPS or a saved Algerian city or typed coordinates), method, notification permission.

## Challenge mode rules (defaults)

- **Daily tasks:** each of the 5 prayers (can be ticked only after its time starts), morning Adhkar, evening Adhkar, tasbih (100), istighfar (100), Quran wird (2 pages). Each task can be switched off and its target changed.
- **Points:** prayer 10, Adhkar set 10, tasbih 5, istighfar 5, wird 15.
- **Daily goal:** light 40, medium 70, strong 100 (never more than the points that are switched on).
- **Streak:** days in a row that reached the goal. One "rest day" saved for every 7 good days (up to 2) covers a missed day by itself.
- **Excused days** (illness, menstruation): the user turns a pause on. The streak cannot break, the 5 prayers are hidden and the goal shrinks in the same proportion; reaching it still counts. No reason is asked.
- **Rewards:** a short animation and a soft tone (no music) for each task, badges at 3, 7, 30, 100 days.
- **Challenges:** 7 days of Fajr, 30 days of wird, 30 days of istighfar.
- **No board and no server.** Progress and streaks stay on the phone. You compare only with your own past weeks.
- Wording: points are encouragement in the app. The app never says how much religious reward (أجر) an act earns.

## Work split

1. Wave 1: (a) Android project, bridge, theme, Today and location screens; (b) challenge rules in Rust, test first.
2. Wave 2: (c) Adhan and alerts; (d) challenge screens; (e) Adhkar, calendar, Qibla, print, backup, help, contact.
3. Wave 3: tests on an emulator, review, fixes.

The physical phone is not touched.

## Questions only you can answer

The work goes on with the default in brackets until you answer.

1. Board of "those walking the path": none in version 1 **(default)**, or an online one (server, accounts, privacy policy)?
2. Where will people get the app: a direct APK **(default)** or Google Play?
3. The 5 Adhan recordings are marked "re-check rights before any public release". Keep them for your own tests **(default)**, or do you have licensed ones? They must be settled before you publish an APK.
4. Contact us: which email or WhatsApp number? (Until then: the user shares a report with any app.)
5. Are the challenge rules above right, mainly the daily tasks, the points and the soft tones?
6. May I install on your phone at the end, after the other session is done with it? (Default: emulator only.)
