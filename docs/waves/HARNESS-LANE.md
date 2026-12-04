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

### C3, C1, C2, C4 — written when started

Expected files: `scripts/play_frames.py` (new), `play_controls.py`, `scenarios.toml`,
`play.py`, focused tests; `crates/build/src/cli/lift_run/frame_rows.rs` (new) and its hook in
`graphics.rs`.

## S1 — results

(pending)
