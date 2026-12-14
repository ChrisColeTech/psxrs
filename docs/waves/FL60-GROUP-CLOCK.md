# W-FL60-GROUP-CLOCK — X9 lift, Windows CPU only

Plan from `747da775`: inspect counted work and renderer counter
semantics; opt in to rate-lock group IDs, reset times and flip ranges,
then bracket the existing phase swaps outside that lock. Preserve
ordinary output and counter resets. Test synthetic boundaries,
delayed snapshots and clock joins. Run the three ledger CPU gates
serially (1200 s each). No workload or performance admission here.

Expected files under `crates/build/src`: `constants/frames.rs`,
`cli/lift_run/graphics_rate.rs`, its `group` submodule and tests.
The packet counters are in `take_measures`, not `take_phases`;
bracket both. A single simultaneous reset would be a false join.

## Built

`29521290`, `wave-fl60-group-clock`, `D:\Projects\psxrs-fl60-save`.
The old `graphics:` duration is truncated to ms. The preceding lift
heartbeat used by `scripts/play_progress.py` is independent. Neither
locates an exact boundary. The new switch `PSXRS_DIAG_GROUP_CLOCK=1`
requires `PSXRS_LIFT_PROGRESS` (use `1` or `2`); plain progress
(`PSXRS_DIAG_PLAIN_PROGRESS=1`) bypasses it. No change to which
timers are enabled or how often counters are taken.

* `graphics_rate.rs` samples `now` under RATE after counted work.
  On the first such event at least 10 s after `since`, that same
  `now` closes the old group **including** the trigger and starts
  the next. No fixed grid or synthetic catch-up. Under that lock
  `group::Clock` issues the next ID from 1 and advances cumulative
  flip counts, including on a submit reset with zero flips. The
  ticket travels with the output, not in a shared “current ID”.
* `lift progress group begin: id=N` and `lift progress group end:
  id=N ...` frame the original lines in the same stderr write.
  Footer `since_ns`, `end_ns`, `trigger=submit|flip`, `flips_lo`,
  `flips_hi` describe rate membership. Flip ordinals are **(lo,hi]**:
  difference equals printed flips, not the number of intervals.
  The prior flip survives reset for spread. Equal timestamps can
  straddle a reset; ordinals follow lock order.
* After unlocking, `phases_before_ns`/`phases_after_ns` bound the
  original `take_phases`; `measures_before_ns`/`measures_after_ns`
  separately bound the later `take_measures`, including formatting
  inside that call. No extra resets. Wall sampling, local adjacency
  check and marker formatting are outside RATE. No lock held for
  stderr. Disabled reads take neither extra timestamps nor the
  adjacency mutex. The original text stays byte-for-byte.

### What was counted

Paths below relative to `crates/build/src/cli/lift_run` or
`crates/gpu/src/services`.

* `graphics/host_calls.rs` and `frame_rows.rs`: normal `present`
  counts on return, including an error return; `present_then`
  counts the present before the callback, possibly on the command
  thread. `present_rendered` counts only `Ok(true)`. Reject faults.
  `Submit` can be a queue push; added gfx10 command buffers are
  also **not dispatches**. These flip ordinals are not guest IDs,
  accepted presents or displayed samples. CSV takes a separate
  lock later, potentially after logging or another thread. Its
  epoch is sampled before file creation, `Instant` after. Neither
  an exact row-order nor a bounded epoch join follows.
* `platform/render/add.rs:31` and `phases.rs:93–113,169–183`:
  renderer `draws` counts returned recording scopes, even an
  error inside one, excluding failures before entry. Each count
  and duration swaps separately; no dispatch phase. `wave
  dispatches` in `flushes.rs` is not a packet total.
* For like-for-like **packet** counts use the same `measured
  timers` row: `draw packets` covers DRAW_INDEX_2, DRAW_INDEX_OFFSET_2
  and DRAW_INDEX_AUTO; `dispatches` covers DISPATCH_DIRECT only.
  See `executor/pair.rs:107`, `measured/{packets,level,open,lines}.rs`
  and `measured/mod.rs:66–76,153–175`. Both coarse and fine count
  returned timed scopes in an open measured submit. Totals merge
  on submit drop, then are taken under DONE. A straddling submit
  can move all its packets to the later sample. Neither packet
  metric proves execution, successful device work, indirect
  dispatch coverage or per-flip ownership. Keep renderer draws
  separate; agree the numerator with the lead before admission.

### Join and rejection rules

1. Use one intact process log in emission order. Require exactly
   paired IDs from 1, one graphics, renderer and measured timers
   record each, `measured=true`, initial since and lo zero, chained
   end→since and hi→lo, flip differences matching the lines and
   durations ≥10 s matching truncated ms. Reject missing, duplicate,
   nested, torn or reordered records; don't sort them back together.
   Discard first group as partial (no previous swaps), unclosed
   tail and zero-flip denominators. Retain all for audit.
2. `adjacent=true` is necessary, not admission. It checks the
   previous finished snapshot against this one: same origin,
   successive IDs and boundaries, positive current flips, measured
   and ordered brackets, previous wall sample finished strictly
   before this reset, compatible offsets. First is false. Check
   again offline in file order: another thread can win the write.
   Reject overlaps, reversed or missing snapshots, including a
   snapshot delayed across the next reset. For each counter its
   true start lies in the **previous** corresponding bracket and
   its stop in the current one. Require the entire envelope from
   current `since_ns` through current `measures_after_ns`, including
   both sets of swaps, strictly interior to the usable block.
3. All ns except `unix_ns` use one `Instant` origin at rate init.
   `wall_before_ns=A ≤ wall read ≤ B=wall_after_ns`. With wall
   value U and stable unit-rate clocks the Unix offset lies in
   `[U−B,U−A]`, width B−A. Intersect across all anchors, reject
   missing, backward, disjoint or drifting clocks, even if adjacent
   pairs individually intersect. A strict check can reject normal
   clock adjustments. Never infer ns accuracy from units. For
   origin offset `[L,H]`, event x maps to Unix `[x+L,x+H]`.
   Include independently bounded clock resolution/rounding error
   outward; reject if unbounded or evidence suggests a step.
4. `scripts/play_lift.py:114–124` reads monotonic start **before**
   `spawned_unix=S`, not simultaneously. `play_lift_run.py:168`
   records a later started event with elapsed t rounded to 0.01 s
   (`play_steps.py:50`). Thus the initial sampling gap is bounded
   by `[0,t+0.005]` seconds. Harness elapsed for x lies in
   `[(x+L)/1e9−S, (x+H)/1e9−S+t+0.005]` plus clock and float
   uncertainty. Expand rounded control stamps by ±5 ms as well.
   Require independent clock stability through spawn and the block;
   the lift anchors cannot exclude a wall step before the first
   sample or an undetected excursion between reads. Reject unknown
   skew, ambiguous margins, captures, mixed state or unbounded
   submit carry across workload edges. Do not force an exact join.
5. Apply FL60-AUDIT:762 onward: verified motion from ack +2 s to
   release −1 s after exclusions, at least two contiguous complete
   interior groups per block. Divide each accepted numerator by
   counted flips, pool by sums, check both pairs and workload mix.
   Roof-07 (`47c10dda`) 196–203 spans 25.657 s between capture
   replies with intervening captures, no new metadata. No retrofit.

## Tests

Five new CPU fixtures in `tests/group.rs`, all passed. New API,
no pre-change red run. Existing graphics text expectations retained.

* Submit exactly at threshold after a flip 1 ns early, delayed empty
  submit reset, then two flips: membership, trigger, chained bounds.
* First group wraps packet text once and cannot be adjacent.
* Delayed snapshots: exact two brackets, IDs, wall offset interval
  and formatted footer independent of rate reset.
* Reject skipped/reversed IDs, zero flips, missing measures or
  wall, disjoint offsets, overlap and reset crossing.
* Injected clock and take closures: two reads enabled, zero
  disabled, one take each; unchanged disabled output.

## Verified

Dec 13 2026 UTC−05, Windows lift CPU only, no PSXRS overrides.
Serial ledger gates, 1200 s each, shell→Cargo PIDs, all exit 0:

| Command | PID | Time | Machine CPU samples |
|---|---|---|---|
| `cargo test --locked -p cli` | 81056→43596 | 21:02:24–21:03:02 | preflight 2%, launch unavailable, end 1% |
| `cargo fmt -p cli --check` | 47128→84292 | 21:03:14–15 | 4% |
| `cargo clippy --locked -p cli --all-targets -- -D warnings` | 17908→59812 | 21:03:21–31 | 4→0% |

356 tests passed in 19 binaries, zero failed/ignored. No competing
Cargo/rustc seen at preflight. Gate PIDs gone. Code diff check clean.

## Unproven

No live run, workload admission or performance claim. The clock
maps counter boundaries, not the work of individual guest frames.
Next: separately authorized harness selector and validation of
clock stability, packet coverage and boundary carry before scoring.

## Slips

None.

## Questions

Should the workload criterion use the matched packet pair, or
require renderer-recorded draws and separate direct-packet counts?
