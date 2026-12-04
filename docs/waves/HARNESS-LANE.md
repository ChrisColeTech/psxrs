# HARNESS-LANE — roadmap lane 3 (docs/11 §5.2): S1 → C3 → C1 → C2 → C4

Base main `4710b8f`, branch `wave-harness`, worktree `D:\Projects\psxrs-harness`. Owns
`scripts/play*.py`, `scripts/scenarios.toml`, the scripts tests and this document. Host
instrumentation only where a needed timer is missing, never in `gpu/` (lane 1) or
`os/`/`lift_protocol`/input/shader (lane 2) without asking the lead. Titles: Neptunia
(CUSA29604, `target/packages/neptunia-slots`) and Tetris Forever (PPSA25646,
`target/packages/tetris-slots`), copied from main's packages with robocopy; host built here with
`scripts/build/host.ps1` (no relink, no re-translation).

## Plan (before code)

### S1 — post-P05 profile (GPU grant: bus 04, ≤4 runs, ≤12 min each, one at a time)

1. **Per-frame rows (missing timer).** The host prints only 10-s aggregates (least/median/95%/
   most flip interval). Add one opt-in switch, `PSXRS_LIFT_FRAMES=<csv path>`, in
   `build/src/cli/lift_run` (not `gpu`/`os`): one row per counted guest flip with its end time,
   interval, flip (present) time, and the submits and submit time since the previous flip.
   Independent of `PSXRS_LIFT_PROGRESS`, so a clean run can have rows without detailed timers.
2. **Sustained Neptunia acquisition.** `neptunia-observe` probes once and idles 20 s. Add an
   optional bounded `sustain` loop to observation mode (alternating LLeft/LRight/RRight/Square
   pulses, a capture every few cycles, same frame-content guard); still observation-only, so it
   never promotes a verdict. The active window is then verified by manual review of the
   captures, as the X9-CONTROLS acquisition did.
3. **Profile scenarios** `neptunia-profile` (observe + sustain, frames + progress + sampler on
   the flip thread) and `tetris-profile` (route + watch with frames + progress; state from the
   board observer on captures; game-over ends the window).
4. **Summary:** a frames reader over a window: flips, FPS, median/p95/p99, share >33.34 ms,
   stalls >100 ms, submit ms/frame; combined with the 10-s rows for the phase split, the
   sampler lines for the flip thread, and the metrics CSV for accepted presents and CPU load.
5. Runs: (1) Neptunia profile with sampler, (2) Tetris profile, (3) Neptunia without
   progress/sampler (frames only: clean FPS and instrumentation cost), (4) spare/Tetris clean.
   P05 A/B: `gpu::constants::overlap::SLOTS = 2` is a compile-time constant with no runtime
   switch, so no A/B is possible without a lane-1 change; reported, not built.

### C3 — report fields (CPU only; plan and result)

Merged main `f34fe39` first (merge `52dbc44`; conflict in `graphics_rate.rs`: main moved the
audio line to `graphics_rate/audio.rs` and kept `measure`, this branch routes callers through
`frame_rows`; resolved keeping both moves). Then:

- **PS5 submit counter** (`build/src/cli/lift_run/graphics_rate.rs`, no `gpu/` change): the
  progress `graphics:` line now counts the interval's PS5 command buffers (the `gfx10` times'
  `buffers`, taken once at the interval's end and still printed in the `gfx10` line) among its
  submits: `590 submits (590 of them PS5 command buffers) took 8582 ms …`. Zero now means zero.
  The memory formatters moved to `graphics_rate/memory.rs` (line limit). Per-frame rows still
  count only PS4 submits (a per-frame PS5 count needs a hook in `gpu`; not done).
- **`play_acceptance.py`** (new): every §7.3 label — backend, frame source, presented
  dimensions (first capture's PNG header), present mode (**not logged by the host**: `gpu`
  picks MAILBOX, IMMEDIATE, FIFO; a log line is lane 1's), route state, controls used (press
  counts in the window), guest flips vs accepted presents, errors, skipped draws (draw-survey
  lines, whole run), cache-hit skipped reads (watch-check `skipped`), submits and PS5 buffers,
  machine load and player CPU, device bus — plus the §7.4 per-frame verdicts (median, p95,
  p99, >33.34 ms share, >100 ms stalls, slowest rolling 60 s, computed from `frames.csv` rows over
  the verified active intervals; the rolling window never spans a gap between intervals) and
  the **audio verdict** from main's per-device lines: every device 0 underruns since open and
  |drift| ≤ 50 ms at the window's end; no device line → verdict `None`. In `report.json`
  (`acceptance`) and `report.md`. Progress-row windows use the host's progress clock (starts at
  the first import, ≈1 s after spawn); per-frame rows are aligned exactly.
- **Report budget:** contact sheets are now a separate step after the verdict
  (`play_report.write_sheets`, 120 s budget); a sheet failure or timeout is `sheets_status`,
  never a verdict. The verdict step keeps its 60 s.
- **GAME OVER:** `play_board.end_screen` classifies the summary (five centred text lines at
  rows 348/474/558/642/726 with dark gaps, no board border) and the sinking gray board (rows
  996–1050 bright) as `game-over`. Calibrated on S1's T1/T2 end screens **at 1/3 scale
  upscaled** (the full captures were already deleted): 4 end frames → game-over, 3 play frames
  → play. Recheck on the first C1 run's full-size captures.
- **Test-run only:** already enforced — lift always starts `play … --test-run` (asserted in
  `test_play.py`); native refuses anything but headless (`play_native.preflight`); the shell
  runs no title.

Tests: `test_play_acceptance.py` (3: every label from its source, audio pass/fail/None,
interval selection and gap-free rolling), `test_play_board.py` (+1 with 4 sub-cases),
`test_play_trust.py` (sheet failure is not the verdict; slow sheets never fail a clean verdict),
`test_play.py` (sheets as a second step), Rust `ps5_command_buffers_are_counted_as_submits`.
Full Python suite 167 passed; `cargo test -p cli` all passed; clippy `-D warnings`, fmt, style.

- **Close order (G40):** main's `close-order <unix s> <thread>: <event>` lines are lifecycle,
  not faults (`play_progress.fault` is now the one fault predicate for every reader). New
  `play_close.py` lists them in the report and `play.py summary`, and gives the G40 verdict for
  the quit: presentation detached before DestroyWindow **by stamp** (two threads write these
  lines), no failed step (detach/present/close failed, `destroyed false`), and no surface error
  anywhere in the output; no lines → `None`. A surface error on its own line still counts as
  a runtime fault. Tests: `test_play_close.py` (3).

### C1 — Tetris strict active route (plan and CPU result; GPU run pending)

**G41 diagnosis (from source and S1, before a run):** in X9-CONTROLS's run the +8 transition
spanned 163.6 → 166.1 s between captures; gravity alone cannot land a second piece from the top
in 2.5 s of play (S1: ~3.6 s a piece), so the second landing needs a second hard drop. The
probe holds `Up` 0.15 s (~8 frames at 55 fps); if the next piece spawns while `Up` is still
held, the game may take it as a second hard drop (**input repeat across the spawn**). Capture
latency alone would not add cells. Test in the run: drops 1–4 keep the 0.15 s hold, the rest
use a 0.05 s tap; each drop records hold, expected vs observed cells and exactness. Input
repeat predicts mismatches only at 0.15 s. If 0.05 s drops are still double, the cause is
elsewhere (pipe or game), and that is reported.

**Built:** `play_tetris_model.py` (landing, clears, four-feature evaluation (height, lines,
holes, bumpiness), rotation counting and direction), `play_tetris_play.py` (per piece: observe
→ best placement → rotate (direction learned from the first press) → shift → hard drop →
verify the whole board against the model, lines included; bounded corrections; one hold
(`L1`, then `R1`) verified by the HOLD box filling; game-over ends the sample and fails the
gate). `tetris-sustained` scenario (route, then 330 s of placement, frame rows, a capture per
observation). `sustained_verified` is true only when the budget completed with pieces placed,
every landing exact and no game-over; `play_result` fails the run otherwise. Probes are kept.
Tests: `test_play_tetris.py` (5: a simulated board clears lines, holds and passes; a long-hold
double landing is a mismatch and short holds are exact; game-over fails the gate; model).

**Unproven until the run:** the HOLD box sample points and hold button; tap length 0.05 s being
seen by the game at its frame rate; capture cost per observation (S1: PS5 captures stalled the
guest 2–5 s at a 5-s cadence); the GAME OVER classifier on full-size frames. Score is not read
(no digit reader); line progression comes from verified board clears.

### Granted runs 2026-12-03/04 (bus 04): lane 1 Tetris A/B and C1

Single runs each, test-run, `tetris-ab` (route + watch, frame rows + progress, a capture every
15 s). The A/B tests **lane 1's whole merge** (`5ed61d1`: P07a, P07b, P06, G35, close order),
not S2/S4 alone. Before host `a61fc42f…` = `dba8d67` + the frame-row instrumentation only
(`aa3dbdf` crates, applied in a detached checkout under `target/ab-before`); after host
`a468abcf…` (`1e1e3b2`). Same package `986b73a3…`. Windows from the board classifier on
captures (first `play` to the last `play` before `game-over`).

| | Before (23:48) | After (23:59) |
|---|---|---|
| Active window | 144.6–251.7 s | 142.4–248.6 s |
| **Machine load in window** | **33% mean, 14–86%** | **6% mean, 6–7%** |
| Flips / fps; presents | 5,005 / 46.8; 46.8 | 6,238 / 58.8; 58.7 |
| Median / p95 / p99 / max ms | 18.0 / 22.1 / 65.7 / 2,692 | 17.0 / 18.1 / 18.6 / 23.2 |
| >33.34 ms; stalls >100 ms | 1.7%; 31 | 0%; 0 |
| Alone batches / frame (waited ms) | **12.0** (1.58) | **1.0** (0.76) |
| Target-shown waited ms / frame | 1.29 | 0.68 |
| gfx10 buffer / draws / flip ms per frame | 16.9 / 14.9 / 1.84 | 14.4 / 12.8 / 1.44 |
| Present (host flip call) ms, mean / p95 | 0.47 / 0.56 | 0.73 / 1.96 |

**The load differs a lot between the two runs, so no FPS or frame-time gain is claimed.**
Load-independent counts: alone batches 12 → 1 per frame (P06 does what it says); exposed
waits 2.9 → 1.4 ms/frame. The host flip call got slower (0.47 → 0.73 ms, p95 0.56 → 1.96)
while gfx10's nested flip time fell (1.84 → 1.44); unexplained, lane 1 to look. After run:
**G40 closed by this quit** (close-order: detached before DestroyWindow, no surface error);
audio 0 underruns, drift 0.0 ms. The before host has no close-order lines; its audio line
shows 114 underruns and −22 s drift at the end (whole-run diagnostic window, heavy load).
PS5 submits counted: 31,417 command buffers in the after run.

**C1 run (00:10:45–00:14:45): the route failed, so no placement happened.** The `Square` press
on the menu (82.8 s) was acknowledged, but the library screen never came (`074-library.png`
still shows the menu); frames stalled briefly near the press (status fps 0.0 at 91.5 s). The
route does not retry by design, so the run stopped at 147 s, player exit 0, no fault, G40
closed again. G41 and the sustained policy are **not tested**. GAME OVER classification was
confirmed on full-size frames in both A/B runs (`066`/`067-watch.png` → `game-over`).
Fix found: the acceptance `dimensions` took the first capture (the player's 1280×720 page);
it now takes the most common capture size (1920×1080 on these runs).

### Route press retry (lead-approved after the C1 run)

`play_screens.drive`: when a step's screen does not come within its wait, and the previous
step's screen still matches **twice** (the same two-match rule, settle 0), that previous press
is sent once more, then the awaited screen must match twice again. One retry per press; never
for the first screen or the skip dialog; any other miss keeps the original failure.
Every retry is recorded in `route_result.retries` (step index, screen, press, time, awaited
screen) and said as `RETRY PRESS …` in the report's route section. Tests:
`test_play_route_retry.py` (4: retried and recorded, second miss stops, no retry unless the
earlier screen still shows twice, first screen never retried); `test_play_trust.py` updated.

### C2 — Neptunia strict combat (CPU part; checkpoints unfilled)

The X9-CONTROLS strict design compared each action's after-frame with a fixed after-image,
which cannot hold in a moving fight. C2 instead separates **state** from **response**
(`play_combat.py`, external reviewed manifest `neptunia-combat.json`, not written here):

- **Combat state:** tutorial overlay gone and every reviewed static HUD checkpoint (portrait
  panel, objective line, minimap frame — regions to choose from S1-style captures) within its
  limit (≤8).
- **Response:** in the action's declared localized region (`move` for both sticks, `camera`,
  `attack`, optional `enemy`), before and after differ by at least the calibrated
  `min_change` (> 8, twice a HUD limit), and the HUD still matches afterwards, so a loading
  screen, menu or overlay never counts. Region samples are kept in memory per capture, not in
  activity.json.
- **Sustained cycles** (`play_sustain.strict`): after the four strict probes, the S1 cycle
  (left, camera, attack, right, attack, camera) for `sustain` seconds with every action proved;
  a missed response is a mismatch; the encounter ending (HUD gone) ends the sample. Either
  fails `sustained_verified`. Scenario `neptunia-combat` (300 s of cycles, frame rows).
  Preflight refuses it until the manifest exists and is reviewed (inconclusive, nothing
  started).
- **Still needed (GPU, later):** one observation run to capture full-size HUD and action
  frames; then choose regions and `min_change` from those, review, write the manifest outside
  the repo. No values were invented here. **Lead decision:** the change-based response
  proof replaces X9-CONTROLS's after-template rule; accept or return.

**No-input baseline (lead condition, accepted design):** fights animate by themselves, so each
action is proved by `play_sustain.proved`: a capture, the same interval without input
(hold + 0.55 s, the pulse's own length), the before capture, the pulse, the after capture.
`Combat.measure` passes only if the region's change over the action reaches `min_change` AND
exceeds the no-input change by the manifest's calibrated `margin` (> 0, required); the HUD
must match in all three frames. `Combat.response` without a baseline now refuses. Each
action records change, baseline, minimum and margin, and the report's controls table shows
`change / baseline (min, margin)` beside every response. Directional movement (minimap shift
in the pressed direction) is **not** checked: it needs its own calibrated minimap region.
Calibration material: scenario `neptunia-calibrate` (observation only, frame rows) captures
every cycle action as a no-input/action triple for 240 s; regions, minimums and margins are
then chosen from those captures by review. Test added in `test_play_frames.py`.

Tests: `test_play_combat.py` (5: manifest absent/unreviewed/incomplete/weak refused; HUD gates
the state and only a localized change above the minimum counts; preflight refusal; proved
cycles pass the gate; a mismatch or the encounter ending fails it). Full suite 184 passed.

### Granted runs 2026-12-04 01:07–01:18 (bus 04): C1 rerun, C2 calibration

**C1 (`tetris-sustained`, 01:07:06–01:15:34, player exit 0, no fault, G40 closed by the quit).**
Route 8/8 with **no retry needed** (`retries: []`). Sustained placement from 162 s to 366 s:
**34 pieces placed, 9 line clears verified by the model; the game showed LINES 10, LEVEL 2,
SCORE 1,902 at 3:11 game time** (gravity-only play topped out at ~1:50). **Hold = `R1`**
(verified by the HOLD box filling; `L1` did nothing visible). Verified active intervals cover
most of 162–365 s. The policy did not top out; it stopped at 366 s because the board read
`unknown` for 8 s.

- **G41 cause (resolved; harness, not input):** landings were not exact in 23 of 34 drops,
  at the 0.15 s hold (2 of 4) **and** the 0.05 s tap (21 of 30) alike, always with *more*
  observed cells than expected (e.g. 26 vs 4). The captures show the hard drop's fading
  colour **trail** above the landing (`072-sustain_landed.png`), which `play_board` read as
  settled cells. Input repeat would only affect long holds; it doesn't. Fix:
  `Player.settled_view` re-captures after a drop until two captures agree on the settled
  cells (≤3 extra looks).
- **Why it stopped:** Time Warp's dark patterned tiles (48, 98, 48) and brightened cells
  (227, 209, 145) were not colours, so pieces resting on them looked floating → two floating
  pieces → `unknown`. `colour()` now reads them as `tile` / `pale` (occupied); 90 of the run's
  105 sustain captures now classify `play`; the rest are trail/countdown frames that the
  waits handle. Test added.

**C2 (`neptunia-calibrate`, 01:15:51–01:17:57): no calibration material.** At the title
(107 s) the Cross press was acknowledged but its **release reply was lost** during a frame
stall (status fps 0.0 at 102 s; the release had a 0.5 s budget), and the route stopped by
rule. Player quit cleanly (close order correct). The retry did not fire (it covers a missing
screen, not a lost release). Fix: route releases get 2 s and one re-send (idempotent).
Lane 2's title press that did not advance is the case the retry covers; it did not occur here.

### Before the reruns (lead, 2026-12-04)

- Release re-send test: `test_play_release.py` (3: a lost reply is re-sent once with 2 s; two
  lost or a rejected reply still stop; an answered release is not re-sent).
- Merged main `958b7a3` (includes `59993cf`: S7 cuts, S7a/S7b, present fixes) as `04ab806`;
  fmt, clippy `-D warnings`, `cargo test -p cli` all pass, Python 190 OK. Host rebuilt:
  `baf13666…` (`04ab806`, clean).
- Worktree package copies relinked against it (`psxrs-build relink --outdir … --priority
  below`, 2 s each, kept objects 155/192, no re-translation): Tetris image `986b73a3…` →
  **`9fd224eb7c81c21ee530e723e2c002d479ce8d855f915a47a71d107d7e0df77b`**, Neptunia
  `09ce5872…` → **`65ccafaedf03651685172f5913a38b11946865e0e66c0a3e45a338d00336ca89`**; runner
  in both = the host. Scenarios still pin the old hashes, so the reruns pass
  `--image-sha256`.

### Granted runs 2026-12-04 01:49–02:04 (bus 04, merged host `baf13666…`, relinked copies)

**C1 (01:49:49–01:53:20): no placement.** Route 8/8, no retry, no release re-send needed.
The first look gave the countdown 8 s and saw only `2` and `GO!` (two captures, 5 s apart,
machine load 80%), so the run stopped before the first piece. Player exit 0, no fault, G40
closed. Fix `9c50fea`: up to 30 s for the first piece (sim test with a 12-look countdown).
Exact landings, the full 330 s and the G41 fix remain **untested live**.

**C2 calibration (01:53:45–02:03:49): completed, 24 no-input/action triples** (move_left 4,
move_right 4, camera 8, attack 8), route 6/6 with no retry, G40 closed, no fault. Kept for
calibration: `build/play/20261204-015345-c2-neptunia-calibrate` (147 captures; delete after
C2 calibration). Region statistics (mean absolute difference, `play_observe.region`):

| Candidate | Result |
|---|---|
| HUD "static" regions (objective text, duties banner, control hints, portrait) vs one frame | median 12–18, max 31–59: semi-transparent panels over the moving world; **no limit ≤ 8 holds** |
| camera, world band `[0.25, 0.05, 0.5, 0.3]` | action > baseline in **8/8** (margins 6.7–39.2); action 35.5–52.1, baseline 0.4–38.9 |
| move_left / move_right, same band | 3/4 and 4/4 (one −7.3) |
| attack, any region (player, around, world, minimap, ground) | no separation (mean margin −2.3 to +8.5, signs mixed) |

**Proposal for review (not installed):** camera `world [0.25, 0.05, 0.5, 0.3]`, `min_change`
30, `margin` 5 (passes 8/8 here). The rest cannot be calibrated with region difference:
(1) HUD checks need a text mask (compare only pixels bright in the reference glyphs);
(2) movement needs direction (horizontal shift of the world band, or the minimap arrow);
(3) attack needs a hit signal (damage numbers / hit-spark colour count near the player).
These are CPU changes against the kept captures; no new run is needed to try them.

### C2 measures against the kept captures (lead-approved, CPU)

Evaluated on the 24 triples of `20261204-015345-c2-neptunia-calibrate` (scratch scripts outside
the repo; only `play_combat` code is used for the HUD and camera figures).

- **HUD text mask — works, built.** `play_combat.glyphs`: with `mask` set, a HUD check
  compares only the sample pixels whose every channel is ≥ `mask` in the reference (≥20
  pixels required). Candidates `objective [0.02,0.155,0.12,0.04]`, `duties
  [0.06,0.055,0.22,0.035]`, `name [0.02,0.72,0.05,0.22]`, mask 190 (173/227/243 pixels):
  **combat frames ≤ 0.36** on all three (86 frames incl. probes); **every non-combat frame
  ≥ 10.65** on at least one (60 frames: notices, title, story, skip dialogs, tutorial, white
  transitions; the closest is the white notice frame). Test added (mask ignores the world
  behind the glyphs; a too-sparse mask is refused).
- **Camera — works (accepted values).** `world [0.25,0.05,0.5,0.3]`, `min_change` 30, `margin`
  5: 8/8 camera actions pass through `Combat.measure` (change 35.5–52.1 vs baseline 0.4–38.9).
- **Directional movement — does not separate; not built.** Horizontal shift of the world band
  (column-profile alignment, ±40 samples): LLeft 0/0/0/+3, LRight 0/0/−32/−22 (base intervals
  0 to ±10). The camera follows the player, so the world rarely shifts on a move. (Camera
  itself: RLeft +23..+40 in 4/4, RRight in 1/4.)
- **Attack hit signal — does not separate; not built.** Bright warm / white pixel count near
  the player (`[0.3,0.15,0.5,0.65]`): the after-minus-before count beat the base-minus-before
  count in only 4/8 attacks (one baseline swing of +370 from an effect already on screen).

**Proposed manifest for review (not installed):**

```json
{"reviewed": true,
 "hud": {"objective": {"file": "combat/hud.png", "region": [0.02,0.155,0.12,0.04], "limit": 3, "mask": 190},
         "duties":    {"file": "combat/hud.png", "region": [0.06,0.055,0.22,0.035], "limit": 3, "mask": 190},
         "name":      {"file": "combat/hud.png", "region": [0.02,0.72,0.05,0.22], "limit": 3, "mask": 190}},
 "responses": {"camera": {"region": [0.25,0.05,0.5,0.3], "min_change": 30, "margin": 5}}}
```

`combat/hud.png` would be `074-calib_before_move_left.png` from the kept run, copied under
`%LOCALAPPDATA%\psxrs\references\neptunia\` after review. `play_combat.load` still requires
`move` and `attack` responses, so **this manifest is refused as incomplete**: strict C2 cannot
pass until movement and attack have a signal that beats the no-input baseline. Options for
the lead: player-relative displacement against the ground (needs feature tracking), the
minimap's enemy dots relative to the player arrow, damage-number glyph detection, or the
enemy HP bar; or accept a C2 gate on HUD + camera + issued inputs only (weaker; owner rule
says no inference from issued commands alone).

### C2 movement (minimap) and attack (HP bar / damage numbers) on the kept captures

- **Minimap movement:** enemy-dot centroid (orange pixels inside the minimap circle, centre
  (1755, 169), radius 105) relative to the player arrow at the centre. Displacement magnitude
  over the action vs the no-input interval: LLeft 16.1/4.6, 45.8/15.2, **3.4/12.3**,
  45.7/0.1; LRight 25.6/6.3, **12.8/11.1**, 48.6/10.2, 37.9/1.6 → beats the baseline by ≥ 5 in
  **6/8**. **Direction is not checkable:** the minimap is north-up (fixed N), so "left" on the
  stick maps to a minimap direction only through the camera heading, which nothing reads yet
  (x-sign agrees with the pressed side in 6/8, by chance or heading). Does not separate.
- **Attack:** **no enemy HP bar is on screen** in any of the 24 triples (no lock-on was
  pressed). Damage numbers appear in 6/8 after-frames and 1/16 base/before frames (manual
  look), but a pixel-colour count conflates them with white enemy bodies and slash effects
  (4/8). Digit templates would need 0–9 crops; this run shows only some digits.
- **Neither is built.** Proposed run: `neptunia-calibrate-hits` (observation only, frame rows):
  per cycle L2 lock-on (to bring up the target's HP bar, if lock-on shows one) before three
  attacks, and four move pairs; ≈270 s → about 10 cycles: ~30 attack and ~40 move triples,
  plus lock-on frames. A scenario `cycle` override (`play_sustain.cycle`, tested) makes this a
  scenario, not code. The camera heading for the minimap direction needs a separate decision
  (e.g. read the minimap's view cone, if it has one, from the new frames).

### C2 movement built: minimap displacement (lead: no direction check)

`play_minimap.py` + `play_combat` response `type: minimap` (`centre`, `radius`,
`min_change`, `margin`): the enemy dots' centroid relative to the arrow at the centre; the
response is its displacement over the action, which must reach `min_change` and beat the
no-input displacement by `margin`; a frame with no dots measures nothing (fails, says why).
Through the real `Combat.measure` on the kept move triples with `centre [1755,169]`,
`radius 105`, `min_change 15`, `margin 5`: **6/8 pass** (16.0/4.6, 25.7/6.3, 45.8/15.3,
48.6/10.1, 45.7/0.2, 37.9/1.7); fails 12.7/11.1 and 3.5/12.2 (not yet known whether the player
moved there). Test added. Values are proposals; `neptunia-calibrate-hits` adds ~40 move
triples to confirm or tune them, and the attack signal still has none.

### Granted runs 2026-12-04 03:08–03:29 (bus 04, host `baf13666…`, relinked copies)

**C1 (`tetris-sustained`, 03:08:29–03:18:08): every landing exact.** Route 8/8, no retry.
Sustained placement 149.8–434 s: **30 pieces, 30/30 drops exact** (0.15 s and 0.05 s holds),
**10 line clears verified**, Hold on `R1` verified, verified-active intervals over most of it.
**G41 is fixed** (the settle look removed every phantom landing). It stopped at 434 s, 285 s
into its 330 s budget, not by top-out: **Time Warp opened a retro era** (a Game Boy-style
LCD board, "17 CLEAR A DOUBLE"), which `play_board` does not read, so the board went
`unknown` and the strict run ended as inconclusive. Player exit 0, no fault.
Consequence: Time Warp Score Attack cannot give a 600-s sample with a modern-board reader
alone; either read the warp eras or choose a mode without warps (C4 looks at other modes).

**C2 hits (`neptunia-calibrate-hits`, 03:18:18–03:28:38): completed, 27 triples** (attack 9,
lock_on 6, move_left 6, move_right 6; fewer cycles than planned, captures ~2 s each), no
fault. Kept: `build/play/*-c2-neptunia-hits` (with the earlier calibrate folder, until the
manifest is reviewed).

- **Lock-on shows the target's HP bar:** a red bar under the locked enemy's name with a
  chevron, in 5 of 6 lock-on after-frames. It follows the target on screen.
- **Attack via the bar:** a longest-red-run locator sees clear drops in some attacks
  (135 → 72, 71 → 34 px) but is confused by red scenery (constant 195–197 px runs) and by the
  bar moving; several attacks visibly miss. **Not built.** Next (CPU, these captures): find
  the bar from the lock-on chevron below the name and measure its red fraction; and because
  swings miss, gate attack on "at least one proven hit (bar drop beating its baseline) per N
  attacks" rather than every press — a lead decision.
- **Movement (minimap) confirmed:** 12 new move triples, displacement vs no-input:
  24.1/10.8, 55.2/20.5, 52.3/22.4, 35.9/15.9, 51.5/8.4, 48.7/8.1, 9.5/0.0, 29.2/2.0,
  41.1/14.4, 18.1/5.8, 50.2/24.2, 20.5/5.5. With min 15 / margin 5: **11/12** (the 9.5 move
  misses the minimum); with **min 9 / margin 5: 12/12** here and 6/8 on the first set
  (18/20 overall). Proposed: `min_change 9`, `margin 5`.

### C2 attack built: lock-on HP bar, periodic gate (lead decisions 2026-12-04)

- `play_hpbar.py`: the locked target's bar is a red run whose left end + half the full width
  sits over the cream lock-on chevron (20–75 px below); its red length over the full width
  (197 px) is the HP fraction. Red scenery without a chevron is ignored.
- `play_combat` response `type: hpbar`: a lock-on is proved by the bar appearing; an attack
  by the bar's drop beating the drop over its no-input interval by `margin` (≥ `min_drop`);
  a bar gone after the attack while the minimap loses ≥ `defeat_dots` enemy-dot samples is a
  **defeat**. Minimap centroids now carry their dot count.
- `play_combat_cycle.py` (strict sustained C2): each cycle = lock-on, three attacks, move left,
  camera right, move right, camera left. Moves/camera proved per press; the cycle's attacks
  proved together (one hit or defeat, after a proved lock-on). Over the sample the locked HP
  must fall by `progress_drop` in all, or an enemy must be defeated (`progressed`);
  `sustained_verified` requires it. The strict probes skip the single attack (cycles prove it).
- Kept hits triples, `fraction()` per lock-on/attack (base, before, after): lock-ons found
  the bar in 4/6; attack drops 0.995→0.964, 0.142→0.091, 0.685→0.365, 0.36→0.137 (hits),
  0.36→gone (likely a defeat), and misses at full HP (1.0→1.0); target switches show as rises
  (0.066 → 0.68 on lock-on). By the cycle rule: cycles 1, 2, 3, 5 proved; 4 (no bar at all)
  and 6 (bar lost before the attack) fail. The full-manifest pass through `play_combat` was
  stopped for the quiet window and will be finished before the manifest is final.
- Tests: `test_play_combat.py` (HP bar found by its chevron, a hit beats its baseline, a
  drift does not, lock-on needs the bar), `test_play_combat_cycle.py` (one hit per cycle
  proves it; a defeat counts; misses, no progress, a failed press or the encounter ending
  fail). Python suite 196 OK.

**Proposed full manifest for review (not installed; HP bar values from this evaluation):**

```json
{"reviewed": true,
 "hud": {"objective": {"file": "combat/hud.png", "region": [0.02,0.155,0.12,0.04], "limit": 3, "mask": 190},
         "duties":    {"file": "combat/hud.png", "region": [0.06,0.055,0.22,0.035], "limit": 3, "mask": 190},
         "name":      {"file": "combat/hud.png", "region": [0.02,0.72,0.05,0.22], "limit": 3, "mask": 190}},
 "responses": {
   "camera": {"region": [0.25,0.05,0.5,0.3], "min_change": 30, "margin": 5},
   "move":   {"type": "minimap", "centre": [1755,169], "radius": 105, "min_change": 9, "margin": 5},
   "attack": {"type": "hpbar", "rows": [100,800], "shortest": 12, "full_width": 197,
              "chevron_below": [20,75,25], "chevron_pixels": 6, "min_drop": 0.03,
              "margin": 0.02, "progress_drop": 0.2, "defeat_dots": 6}}}
```

### C2 manifest approved and installed (2026-12-04)

Lead rule added and built (`da16119`): a lock-on without a bar is a **no-target** cycle (no
attacks; `play_approach` presses the left stick toward the nearest minimap enemy, learning
the minimap-to-stick quarter turn from whether the dot got closer; the press is navigation,
never a proved response); more than a third no-target cycles fails ("couldn't engage");
every targeted cycle must pass the attack rule; whole-sample HP progress or defeat stands.

End-to-end through `play_combat` with the approved manifest on the 27 kept hits triples:
every frame `play` (masked HUD); **moves 12/12**; lock-on found the bar 4/6 (2 no-target);
targeted cycles: hit 0.031, hit 0.051, hit 0.32 + a defeat (bar gone, fewer minimap dots),
and one where the bar was lost before the attack (fails) → 3/4 targeted cycles pass;
no-target 2/6 = exactly the one-third cap. Camera: 8/8 on the first set (no camera actions
in the hits cycle). Python suite 199 OK.

Installed (outside the repo): `%LOCALAPPDATA%\psxrs\references\neptunia-combat.json` and
`combat\hud.png` (sha256 `f8a3c140…`, capture 074 of the first calibration run);
`neptunia-combat` preflight accepts it (12 references). Both calibration capture folders
deleted.

### C4 — plan (run pending the GPU queue)

Tetris Time Warp's own mode list (sources: the Netflix *Tetris Time Warp* help page and GOG
reviews of *Tetris Forever*; to be confirmed in-game): **Score Attack** (endless, warps on —
what C1 used), **Modern Marathon** (150 lines, **no Time Warps**, modern board, Hold),
**1989 Marathon** (150 lines, no warps, 1989 board), a 3-minute Time Attack (warps stop the
clock), plus 40-line variants added later. Modern Marathon is the candidate for the §7.4
600-s sample on one board style (with its own baseline). Scenario `tetris-modes`: route to
the game-type list, capture every entry (Down ×5), take the second entry (expected Modern
Marathon), its setup, then the C1 policy for 400 s; records the first stop, if any.

### C4 run (`tetris-modes`, 03:58:08–04:06:45, bus 04, single run)

**Game-type list (captures 057–062):** Time Warp Score Attack ("highest score in Tetris Time
Warp"); 3-Min. Time Attack ("freeze the clock … with Time Warps"); **Modern Marathon ("Clear
150 lines in a traditional Marathon without Time Warps")**; 40-Line Attack (warps stop the
clock); 1989 Marathon (150 lines, no warps, "locked in the era from 1989"); 1989 40-Line
Attack. Modern Marathon is the **third** entry, not the second: the run started
**3-Min. Time Attack** (setup: START, LEVEL 1–9, MUSIC).
**Placement there:** 168.9–373.8 s, 22 pieces, **22/22 exact landings**, 6 lines, Hold `R1`,
modern board throughout (no warp appeared in those 3 minutes). **First stop:** the mode's own
end, "TIME ATTACK COMPLETE — LINES 6, SCORE 1,104, LEVEL 1" (read as `unknown`, so the run
ended inconclusive; not a fault). Player exit 0. Modern Marathon itself is **not yet run**.
Fixed: `tetris-modes` now takes Down ×2; new `tetris-marathon` scenario goes straight to
Modern Marathon for the §7.4 sample.

**End-of-mode state (lead, CPU):** `play_board_end.summary` reads the end summaries as
centred light text lines (4–6 lines, each ≤ 33 px tall, ≥ 20 px apart, no board border): a
short title (≤ 260 px, "GAME OVER") is `game-over`, a long one ("TIME ATTACK COMPLETE",
~366 px; a Marathon completion screen is expected to be long) is **`complete`**. The fixed
GAME OVER rows and the sinking-board rule stay first. Checked on the 1/3-scale upscaled
TIME ATTACK COMPLETE and GAME OVER frames (complete / game-over / game-over ×3, play ×3);
full-size recheck on the Marathon run. A `complete` observation ends the sustained sample
without an error (`stats.completed`), never as a pass when shorter than its budget. Tests in
`test_play_board.py` and `test_play_tetris.py`. Python 201 OK (one known timing-sensitive
subprocess test failed once under load and passed on rerun).

### Standard changed (owner, docs/11 §1, `afebd96`)

Playable = past the intro into controllable gameplay, a few minutes of real movement at 60 fps,
a correct picture, no crash, on the real build with the owner's settings (the nxrs standard).
Stopped: strict C2 proofs (HP bar / minimap calibration), 2×600 s sessions, percentile and
rolling-window gates, audio drift gates. Already merged code stays; nothing more is built on
it. Remaining: simple routes with a few minutes of real movement, a screenshot every 5–10 s and
an fps readout — `tetris-play` (= `tetris-marathon`, Modern Marathon placement, a capture
per observation ~every 2 s) and `neptunia-play` (= `neptunia-frames`: route, tutorial close,
the move/camera/attack loop with a capture per ~5–11 s cycle, no proof gates). Fps readout:
the harness's 10-s status lines (`fps`), frame rows and the report's acceptance fps.
Test-run windows are now visible (taskbar button, never focused; `25c800b`).

### `tetris-play` (04:24:58–04:36:29, bus 04, host `2ca9cad2…`, window visible, single run)

Modern Marathon, placement 138.5–555.9 s (the whole 420-s budget): 48 pieces, 18 lines,
LEVEL 2, game time 0:18 → 6:57; 1 landing mismatch of 48. **Board stayed modern** ("MODERN
MARATHON" in every inspected frame; no warp). **48.3 fps** over 415 s of movement (20,024
guest flips; presents 48.3), median 20.5 ms, p95 22.6, p99 25.3, max 79 ms, no stall > 100 ms;
machine load 17% (14–32%). No crash: player exit 0, no runtime fault, clean quit.
Screenshots: `build/play/20261204-042458-tetris-play/game/captures/070-sustain_moved.png`,
`170-sustain_settled.png`, `288-sustain_landed.png` (kept for the owner).

**Capture cost (frame rows of this run, 228 captures in 140–555 s):** a capture's
request-to-reply is 109 ms (median), but the guest's worst frame around it is only **5.4 ms
over the 20.5 ms median** (p90 8.9 ms, max 58.8 ms). Captures are ~1.8 s apart, so only
4.0 s of frames lie more than 1 s from any capture: those run at **47.97 fps**, median
20.5 ms — the same as the whole window (48.25 fps). So the 48 fps here is **not** capture
stalls (unlike T1's 2–5 s PS5 stalls at 30% load); the whole movement window ran at ~20.5 ms
frames. Different from T2 (57.9 fps, 15-s captures, Time Warp Score Attack): mode, capture
rate and harness pipe traffic all differ, so the cause is unproven from this run.

**Correction (lead, 2026-12-04):** Tetris Modern Marathon really runs at about **20.5 ms a
frame (≈ 48 fps)** under this route; captures cost only about **5 ms** each and do not explain
the gap to 60. The earlier "capture cadence" reading of the 48.3 fps is withdrawn.

**Route change (CPU, not yet run):** there is no lighter board source than a capture (the
pipe's `status` has counters, not the board). `tetris-play` now sets `lean = true`: no
capture after a shift and one rotation round (one capture), the landing's exact cells prove
both (a `lateral` action is recorded from the landing). Per piece ≤ 3 captures (rotated,
landed, settled) instead of ≤ 5. The fps readout adds **fps away from captures** (frames
ending > 1 s from any capture's request/reply; `play_frames.away`) beside the plain fps.

### `neptunia-play` (05:04:44–05:14:41, **bus 02**, single run)

Host `f42ef961…` (merged main `3abdfe1`: nxrs window port `8865bb9`, `PSXRS_GPU_BUS`), the
Neptunia copy relinked against it (image `dfc19be4…`), `--env PSXRS_LIFT_MUTEX_HOST=1` (G44:
S7a mutex fast path off). Log: "RTX 5090 at PCI bus 02"; lane 1 ran on bus 04 meanwhile.
Route 6/6, no retry; tutorial closed at 260 s; probes, then 23 move/camera/attack cycles to
553 s (sustain completed). **20.1 fps** over 295 s of movement (5,936 flips; presents 20.1),
median 44.5 ms, p95 53.1, p99 143, 169 stalls > 100 ms (max 4.0 s); away from captures 19.8.
Machine load 30% (18–71%). **No crash**: player exit 0, no runtime fault, clean quit, outcome
completed. Window (live query of the player's HWND at ~5 min): style `0x16CF0000`
(`WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN`: caption, sizing frame, min/max —
draggable), ex-style `0x100` (no topmost/no-activate), 3 visible windows above it (normal
z-order), not foreground; the log line names the nxrs-style window. Not seen by eye.
Screenshots: `build/play/20261204-050444-neptunia-play/game/captures/075-sustain.png`,
`086-sustain.png`, `097-sustain.png` (kept for the owner).

**Long frames (> 100 ms) in that run, 260–555 s (CPU, frame rows + steps.jsonl):** 169 frames,
36.4 s of the 295 s (median frame 44.5 ms). By where the time went, per frame row:
**135 inside a submit** (`submit_ms` ≥ half the interval; median ~137 ms, i.e. one submit of
~100 ms on top of a normal frame; max 2.1 s), **20 during a harness capture** (median 140 ms,
max 1.3 s), **14 outside submit/present** (guest/HLE; median ~300 ms, including the 4.0 s and
1.9 s frames). None in present. Ties to input: a stall began within 1 s of 53 of the 45 Square
presses (some presses are followed by two), against 7–15 of ~23 for each stick direction — the
attacks (hit effects) are the strongest trigger. Not periodic: gaps median 1.35 s, spread 0–11 s
(the action cadence). The four largest (1.9–4.0 s) cluster in 436–452 s, one event (submit and
guest both). File reads and shader/pipeline compiles cannot be attributed: this scenario runs
without `PSXRS_LIFT_PROGRESS`, and the frame rows only carry the submit total, not its phases.

## F9 — shader work at create time, per-title cache (docs/12 §3 F9; lead, 2026-12-04)

Base: main `89adc29` merged. Target: Neptunia's attack-triggered stalls (135 of 169 long
frames inside a submit). Kyty facts read (GPL; no code): `--shader-cache` keeps pipelines on
disk in `_PipelineCache/` beside the binary, through a pipeline cache with serialization
(`renderer/pipeline/{pipelineCache,pipelineSerialization}.cpp`, `emulatorConfig.h:88`); docs/12
§6 row "Caches". rps5e: shaders are prepared when the game hands them over (`created.rs`), and a
per-title module list and SPIR-V cache are kept (`prewarm.rs`).

### Plan (before code)

**Stage A — one pipeline cache per device, kept per title (build now).**
1. `crates/gpu/src/services/platform/pipeline_cache.rs` (new): the device's single
   `VkPipelineCache`, made with the device; `load(path)` merges a file's data into it only
   after checking our wrapper (magic, format, payload length, SHA-256 of the payload) and the
   Vulkan header inside (header version ONE, vendor ID, device ID, `pipelineCacheUUID`, and our
   own stored driver version): any mismatch starts empty and says why — a stale or foreign
   file is never handed to the driver. `save()` writes atomically (temporary file, rename).
2. `crates/gpu/src/services/platform/context.rs`: owns it; saves it, then destroys it, before
   the device is destroyed.
3. Pipeline creation uses it instead of `VK_NULL_HANDLE`:
   `platform/render/pipeline.rs` (draw pipelines), `platform/graphics/pipeline.rs`,
   `platform/pipeline.rs` (compute). Lane 1's executor/submission files are not touched.
4. `crates/gpu/src/services/host.rs`: `HostOptions::pipeline_cache: Option<PathBuf>`, loaded
   when the host is made. `crates/build/src/cli/lift_run/graphics.rs` and
   `cli/play/run.rs`: the play host passes `<package>/cache/pipelines.bin` (per title, kept
   across runs; host-side, outside the guest's test-run storage). Other `HostOptions` sites
   (tests) pass `None`.
5. Tests: wrapper round trip; every refusal (magic, format, length, hash, Vulkan header
   version, vendor, device, UUID, driver); atomic save path.

**Stage B — translate at bind, persist SPIR-V by full program key (next, after the run).**
A module is compiled from `module_key::Key` (`renderer/modules.rs`), which holds the program
*and* the draw's registers and tables, so a PS4 module cannot be fully built before the draw
that sets those registers; and `shader::CompiledShader`'s `ResourcePlan` (with the IR) has no
serialised form, so a disk SPIR-V cache needs a versioned encoder in `crates/shader`. Stage B
is: a serialiser for `CompiledShader` in `crates/shader/src/model` keyed by SHA-256 of
`Key::binary()` plus the shader crate's translation version; `renderer/modules.rs`
`Module::compile` reads/writes it; and a bind-time prewarm that translates the program at the
`SET_SH_REG` of its address with the registers known at that point. Its value depends on the
run below: the frame rows' per-frame translated-module and pipeline-created counts say which
of translation or pipeline creation fills the stall frames.

**Run (GPU, end):** one `neptunia-play` twice in a row on the same package (cold cache, then
warm), stall table by phase with translated-module and pipeline-created counts.

### F9 run 1 (cold), 2026-12-04, bus 02, host aeaa6c9 — one run

`build/play/20261204-061409-f9-cold`: completed, Neptunia play route, 19212 frames, about 21 fps
(one run). The cache file was **not saved**: the run's process ends after the window closes
without dropping the device, so stage A's save-at-drop never ran. Fixed: `Host::close_window`
now saves the cache once presentation has detached (drop still saves as a fallback). The warm
run was not taken (grant time), so the cold/warm pair is still owed.

Frames over 100 ms by dominant phase (counts = translated modules, pipelines created, summed
over those frames):

| phase | frames | seconds | median ms | max ms | modules | pipelines |
|---|---|---|---|---|---|---|
| reads | 152 | 23.52 | 156.3 | 228.8 | 11 | 17 |
| capture | 49 | 20.83 | 167.6 | 3992.6 | 55 | 28 |
| outside submit | 40 | 20.50 | 213.5 | 4074.3 | 0 | 0 |
| batch_waits | 2 | 2.05 | 1025.5 | 1734.2 | 0 | 0 |

Only 6 of the 243 long frames translated a module or made a pipeline. In long frames, the time
went to `reads` (16.6 s), against `programs` (0.70 s) and `pipelines` (0.17 s). The whole run
translated 129 modules and made 114 pipelines. **The attack stalls are not shader or pipeline
creation:** they are the submit's guest-memory reads (`reads`), which is lane 1's
executor/submission area. F9 cannot remove them. `programs` costs 17.5 s over the run (about
0.9 ms each frame) with only 129 translations, so it is a steady per-frame cost (program loading
per draw), not stalls. That is the part of stage B worth weighing, not a SPIR-V disk cache.

### f3-reads rerun, 2026-12-04, bus 02, host 572715f (main with F1, F3, F6) — one run

`build/play/20261204-065006-f3-reads` (kept whole for lane 2), sampler on
(`PSXRS_LIFT_PROGRESS=1`, `PSXRS_LIFT_WHERE=10`, `PSXRS_LIFT_SAMPLE=1`, about 2%). The game
played its full 590 s, about 24 fps (one run). It was marked failed only by the harness: the
status asked for at the limit got no time to answer (fixed below). The pipeline cache was saved
on close (1,391,287 bytes).

Since F1, `submit_ms` is about 0 (24 ms over the run, against 228 s cold): a submit only queues.
The table's `outside submit` now subtracts the renderer's phases instead, or it took every frame.

| phase | f9-cold frames | f3-reads frames | f3-reads seconds | median ms |
|---|---|---|---|---|
| reads | 152 | 150 | 25.73 | 148.7 |
| capture | 49 | 50 | 35.30 | 153.6 |
| outside submit | 40 | 30 | 14.85 | 217.6 |
| batch_waits | 2 | 6 | 2.09 | 276.1 |
| present | 0 | 1 | 0.22 | 218.9 |

Read kinds in the 150 reads frames: textures 4.34 s / 30.4 GB, streams 3.84 s / 19.3 GB, watch
looks 1.15 s, buffers 0.17 s / 0.3 GB, descriptors 0.10 s, indices 0.10 s / 0.5 GB, programs 0.
In a long frame that is about 23 ms and 160 MB of textures and 19 ms and 100 MB of streams;
an ordinary frame reads 0.7 MB of textures (0.14 ms) and 0.1 MB of streams (0.08 ms). The
whole run's reads phase is 122 s (111 s cold). **F3 did not shrink the stalls:** the reads run
near copy speed (about 7 GB/s); what costs is how much is read again, whole textures and
streams on each attack, which is the write watch's and the texture keep's business.

### Standing check, 2026-12-04, bus 04, host b02144c (clean), one run each, nothing else running

**Neptunia** `build/play/20261204-081337-stand-nep` (image 6fc45bf1, pipeline cache warm): route
passed, 503 s, exit 0, no faults, no crash, picture correct (combat, HUD, minimap). Combat
window 215–500 s: 12000 frames, **42.1 fps**, median 23.1 ms, p95 27.3, p99 31.9, max 532;
over 33 ms 87 (0.72%), over 100 ms 21; machine load 15%. Whole run: 49.4 fps, median 18.0 ms.
Frames over 100 ms in the window: outside submit 12 (median 262 ms), capture 8, reads **1**
(150 in f3-reads); the attack read stalls are gone.

**Tetris** `build/play/20261204-082238-stand-tetris` (image 3a7928fa): **no frame in 300 s**, a
hang at start-up, not a crash. Threads 1, 3 and 4 log `F6 condition wait over 5 s` (value 0,
seen 0, mutex word 0); thread 2 spends all its time in `QOQtbeDqsT4` (about 235 calls every
10 s); no submit, no flip. Looks like a lost wake-up in the host mutex/condition path (F6,
default since this main). One run: not yet known to repeat.

## Harness: timed sequences, no pixel reading (owner, 2026-12-04)

The harness drives the game and takes screenshots, like nxrs's; an agent reads the contact
sheets. A run passes on no crash, no hang and its steps done; its fps comes from the frame rows
(the scenario's `window`). `neptunia-play` and `tetris-play` (`scripts/scenarios.toml`) are timed
sequences of presses, waits and screenshots; `(a | b) * N` repeats a group of steps. Deleted:
the screen route and matcher, route checkpoints, the Tetris board reader, the Neptunia observer,
the combat/HP bar/minimap/HUD judges, sustain/calibration, activity verdicts, reference preflight,
and the save-start experiment (it steered by screen recognition). Kept: frame rows, the stall
table, progress/audio and close-order info, contact sheets, window use as information only
(e4f95f2), the capture-timeout retry (9bfd8dd).

### C4 — written when started

Expected files: `scripts/play_frames.py` (new), `play_controls.py`, `scenarios.toml`,
`play.py`, focused tests; `crates/build/src/cli/lift_run/frame_rows.rs` (new) and its hook in
`graphics.rs`.

## S1 — results

Host `50812bf5…` (source `aa3dbdf`, clean), backend **lift**, test-run (silent, no focus, user
input blocked), bus 04 only, 1920×1080 render, present mode unchanged from main. Package images
unchanged (Neptunia `09ce5872…`, Tetris `986b73a3…`). Raw run folders deleted after these
numbers were written; reports read: `build/play/20261203-223033-s1-neptunia-profile/report.md`,
`build/play/20261203-223924-s1-tetris-profile/` (report timed out, see below),
`build/play/20261203-225216-s1-neptunia-frames/report.md`, `build/play/20261203-230316-s1-tetris-sampled/`.

Harness changes made during S1 (scripts only, after N1): `Controller.fresh()` retries a missed
status up to three checks before declaring the run inconclusive (N1 stopped on one 2-s timeout);
the Tetris probes moved to `play_tetris.py` (room in `play_controls.py`, C1 builds there);
`watch_every` scenario key (T2 used 15 s). Tests: `test_play_frames.py` (9 cases: steady 60 passes
every gate, percentiles/long/stalls/short window, slowest rolling minute, alignment, refusal when
unaligned, presents + load, sustain bounds/releases/observation-only, guard stop, status retry).
Full suite 162 passed (two earlier full-suite runs under the other lanes' build load showed the
pre-existing timing-sensitive subprocess tests failing; a rerun passed unchanged).

| Run | Scenario / env | Wall | Exit | Notes |
|---|---|---|---|---|
| N1 | neptunia-profile: frames + progress + `PSXRS_LIFT_SAMPLE=1` | 22:30:33–22:38:02 | player 0, harness 1 | route 228 s; tutorial closed; probes + sustain from 303 s; harness stopped at 416 s on **one** 2-s status timeout (fixed since: `fresh()` retries 3 checks). No fault/refusal/VUID/device loss |
| T1 | tetris-profile: frames + progress | 22:39:35–22:49:58 | player 0, harness 1 | route 8/8; play 143–269 s; GAME OVER (timer 1:49) by 274 s; report worker exceeded 60 s (144 captures) |
| N2 | neptunia-frames: frame rows only | 22:52:16–23:02:05 | player 0, harness 1 | sustain completed (285–550 s, 24 cycles); harness failed only on the known G40 `VK_ERROR_SURFACE_LOST_KHR` at quit (`player.out.txt:21`, after close) |
| T2 | tetris-sampled: frames + progress + `PSXRS_LIFT_SAMPLE=4`, capture every 15 s | 23:03:16–23:13:49 | player 0, harness 1 | play 168–262 s (timer 0:13–1:44), GAME OVER at 1:55; report worker exceeded 60 s |

All four players exited 0; no refusal, skipped draw, guest fault, device loss or new VUID line;
no psxrs/nxrs game process before any launch; bus 04 empty after each run. Grant released
23:14 (4 of 4 runs used).

### Neptunia (N1, single run, sampler on: ~2% cost per BATCH.md)

Active window **270–413 s**, verified by inspecting captures 067–085 (free combat outside the
tutorial: Purple Heart, Legion Dogoo enemies, damage numbers, HUD/minimap; movement, camera,
attacks every cycle). 2,020 guest flips / 142.9 s = **14.14 fps**; accepted presents 2,004 /
141.3 s = **14.18**. Median **66.7 ms**, p95 81.5, p99 188.0, max 502; 100% of frames >33.34 ms;
67 stalls >100 ms (mostly 150–210 ms, during combat pulses; cause not attributed); slowest rolling
60 s 13.7 fps. Machine load 24% mean (17–34%), player process 180% of one core.

Per-frame split of **thread 1** (the flip *and* submit thread; sampler 93,420 samples, 70.9 ms
mean interval from the progress rows):

| Component | ms/frame | Evidence |
|---|---:|---|
| HLE `sceGnmSubmitCommandBuffers` (submit) | **35.4** | sampler 49.9%; progress 34.9 ms/flip |
| ↳ reads phase (296 reads; watch looks 4.4 ms; buffers 1,436 reads 2.2 ms) | 16.5 | renderer phases |
| ↳ batch recording (7.0 batches) | 5.5 | |
| ↳ programs 2.6, draws 1.7, buffers 1.0, release-parts 0.9, pipelines 0.4, textures 0.2 | 6.8 | |
| ↳ exposed GPU waits in submit (EOP 6.0 batches 4.3 ms; full 1.0 batch 0.8 ms) | 5.1 | batch times; GPU busy 9.4 ms/frame |
| HLE `sceKernelWaitEqueue` from `1407498d1` (1 call/frame) | **10.8** | sampler 15.3%; which event it waits for is unproven |
| Lifted guest code (spread: top `f_14071c940` 1.3%) | **10.6** | sampler 15.0% |
| Import transport: runner `lx_host_import` 7.7 + `lx_dispatch`/`materialize`/trace 2.3 | **10.0** | 3,130 imports/frame (≈1,006 mutex lock + 1,006 unlock) → **≈3.2 µs each** (was 33 µs before option C) |
| Outside (system code) | 2.8 | sampler 3.9% |
| Present (`sceVideoOutSubmitFlip`) | 0.7 | sampler 1.0%; frame rows 0.77 ms |
| **Sum** | **70.3** | vs 70.9 mean interval |

**N2 (no sampler, no progress timers)**: captures 067–100 inspected, combat throughout (100 shows
world/HUD with the player off-frame). Window 253–539 s: 4,225 flips / 285.9 s = **14.78 fps**,
presents 14.78; median **66.2 ms**, p95 72.0, p99 175.5, max 673; 100% >33.34 ms; 128 stalls
>100 ms; rolling-60 s min 14.1; submit 34.9 ms/frame (rows), present 0.41. Load 21% (16–31%).
Same 270–413 s span as N1: 14.68 fps vs N1 14.14, so sampler + progress cost ≈4%; submit time is
unchanged by the progress timers (34.6 vs 34.9 ms).

Thread 104 yield-spins 46,400 imports/frame (`scePthreadYield`), now cheap per call; it costs
CPU, not thread 1's path. **Critical path: thread 1** (submit 35 + equeue wait 11 + lifted 11 +
transport 10). Against docs/09 §2.4's E-N: submit 44.9 → 34.9 ms, batches 13.4 → 5.5, reads
17.3 → 16.5; the frame stayed ~67 ms because the equeue wait (10.8) and lifted/transport time
now fill it.

### Tetris (T1, single run, no sampler)

Active window **143–269 s** (play_board `play` on captures 064–088; 080 ambiguous landing;
game-over 089 is classified `unknown`, a play_board gap for C1). 5,435 flips / 126.0 s =
**43.1 fps**, accepted presents 43.0; median **18.5 ms**, p95 21.6, p99 40.8, 1.4% >33.34 ms,
29 stalls. **Five stalls of 2.3–5.2 s coincide with harness captures** (158.5, 163.7, 206.4,
212.9, 218.1 s): PS5 captures stall the guest for seconds. Without frames >1 s: 49.8 fps, median
18.5, p99 37.7. Machine load 30% mean (7–96%: the other lanes' builds), player 80% of a core.

The PS4 submit counter reads **0** (frames rows `submits=0`, progress `graphics: 0 submits`):
PS5 work goes through `sceAgcDriverSubmitDcb`, counted only in the `gfx10` lines. Split per frame:

| Component (thread 4 = submit thread) | ms/frame | Evidence |
|---|---:|---|
| `sceAgcDriverSubmitDcb` buffer (1/frame) | **19.1** (incl. flip) | gfx10 `buffers` |
| ↳ draw building (33 draws, 59 module lookups 0.1, code reads 0.2) | 6.8 | gfx10 `building` |
| ↳ device (recording, 13 submits, waits) | 9.2 | gfx10 `the device` |
| ↳↳ exposed waits: 12 `alone` (counted clears) 1.67 ms + `target shown` 2.32 ms | 4.0 | batch times; GPU 0.39 + 0.62 ms |
| ↳ flip (present, nested) | 2.8 | gfx10 `flips` |
| Transport: 548 imports/frame (register patch calls) × ≈3 µs | ≈1.7 | progress thread counts (estimate, not sampled) |

**T2 (sampler on thread 4, a capture every 15 s, machine load 7%)**: 5,444 flips / 94.0 s =
**57.9 fps**, presents 58.0; median **17.16 ms**, p95 18.04, p99 18.77, max 26.3; 0% >33.34 ms;
0 stalls. T1 vs T2 differ by capture rate (5 s vs 15 s) and machine load (30% with 96% peaks vs
7%), so T1's 43 fps is a capture/load artifact; T2 is the better baseline (still one run).

Thread 4 split in T2 (63,342 samples, 17.24 ms/frame):

| Component | ms/frame | Evidence |
|---|---:|---|
| HLE `sceAgcDriverSubmitDcb` from `140a8058f` | **14.9** | sampler 86.4%; gfx10 buffers 14.7 |
| ↳ draw building (32 draws) | 5.8 | gfx10 |
| ↳ device: recording + 13 submits; exposed waits 12 alone 1.41 + shown 0.68 | 7.65 (waits 2.1) | gfx10, batch times; GPU 0.35 + 0.54 ms |
| ↳ flip (present, nested) | 1.07 | gfx10 |
| Transport `lx_host_import` (500 imports × 2.6 µs) | 1.3 | sampler 7.5% |
| Other HLE (context-state ops) 0.2, outside 0.65, lifted **0.14** | 1.0 | sampler |

**Critical path: thread 4** (synchronous PS5 submit, 87% inside `sceAgcDriverSubmitDcb`);
thread 1 waits in `7H0iTOciTLo` and thread 2 in `QOQtbeDqsT4` almost all their time. Gap to the
gate: median −0.5 ms, p95 −0.55 ms. Candidates: P06 (12 alone clear submits, 1.4 ms of waits +
their recording), P07b one-submit present (part of 1.07), S5 import handles (part of 1.3).

### P05 one-slot vs two-slot A/B

**No switch exists**: `crates/gpu/src/constants/overlap.rs` `SLOTS = 2` is a compile-time
constant. An A/B needs a lane-1 build with `SLOTS = 1`; not done.

### Ranked next Neptunia patches (upper bounds per 67–71 ms frame, thread 1)

1. **Exposed GPU completion waits — ≤16 ms** (equeue 10.8 + in-submit 5.1). First identify the
   equeue event (EOP vs flip vs vblank) with a `PSXRS_LIFT_WHERE`/equeue trace; GPU is busy only
   9.4 ms/frame, so most of it is ordering, not GPU work.
2. **Submit reads phase — ≤16.5 ms** (296 reads/frame; watch looks 4.4, buffer reads 2.2,
   texture reads 6.7 MB/frame 1.3 ms); skip unchanged reads (cache hits) earlier.
3. **Per-draw CPU in submit — ≤12 ms** (296 draws: recording 5.5, programs 2.6, device set-ups
   1.85, pool takes 1.3, DMA 1.2, draws 1.7): ≈40 µs/draw.
4. **Mutex lock/unlock in the image (docs BATCH option A) — ≤6.4 ms** (2,012 × 3.2 µs); S5/P08a
   (import handles) only shaves the host side of the same 10 ms.
5. Lifted code 10.6 ms is spread thin (no function >1.3%): no single target; S6 only if a
   dispatch share shows up.

Even all four bounds (≈51 ms) leave ≈20 ms (lifted + outside + present): 60 fps on Neptunia
needs every one of them nearly in full.

### Unproven

Two runs per title, but not matched repeats (different instrumentation; Tetris also different
capture rate and load). The equeue event's identity; the Neptunia 150–200 ms stall causes; P05's
effect (no switch); Tetris windows are gravity-only play (no input) ending in game-over at ~1:50
of game time, so ≈95–125 s, not a 600-s sample; play_board classifies the GAME OVER screen as
`unknown`, not `game-over` (C1). PS5 harness captures stall the guest 2–5 s (T1), and the report
worker's 60-s budget fails on capture-heavy runs.
