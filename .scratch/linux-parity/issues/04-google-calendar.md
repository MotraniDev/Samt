# 04 — Google Calendar link

Status: needs-info (needs the user's OAuth client; see below)
Depends on: 02. Order: A, B, C in parallel, then D.

**Read first:** `docs/adr/0003-google-calendar-link-user-reminders.md` and the Google Calendar terms in `CONTEXT.md`. Only user calendar reminders are ever synced. Default off.

## Before starting (user)
- A Google Cloud **Desktop** OAuth client with the Calendar API enabled (`docs/SETUP.md`, "Google Calendar link"). The Windows one can be reused.
- While the consent screen is in "Testing", add your account as a test user. Google then expires the sign-in after 7 days; publishing the consent screen avoids that.
- Put the file at `~/.config/samt/google-oauth-client.json` yourself. Agents never see or commit it.

## Prepare
Contracts only: `trait CalendarApi` (find_or_create, delete_calendar, list_events, create, update, delete), `trait TokenStore`, module stubs `samt-linux/src/google/{auth,api,sync}.rs`, `samt-core/src/google_sync.rs`, dependency `ureq` (bearer tokens must not appear on a `curl` command line).

---

## A — Sync planner and data
**Owns:** `samt-core/src/{google_sync.rs, domain.rs, storage.rs}`, `samt-core/tests/google_sync.rs`, parity fixtures.
**Reference:** `src/Samt.Core/Calendar/GoogleCalendarSyncPlanner.cs`, `Domain/GoogleCalendarLinkModels.cs`, `Storage/SettingsJson.cs` (normalize), `tests/Samt.Core.Tests/GoogleCalendarSyncPlannerTests.cs`.
**Build:** pure planner: whole-event last write wins, delete tombstones kept 90 days, re-link by `samtReminderId`, skip all-day / recurring / untitled with a reason, de-duplicate actions (delete over update over create). Move `googleCalendarLink` and `calendarSyncTombstones` from `extra` to typed fields with the same JSON names.
**Tests:** port every xUnit case; add a parity fixture through `tools/ExportParityFixtures`; Windows settings file round-trips unchanged.

## B — Sign-in
**Owns:** `google/auth.rs`.
**Reference:** `Services/GoogleOAuthClientConfig.cs`, `GoogleOAuthTokenStore.cs`, `GoogleCalendarApiClient.AuthorizeInteractiveAsync`.
**Build:** client config from `SAMT_GOOGLE_CLIENT_ID`/`_SECRET`, else the JSON file (flat or `installed`). Authorization code with PKCE (S256) and `state`, loopback `127.0.0.1:<random>`, browser via `open_url`, 5 minute timeout. Scopes: `https://www.googleapis.com/auth/calendar` and `.../userinfo.email`. Refresh token in the Secret Service (`secret-tool`, secret passed on stdin), else a `0600` file under `$XDG_DATA_HOME/samt`. Never log tokens.
**Tests:** fake token endpoint; wrong `state`; refused consent; expired refresh token.
**Also write:** ADR `docs/adr/0005-linux-google-token-storage.md`.

## C — Calendar API
**Owns:** `google/api.rs`.
**Reference:** `Services/GoogleCalendarApiClient.cs`.
**Build:** calendar named `SAMT` (find, else create). Events list: `singleEvents=false`, `showDeleted=true`, one year back to two ahead, 250 per page, follow pages. Events last 30 minutes, IANA time zone of the active location, private property `samtReminderId` (GUID without dashes). Delete treats 404/410 as done. Base URL injectable.
**Tests:** local fake server: paging, mapping (timed, all-day, recurring, cancelled), errors 401/403.

## D — Sync service and screen (after A, B, C)
**Owns:** `google/sync.rs`, `ui/settings/google.rs`, reminder add/edit/delete hooks in `ui/calendar_view.rs`, `scheduler/mod.rs`, `i18n/*/calendar.json`.
**Reference:** `Services/GoogleCalendarLinkService.cs`.
**Build:**
- Connect: drop old token, sign in, find or create calendar, save link, sync (push local, then pull).
- Background: pull every 20 minutes and after resume; push soon after a local change; "Sync now"; offline changes wait and retry. Never block the UI or the scheduler tick.
- Delete writes a tombstone; edit sets `local_updated_utc`.
- Disconnect: keep reminders, clear event ids and tombstones and tokens. "Disconnect and delete cloud calendar" asks to confirm.
- Status line: time, success or failure, imported/updated/skipped; expired session unlinks with a message.
**Tests:** fake `CalendarApi`: first connect, both-sides edit, delete on each side, offline then online, expired session.
**Snapshots:** `google_off`, `google_linked`, `google_error`.

## Review
An extra security reviewer for B, C, D: token handling, logs, loopback listener, what leaves the device (title, note, date, time only).

## Live checklist (user)
Connect → add a reminder → see it on the phone → edit on the phone → Sync now → delete → Disconnect.
