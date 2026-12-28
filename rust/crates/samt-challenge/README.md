# samt-challenge

The rules of challenge mode: daily worship tasks, points, streak, badges and
challenges. Pure logic with no clock, no files, no prayer-time calculation and
no user-visible text (only ids).

## Rules

### Tasks

| Id | Points | Target |
|---|---|---|
| `fajr` `dhuhr` `asr` `maghrib` `isha` | 10 each | tick |
| `adhkar_morning` `adhkar_evening` | 10 each | tick |
| `tasbih` `istighfar` | 5 each | 100 (1 to 10000) |
| `wird` | 15 | 2 pages (1 to 604) |

- A task earns its points once, when its count reaches the target. Counting
  down takes them back.
- Any task can be switched off, but not all of them.
- A prayer of today can be ticked only if the caller lists it in `started`.
- Only today and yesterday can be changed. Future days are refused.

### Daily goal

- `light` 40, `medium` 70 (the default), `strong` 100, capped at the points
  switched on. With everything on that is 95, so `strong` means all of it.
- A goal is met when it is above zero and the points reach it.
- Today follows the current settings. Past days keep the settings they had.

### Excused days

- A pause starts today or yesterday and lasts until switched off. The day it is
  switched off is a normal day again. No reason is stored.
- Prayers are hidden and give nothing. Ticks already made stay stored, so a
  pause started for yesterday can take back that day's prayer points.
- Goal: `goal * available_without_prayers / available`, rounded down, at least
  5 and never above what is available. If only prayers are switched on, the
  goal is 0 and the day is neutral.

### Streak and rest days

- Both are worked out from the history every time; no counter is stored.
- The streak counts days in a row that met the goal. An unfinished today does
  not break it. An excused day never does: met it counts, unmet it is skipped.
- Every 7th day of the streak saves a rest day, up to 2 (a third is lost).
- A missed day spends a rest day by itself; the streak is kept but not grown.
  With none left the streak goes back to 0.
- **A day absent from the log (app not opened) is a missed day**, unless it was
  excused. Days before the first recorded one do not count. Days after `today`
  (device date moved back) are ignored, and stay stored.

### Badges and challenges

- Badges at streaks of 3, 7, 30 and 100 days, never taken back.
- `fajr_7`: 7 days in a window of 10. `wird_30` and `istighfar_30`: 30 days in a
  window of 40. Missed days only use up the window.
- Excused days without the task do not use up the window.
- A challenge starts on the day it is started. When completed or ended it can
  be started again, not before.
- Completion follows the history: undoing the deciding tick makes it active
  again, and ticking it back gives no second reward. Ticking yesterday can
  still complete a challenge whose window closed last night.

## API

```rust
let mut state = ChallengeState::from_json(&text)?;   // or ChallengeState::new()
let events: Vec<Event> = state.apply(&now, action)?;  // unchanged on error
let text = state.to_json();
```

`Now { today, started }`: the civil date and the prayers of today whose time has
started.

`Action`, tagged by `type`:

| `type` | Fields |
|---|---|
| `add`, `remove` | `date`, `task`, `amount` |
| `set_settings` | `settings` |
| `start_pause` | `from` |
| `end_pause` | |
| `start_challenge` | `challenge` |

`Event`, tagged by `type`: `task_completed {date, task}`, `goal_reached {date}`,
`badge_earned {date, streak}`, `challenge_completed {date, challenge}`. Each is
returned once; undo and redo stay quiet.

`Error`, tagged by `code`, for example `{"code":"prayer_not_started","task":"isha"}`.
`corrupt` and `unsupported_version` come from `from_json`: keep the file as it
is and do not save over it.

Queries:

| Method | Returns |
|---|---|
| `day_view(&now, date)` | `DayView`: tasks, points, goal, excused, editable |
| `streak(today)` | `Streak`: current, longest, rest_days |
| `path(today, days)` | `Vec<PathDay>`, oldest first, at most 400: `met`, `partial`, `missed`, `rested`, `excused`, `today` |
| `weeks(today)` | `WeekComparison`: this, previous and best earlier week (weeks start Saturday) |
| `badges()` | `Vec<Badge>` |
| `challenges(today)` | `Vec<ChallengeView>`: `not_started`, `active`, `completed`, `ended` |
| `settings()`, `paused_since()` | current settings, start of the pause now on |

Feature `sample-data` (off by default) adds `ChallengeState::sample(today, days)`
for debug builds.

## Stored document

`version` is 1. Unknown fields are ignored (and dropped at the next save). A
missing field, bad JSON or an impossible target is `corrupt`; a higher version
is `unsupported_version`.

```json
{
  "version": 1,
  "settings": {
    "goal": "light",
    "disabled": [],
    "tasbih_target": 100,
    "istighfar_target": 100,
    "wird_pages": 2
  },
  "days": {
    "2026-01-03": {
      "settings": {
        "goal": "light",
        "disabled": [],
        "tasbih_target": 100,
        "istighfar_target": 100,
        "wird_pages": 2
      },
      "counts": { "fajr": 1, "tasbih": 100 },
      "rewarded": ["fajr", "tasbih"],
      "goal_rewarded": false
    }
  },
  "pauses": [{ "from": "2026-01-04", "until": null }],
  "badges": {},
  "challenges": {
    "fajr_7": { "started_on": "2026-01-03", "rewarded": false }
  }
}
```
