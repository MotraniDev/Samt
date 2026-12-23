# Linux parity: the remaining Windows features

Status: ready-for-agent

## Goal
Bring `samt-linux` to feature parity with `Samt.App` (WinUI), phase by phase, each phase built by a swarm of agents.
Windows code is the reference and is **not** changed.

## Phases

| Phase | File | Content | Builders | Depends on |
|---|---|---|---|---|
| 0 | `issues/00-foundations.md` | Format, split big files, per-area strings, window app id | 1 at a time | current work |
| 1 | `issues/01-daily-essentials.md` | Prayer alerts, Friday + location editing, Ramadan, overlay Mute, About + autostart | 5 parallel | 0 |
| 2 | `issues/02-places-and-reminders.md` | City search, calendar reminder editing, delivery + silent pop-up | 3 parallel | 1 |
| 3 | `issues/03-look-and-first-run.md` | Themes, transparency, Diagnostics, setup wizard | 4 parallel | 2 |
| 4 | `issues/04-google-calendar.md` | Google Calendar two-way sync | 3 parallel, then 1 | 2 |

Already done, do not rebuild: tray tooltip with countdown (`scheduler::refresh_tray`), update notice, qibla, Hijri calendar, Adhkar, user Adhan files.
Left out on purpose: self-installing updates (ADR 0004), Windows "Design lab" page.

## Swarm protocol (the lead follows this for every phase)

The **lead** is the main session. It does not build features itself.

0. **Once, before Phase 0:** branch `linux-parity` from the commit that holds the Adhan work (`b06a6cf`, or `master` if merged), and commit this plan folder.
1. **Prepare** (lead or one agent): create the shared contracts listed in the phase file (stubs, fields, enum variants, empty string files). It must compile. Commit on `linux-parity-pN`.
2. **Build** (parallel): one git worktree per builder, made by the lead so the base commit is certain:
   ```bash
   git worktree add ../Samt-worktrees/pN-X -b pN-X linux-parity-pN
   cp -a --reflink=auto rust/target ../Samt-worktrees/pN-X/rust/   # btrfs: avoids full rebuilds
   ```
   Spawn one `general-purpose` agent per task with the prompt template below.
3. **Integrate** (one agent): merge builder branches in the order listed, fix conflicts, run all gates.
4. **Verify** (two fresh agents, in parallel): a **reviewer** (diff against this spec and `AGENTS.md`) and a **tester** (gates, snapshots, acceptance lines). The integrator fixes what they find.
5. **Human gate:** the lead reports, the user runs the phase's live checklist. Only then merge to `linux-parity`; merge to `master` only when the user says so.

Remove worktrees after integration. Never push unless asked. "Run phase N" includes local commits on these branches.

### Builder prompt template
```
You are builder <ID> of SAMT Linux parity, phase <N>.
Work only in <worktree path>. Read AGENTS.md, CONTEXT.md, .scratch/linux-parity/PRD.md
(rules), and task <ID> in .scratch/linux-parity/issues/<file>.
You may edit only the files listed under "Owns" for your task (plus your own new tests).
If you need a change outside them, do not make it: describe it in your report.
Test first for logic in samt-core. Run every gate. Commit on branch <branch>.
Report: what you built, gate output, snapshot paths, anything not done or unsure.
```

## Rules for every agent

**Safety (the user's real SAMT is running on this machine):**
- Never run `samt-linux` from `PATH` or `~/.local/bin`. Never stop or restart `samt.service`. Never edit `~/.config/samt`, `~/.config/omarchy` or `~/.local/share/samt`.
- Run the built binary only headless (`--snap`, `--tree`, `--script`), with `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_RUNTIME_DIR` pointing into a temp folder.
- Never run CLI subcommands (`status`, `test-overlay`, ...) against the real socket.
- No sound, no windows, no real network requests in tests. Never put personal data in a request.

**Project rules:**
- Latin digits `0-9` everywhere (`ensure_latin_digits` / `LatinDigits`).
- Arabic is right-to-left: use `rtl::{Direction, logical_row, align_start}`, never manual child reversal.
- Pure logic goes in `samt-core`, ported from `src/Samt.Core` with its xUnit cases. Inject clocks and time zones.
- `settings.json` stays identical in shape to Windows (camelCase names); unknown fields survive a round trip.
- Respect Reduce motion. Use `CONTEXT.md` vocabulary.
- Every new string exists in ar, en, fr and es. Copy wording from `src/Samt.App/Services/LocalizationService.cs` (and `.FrEs.cs`) when Windows has it.
- Every new screen or state gets a `--scene` and an Arabic snapshot that the builder opens and looks at.
- Keys for new controls follow `area/name` (for scripts).

## Gates (all must pass)
```bash
cd rust
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check --workspace --no-default-features --locked
cargo fmt --all --check                       # after Phase 0
for f in crates/samt-linux/i18n/*/*.json; do python3 -m json.tool "$f" > /dev/null || exit 1; done
bash -n ../packaging/linux/PKGBUILD
# snapshot
cargo run -p samt-linux -- --snap /tmp-dir/x.png --scene <name> --size 560x820
```

## Installing after a phase (only with the user's OK)
Check no Adhan is due soon; back up `~/.local/bin/samt-linux`, `~/.config/samt/settings.json` and the plugin folder; `cargo build --release -p samt-linux --locked`; install; restart `samt.service`; `omarchy restart shell` only if the widget changed.

## Decisions (confirmed by the user, 2026-12-23)
1. The Adhan work is merged into `master`; `linux-parity` starts there.
2. No "Use my location"; city search covers it.
3. Google Calendar stays as the last phase. The user provides the OAuth client file.
4. The setup wizard never shows by itself on an existing install; Settings has "Run setup again".
5. Stop after every phase so the user can try it.
