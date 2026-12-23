# 00 — Foundations (make parallel work possible)

Status: ready-for-human

Why: `main.rs` (2500+ lines), `scheduler.rs` and four string files would make parallel agents collide.
Run the tasks **one after another**, one agent each. No behaviour changes except F5.

## F1 — Format once
`cargo fmt --all` in `rust/`, in its own commit. Add `cargo fmt --all --check` and the `rustfmt` component to `.github/workflows/linux-ci.yml`.

## F2 — Baseline snapshots
Before touching code, snapshot every scene in `main.rs` `spec.scenes` plus the default, into a temp folder. These are the reference for F3 and F4.

## F3 — Split `main.rs`
Target (move code, do not rewrite it):

| New file | Takes |
|---|---|
| `state.rs` | `State`, `Tab`, `mutate_settings`, `sync_palette` |
| `ui/widgets.rs` | `pill_button`, `danger_button`, `section_card`, `small_stepper`, `short_label`, `step_clock_hm` |
| `ui/header.rs` | `header_view` |
| `ui/today.rs` | `today_view`, `prayer_row`, `countdown_hero`, `adhan_now_hero` |
| `ui/locations.rs` | `locations_view` |
| `ui/settings/mod.rs` | `settings_view`, which only composes the cards |
| `ui/settings/{alerts,adhkar,calendar,sounds,updates,appearance}.rs` | one `*_card(s, p) -> El` each; `update_rules` goes to `alerts.rs` |
| `ui/scenes.rs` | all `scene_*` functions |
| `cli.rs` | `handle_cli`, `send_cli_cmd` |

`main.rs` keeps `main()` and `view()`. Also move `adhkar_view.rs` and `calendar_view.rs` under `ui/`.
Done when: gates pass and every snapshot is pixel-identical to F2.

## F4 — Split strings and scheduler
- Strings: `i18n/<lang>/<area>.json` (areas: `common`, `today`, `locations`, `alerts`, `adhkar`, `calendar`, `sounds`, `about`). `i18n.rs` merges them; a duplicate key is a test failure; a new test asserts all four languages have the same key set. Update the CI JSON check.
- Scheduler: `scheduler/{mod.rs, alerts.rs, reminders.rs, adhkar.rs}`. `alerts.rs`: begin/dismiss/mute/test; `reminders.rs`: special-day and user reminder delivery; existing tests move with their code.
Done when: gates pass, snapshots unchanged.

## F5 — Window app id (small bug)
Hyprland reports an empty `class` for the SAMT window, while `packaging/linux/samt.desktop` expects `samt-linux`.
Find how Rune (pinned checkout under `~/.cargo/git/checkouts/rune-*`) sets the Wayland app id and set `samt-linux`. If Rune cannot, write the finding under "## Comments" here; do not patch Rune.
Live check (user): `hyprctl clients` shows `class: samt-linux`.

## Finish
One reviewer agent compares the moves against the old files (no lost code, no changed logic). Update the code map in `CONTEXT.md` stack section if needed.

## Comments

- 2026-12-23: F1-F5 built and reviewed on `linux-parity-p0`. Waiting for the live check (window class `samt-linux`) before merging into `linux-parity`.
