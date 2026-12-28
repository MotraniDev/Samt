# Samt for Android: architecture

Plan and product rules: [mobile-plan.md](mobile-plan.md).

## Layout

```
rust/crates/samt-android/     JNI bridge over samt-core (cdylib + rlib)
  src/lib.rs                  dispatch(&str) -> String, pure and host tested
  src/ops/<module>.rs         one file per module of ops
  src/store.rs                settings.json, shared by the ops
android/
  app/src/main/kotlin/com/motranisoft/samt/
    core/                     bridge wrapper, models, SettingsRepository
    feature/<name>/           one package per feature
    nav/AppShell.kt           the four tabs
    ui/  theme/  i18n/        shared components, Night Mosque and light, languages
  app/src/main/res/values{,-en,-fr}/strings_<feature>.xml
  justfile
```

Fonts are not copied into git: a Gradle task takes them from `src/Samt.App/Assets/Fonts`
into generated resources. Do the same for audio (`CopyDesktopFiles` in
`app/build.gradle.kts`).

## Bridge contract

`com.motranisoft.samt.core.NativeCore.call(request: String): String` is the only JNI entry.

```
{"op":"<module>.<name>","args":{...}}
{"ok":true,"data":...}        {"ok":false,"error":"..."}
```

- `Core` adds `args.path`, the settings file (`filesDir/settings.json`). It has the desktop
  schema; unknown fields are kept.
- An `error` the UI reacts to is a stable code: `invalid_field:<name>`, `last_location`,
  `unknown_location`.
- A panic is caught and answered as `internal error: ...`.
- JSON keys are camelCase. Times are `HH:mm` strings with 0-9 and/or `epochMs`.

Ops today: `prayer.methods`, `prayer.day {nowMs?}`, `prayer.times {date, days?}`,
`settings.get`, `settings.update`, `settings.saveLocation`, `settings.useGps`,
`settings.selectLocation`, `settings.deleteLocation`, `backup.export`, `backup.inspect`,
`backup.restore`, `backup.previous`.

## Backup

`src/ops/backup.rs` owns the file format (`samt.backup`, version 1). A new data file the app
writes must be added there, with a check of its content; a change that older versions cannot
read raises the version. Every op passes its gate, so a restore never runs beside a write.
Code outside the bridge must not write these files.

## Help

Pages are `android/help/pages/<screen>.<lang>.md`, built into assets by the Gradle task
`buildHelp` with `scripts/help.py` (a copy of the shared help kit). A new tab or More entry
needs its screen in `help/help.toml`, or `just check` fails.

## Log and crash note

`AppLog` keeps a small log in `filesDir/logs`, attached to a message only when the user ticks
its box. Write fixed words, numbers and class names only: never a name, a place,
coordinates, a file name or the text of an exception.

## Add an op

1. Test first in `rust/crates/samt-android/tests/`, through `dispatch` (see `common/`).
2. Add a match arm in `src/ops/<module>.rs`. `alerts`, `challenge` and `library` are already
   registered as empty files, so `ops/mod.rs` does not change. Read arguments with
   `reply::args`, change settings with `store::update`.
3. In Kotlin, add an extension function on `Core` in your feature package
   (`suspend fun Core.thing() = obj("library.thing", ...)`). `core.request` is the blocking
   form for receivers and services.

## Add a screen

- A package `feature/<name>` with one entry composable. Sub-pages are state inside the
  feature (`rememberSaveable` + `BackHandler`), as in `SettingsScreen`.
- Use `Page`, `PageHeader`, `SectionCard`, `ChoiceRow`, `Stepper` from `ui/`, and theme
  colours only (`MaterialTheme.colorScheme`, `Samt.colors`). Prayer names use `Amiri`,
  Adhkar text `Naskh`.
- `LocalAppGraph.current` gives `core` and `settings` (a `StateFlow`; change it only through
  `SettingsRepository`). Call the bridge off the main thread.
- Challenge and Adhkar already have their tab: replace the placeholder in their package.
  `ChallengeTodayCard()` is drawn on Today under the times.
- Anything built outside an activity (notification, service) reads strings through
  `context.localized(AppLanguage.fromSetting(settings.language))`.
- There are no screenshot tests: look at the screen on an emulator, in Arabic and French,
  light and dark, and at 200% font size.

## Add a string

- One file per feature, `strings_<feature>.xml`, in `values` (Arabic, the default),
  `values-en` and `values-fr`. `just check` compares the keys.
- Numbers are `%s`, formatted in Kotlin (`latin()`, `signed()`, `ltr()` in `i18n/Format.kt`).
  `%d` and Arabic-Indic digits fail the check.
- Arabic is `ar-DZ`, which keeps the digits 0-9.

## Add a More entry

In your package: `val xMoreEntry = MoreEntry("x", R.string.x_title, R.drawable.ic_x) { onBack -> XScreen(onBack) }`.
Add it to `moreEntries` in `feature/more/MoreRegistry.kt`. That is the menu and the route.

## Build

Needs the Android SDK (`ANDROID_HOME`, default `~/Android/Sdk`), NDK 27.3.13750724, JDK 21,
`cargo-ndk` and the three Android Rust targets. Gradle runs `cargo ndk` itself.

```sh
cd android
just debug                    # debug APK, three ABIs
just release                  # signed only with SAMT_KEYSTORE* in the environment
just check                    # tests, lint, build, project rules, KNOWN GAP list
just install emulator-5554    # refuses anything that is not an emulator
```

No `INTERNET` permission and no cloud backup: saved places stay on the phone.
