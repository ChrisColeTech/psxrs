# W-FL60-SAVE — Windows lift, CUSA00575, b2112135

## Phase 1 plan

Inventory both retained Windows `build/play` trees read-only, including the longest routes.
Preserve and hash a complete candidate locally if present. Check the lift test-run marker,
storage and title layout. Add explicit `--save-seed RUN` for a finished local isolated lift
run only. Copy the actual marker and matching save tree to a new private game folder, reject
links, unsafe inputs and mismatches, and record provenance. Keep fresh launches the default.
Stop for lead review if this requires runtime changes.

Expected files: this document, `scripts/play.py`, `scripts/play_preflight.py`,
`scripts/play_lift.py`, `scripts/play_save.py` and `scripts/test_play_save.py`.
CPU only: `py -B -m unittest discover -s scripts -p 'test_play_*.py'` (120 s),
copy/modify/hash checks and `git diff --check`. No device or package operations.
Propose separately granted supervised 02 capture and restore; require actual saved files
and restored controllable movement before claiming a checkpoint.

## Conditional device plan — Dec 13, 13:44 local

37 First Light game roots (35 RETIRE tree, 2 lead) contain no `savedata` and no files
in `data`, `temp` or `download` for CUSA00575. The seven save roots in the lead tree are
four CUSA29604 and three PPSA25646. No eligible candidate. Recomputed `player.out.txt`
and `report.json` SHA256 match FLWIN-BASE:1483–84,1496–97 for both `203914-fl60-discover`
(569.2 s) and `204959-fl60-speed-warm3` (567.1 s), through roof edge 038 and pier 041.
That return does not prove a persistent checkpoint. `060019-looks-qual-b-retry2` has
no save at the canoe rack either. No earliest disk save established.

Lead ledger grant: add only `fl60-save-probe` to `scripts/scenarios.toml` with exact
`fl60-watch` prefix through prompt, Options and settled menu shots, then bounded `watch`.
Test prefix and absence of blind selections in `scripts/test_play_save.py`. Inspect menu
before any resume. Keep strict guard (2 s status, 4 s accepted presents; no discovery).
After tests, pins, session, owner absence, memory, GPU and driver checks, one lift launch:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-save-probe --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 720 --label post-walk-save
```

810 s outer, same-thread scoped system-awake, track child PIDs and PID-owned PrintWindow,
inspect isolated files, events, both cards and process exit. No retry or relink.

## 13:46 — blocked before launch, Windows lift

`front/src/services/test_run.rs:50–78` accepts a nonempty directory with an actual
`psxrs-test-run.txt` marker and locks it. `cli/test_run.rs` keeps shared-path checks;
`lift_run/families.rs:103` selects the private `game/savedata` before environment paths.
No runtime change needed. Verified retained marker SHA256
`69d28742dfc3e146deb2149baf4eef14defe3296461e2e7f5b1c367b00abb5ce`.

`--save-seed RUN` takes one local `build/play` basename. It requires a successful lift exit,
that marker, matching manifest title and test storage, a single `10000000/<title>` tree
with nonempty payload outside `sce_sys`, and rejects links including junctions and hardlinks.
The new game directory receives independent files, empty directories and metadata; rehash
both trees against the preflight inventory before writing the marker last. `run.json`
records origin, title and initial per-file SHA256. No settings, other writable mounts,
shared saves or environment redirects. Default stays fresh. On Mac use the same local
layout, native Python by absolute path, no bus or Windows supervisor. Save portability
and a genuine load remain untested.

The first probe draft's operator `watch` failed the timed-only scenario test. Replaced
with fixed captures, no menu selection or automatic resume. Final 59 steps, 33 shots:
through 030 prompt exactly, then Options 0.3 s, pause/menu/settled-menu at +3/+8/+18 s
plus capture costs. Base strict supervision retained; compared `034900c4`'s optional
near-expiry status poll, no watchdog changes. `py -B -m unittest discover -s scripts
-p 'test_play_*.py'` 120 s bound, 147 passed in 1.845 s, exit 0. Includes simulated
spawn, source hash unchanged after copy mutation, actual junction, hardlink, bad input,
mixed title/user, incomplete runs, copy failure and preflight tests. `git diff --check` clean.

Staged CUSA00575 lift matches lead pins: host pair `ffc2bd0d`, manifest `ebe83ad2`,
image `f3bb72d8`, runner.c `34217976`, 6311 cache bins aggregate `b916ba51` (RETIRE:1136).
WTS session 1 rdp-tcp#7 active, input desktop opened/closed. No owner game or residual
player found; both RTX 5090 controllers OK code 0, 616.92. Latest 153/4101 events
06:16:19–20 local, prior loss. `llama-server.exe` PID 73168 listed on both cards.
02 free 3049 then 3062 MiB, 04 free 826 then 803 MiB. Prior qualified 02
`060019-looks-qual-b-retry2/steps.jsonl` shows 138 MiB at 0.2 s, 3232 at 20.5 s,
6315 at 379.62 s (+6177), 6329 at 400.28 s. Insufficient headroom for this route.
Stopped before awake request or launch. No owned game PIDs, captures or save writes.

Next: lead recheck 02 capacity against the measured delta plus headroom, then grant the
probe above. If a genuine save is found, inspect and hash it first. Separate proposed
restore check (same environment, `$seed` the verified run basename, 210 s outer):

```powershell
py -B scripts/play.py firstlight-title --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 120 `
  --label post-walk-restore --save-seed $seed
```

Inspect title/Continue before choosing any route. A copied tree or title screen alone
does not establish restored movement; require a subsequent controlled gameplay check.
