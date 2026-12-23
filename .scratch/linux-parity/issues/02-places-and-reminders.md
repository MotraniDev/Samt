# 02 — City search and calendar reminders

Status: ready-for-agent
Depends on: 01 (uses the new location form). Merge order: A, B, C.

## Prepare
- `samt-core/src/places.rs` and `samt-linux/src/places.rs` stubs.
- `popup.rs` stub with a second `app.overlay(...)` registered in `main.rs`, its handle passed to `RuntimeController`.
- Delivery contract: `CalendarReminderDelivery` flags already exist in `domain.rs`; none selected means notification.

---

## A — City search
**Owns:** both `places.rs`, `ui/locations.rs`, `i18n/*/locations.json`, `testdata/places/`.
**Reference:** `src/Samt.App/Services/NominatimPlaceSearchService.cs`.
**Build:**
- Core (pure): parse Nominatim `jsonv2` into `{display_name, short_name, lat, lon, time_zone_id, country_code}`. Short name = first and last comma parts, max 80 characters. Drop bad coordinates.
- Time zone (IANA): with a country code, the zone of that country in `/usr/share/zoneinfo/zone.tab` (several → the one whose listed city is nearest); with none, the Algeria box (lat 18.9..37.5, lon -8.7..12.0) → `Africa/Algiers`, else the system zone. No table or country not in it: `dz` → Algiers, `ma` → `Africa/Casablanca`, else as with no code. Only zones `chrono_tz` parses.
- Fetch with `curl` as `updates.rs` does (arguments, no shell): `-G --data-urlencode q=...` to `https://nominatim.openstreetmap.org/search?format=jsonv2&limit=8&addressdetails=1`, `Accept-Language: ar,en,fr,es`, 20 s timeout, size cap, User-Agent `SAMT-Linux/<version> (+https://github.com/MotraniDev/Samt)`.
- Service policy: search only on button press (never while typing), at most one request per 1.1 s, show "© OpenStreetMap contributors".
- Run off the UI thread; show searching, no results, and offline states. A note says the typed text is sent to OpenStreetMap.
- Picking a result adds it (`source = PlaceSearch`) and makes it active.
**Tests:** fixtures for normal, empty, broken JSON, bad coordinates; time zone cases; the rate limiter with an injected clock. The fetcher is a trait; no real request.
**Snapshot:** scene `place_search` with fixed results.

## B — Edit and repeat calendar reminders
**Owns:** `ui/calendar_view.rs`, `ui/settings/calendar.rs`, `i18n/*/calendar.json`.
**Reference:** `src/Samt.App/Pages/CalendarPage.xaml.cs` (day sheet), `UserCalendarReminderPlanner.cs` (planner already ported).
**Build:**
- Tapping a reminder loads title, note, time, repeats, interval into the form; Save updates it (same id); Cancel clears.
- Repeat count 1-20 (default 1), interval 0-1440 minutes (default 5). Normalize time with `SettingsJson::normalize_clock_time`.
- Row text shows `(3× / 5 min)` when repeated.
- Settings card "Reminder delivery": Notification, Sound, Silent window (`calendar_reminder_delivery` flags).
- Set `local_updated_utc` on add and edit (Phase 4 needs it).
**Tests:** edit keeps id; clamping; delivery flags round-trip the Windows strings.
**Snapshot:** scenes `reminder_edit`, `calendar_delivery`.

## C — Delivery and silent pop-up
**Owns:** `popup.rs`, `scheduler/reminders.rs`.
**Reference:** `NotificationHost.cs` (search `CalendarReminderDelivery`), `Overlay/SilentReminderWindow.xaml(.cs)`.
**Build:**
- No flag → notification. Notification flag → desktop notification. Sound flag → play `pre_alert_sound_id` once, unless silent or muted; **never interrupt a playing Adhan**. SilentWindow flag → pop-up.
- Pop-up: overlay in a bottom corner, about 400×220: title, note, time, Close; closes after 12 s; takes no keyboard focus; right-to-left in Arabic. Several reminders queue one after another.
- Special-day reminders stay notification-only.
**Tests:** each flag combination with a fake notifier/player; Adhan playing → no sound; queue order; auto-close with injected time.
**Snapshot:** scene `reminder_popup` (renders the card in the main view, as scene `overlay` does; headless runs draw no overlays).

---

## Live checklist (user)
1. Search "Oran", pick it, check the prayer times, switch back.
2. Add a reminder 2 minutes ahead, repeat 2 times, delivery = all three.
3. Edit it; check the change is kept.
