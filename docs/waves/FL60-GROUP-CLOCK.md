# W-FL60-GROUP-CLOCK — X9 lift, Windows CPU only

## Follow-up plan from `792869b1`

Bracket a raw Windows performance counter read on the group
`Instant` scale, and bracket harness controls with verified
`perf_counter_ns`. Separate structural, QPC and wall diagnostics.
Use the matched measured draw-packet / direct-dispatch pair;
renderer draws remain separate. Expected edits: group and tests,
build platform adapter, lift step logging and Python sibling/tests.
Check real cross-process alignment and rejection cases with the
three CLI gates plus scripts unittest discovery (1200 s each).
No game run, package or timing-policy changes.

## Original plan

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
  separate. The follow-up below records the lead's numerator decision.

### Original wall-only join and rejection rules (`29521290`)

Historical method. Use the direct QPC bridge below for new Windows
records; the structural, workload and evidence requirements still apply.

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

Resolved in the lead ledger: matched packet pair.

# Follow-up — Windows QPC control bridge

## Built

`a1a9596a` from `792869b1`, same Windows X9 lift worktree. Local
CPython 3.12.5 reports `GetTickCount64()` monotonic and
`GetSystemTimeAsFileTime()` wall at 15.625 ms, versus
`QueryPerformanceCounter()` at 100 ns. A long-run intersection
of raw wall offsets can fail during clock discipline. Rounded `t`,
Unix timestamps and CSV epochs are not the new alignment source.

**Workload choice:** use `draw packets` and `dispatches`
(DISPATCH_DIRECT) from one measured timers row, hence one DONE
snapshot. Report renderer `draws` separately. No change to the
`take_phases` or `take_measures` call count, order or boundaries.
Counted flips remain rate ordinals. No guest ID inference.

### Collecting the evidence

* The existing opt-in is `PSXRS_DIAG_GROUP_CLOCK=1` with measured
  `PSXRS_LIFT_PROGRESS=1` or `2`, no plain override. Pass via lift
  scenario env or `--env`, not ambient variables. `play_lift.py`
  checks the effective child env. Enabling only the harness stamps
  without measured host records cannot yield a join.
* `services/platform/qpc.rs` reads raw ticks and frequency in Hz
  via Windows kernel32. `graphics_rate/group/anchors.rs` brackets
  the call with `Instant` after wall sampling, outside RATE.
  Footer `qpc_before_ns`, `qpc_after_ns` are on the same origin
  as `since_ns`, `end_ns`, phases and measures; `qpc_ticks` is
  absolute, `qpc_hz` ticks per second. Unsupported or failed:
  `missing`, no alternate epoch. No change to ordinary output.
* `play_steps.Run.control` records `qpc_request` before the pipe
  call and `qpc_reply` after it, including press, status, capture
  and release. A timeout/OS failure has `qpc_error` instead of
  usable reply evidence. Use the actual `ctl` exchange, not the
  later capture note. Treat each capture attempt as an exclusion.
  Startup probes and out-of-band quit paths outside Run.control
  are not synchronized. Watchdogs, waits, retries and `t` retain
  their original clocks and policies.
* `play_group_clock.Clock` checks Windows, QPC implementation,
  monotonic/nonadjustable properties and reported resolution
  against 1/hz. Each endpoint records `hz`, `ticks_before`,
  `perf_ns`, `ticks_after`. The actual `time.perf_counter_ns()`
  must lie between the raw counter reads converted outward.
  Reject process-relative epochs, wrong units, non-QPC runtimes,
  failed or reversed samples. Failure is sticky for that run;
  controls still use the original pipe and timeout.

### Reading and rejecting a join

1. Require one verified process tree and boot, complete ordered
   marker pairs and original lines as above. No sorting, missing
   IDs or concatenating logs. `structural` tests adjacent rate
   membership, ordered sample brackets including QPC and previous
   QPC completion strictly before this reset. It is false on the
   first or an empty group. `wall_overlap` is the independent
   pairwise raw wall-offset intersection. `adjacent` retains the
   strict conjunction. None alone certifies QPC. A structural
   failure cannot be excused by a wall correction.
2. Offline `play_group_join.Bridge` takes the ordered sequence
   of footer key/value dictionaries (text after `group end:`).
   Given frequency F, tick count K and QPC bracket [A,B], set
   P = ceil(1e9/F)+1 ns (one tick for order and one ns for
   integer conversion). Intersect across **all** groups:

   ```text
   [floor(K * 1e9 / F) - B - 2P, ceil(K * 1e9 / F) - A + 2P]
   ```

   Two endpoint allowances for an Instant difference. This yields
   `[L,H]`, the rate origin on the raw performance-counter ns scale.
   Use integers throughout. Reject changed frequency, missing or
   nonincreasing ticks, inverted brackets or empty intersection.
   Each control must match F and independently pass the raw bracket
   check. `bridge.control(event)` encloses request through reply
   as `[request.perf_ns−P, reply.perf_ns+P]`, never an assertion
   of when the guest read the pad. Check reply semantics and
   ordering in the run as well.
3. Wall remains a veto for unexplained changes. Check printed
   flags against the raw anchors. Require increasing wall readings
   and an intersection over the run after **independently evidenced**
   cumulative corrections only. Default correction is zero. Optional
   `wall_corrections[id]=(small,large)` in signed ns subtracts
   `[small,large]` from that group's wall offset interval, never
   from QPC. Require provenance and bounds for every adjustment,
   e.g. separately documented clock discipline. Do not fit bounds
   to the discrepancy. Reject unsupported steps, unknown drift or
   ambiguity; wall diagnostics cannot rescue a bad monotonic join.
4. `bridge.interior(id, lower, upper)` requires the complete
   envelope `[since_ns+L, measures_after_ns+H]` strictly inside
   conservative QPC limits. Use the latest possible acknowledged
   start +2 s and earliest independently established release −1 s;
   exclude full capture brackets plus margins. Equality fails.
   Do not substitute a requested duration or cleanup command for
   actual hold evidence. Require verified state, no ambiguous
   carry, two contiguous interior groups per block, both pairs
   and pooled and individual packet totals per counted flip within
   5% of A. The bridge is a clock check, not an admission scorer.

## Tests

New bridge fixtures had no pre-change API; no pre-change red run.
All passed:

* Windows Rust test launches a benign `py -B` child with bytecode
  disabled. Child uses the harness Clock. Parent checks equal
  frequency, child raw reads inside its own raw interval, child
  ns inside its raw reads, and elapsed QPC vs both Instant
  brackets within a tick. The Windows test requires `py`.
* Existing boundary and disabled fixtures retained. Updated footer
  fixture covers both clocks; a disjoint wall pair leaves structural
  true and strict adjacency false. Delayed reads preserve their
  ticket; crossing the next reset fails the structural check.
  Each original take still occurs once.
* Seven Python fixtures: mocked press/status/capture/timeout
  exchanges each dispatch once; disabled and unsupported controls;
  implementation, frequency, origin and fractional rounding;
  strict interior edges and first-group rejection; reversed,
  missing or failed exchanges; malformed structure and inconsistent
  QPC; unexplained wall motion vs independently bounded adjustment.

## Verified

Dec 13 2026 UTC−05. Windows lift CPU only, no PSXRS overrides,
`PYTHONDONTWRITEBYTECODE=1`, all Python `py -B`. One local
sample: 10,000,000 Hz, raw 3600409264529–3600409264542 ticks,
perf 360040926453700 ns. This is a runtime probe, separate from
the passing cross-process assertion. Serial gates, 1200 s each,
shell→launcher PID, all exit 0:

| Command | PID | Time | Machine CPU |
|---|---|---|---|
| `cargo test --locked -p cli` | 86568→86112 | 21:12:26–39 | 2→0% |
| `cargo fmt -p cli --check` | 68092→86532 | 21:12:46 | 0→1% |
| `cargo clippy --locked -p cli --all-targets -- -D warnings` | 66768→50076 | 21:12:53–55 | 1→1% |
| `py -B -m unittest discover -s scripts` | 75796→83676 | 21:13:01–33 | 2→0% |

357 Rust tests across 19 binaries, 220 Python tests. No competing
Cargo/rustc at preflight; launcher PIDs gone. Code diff check clean.

## Unproven

No game, stage, GPU, speed or live admission test. A short benign
cross-process check cannot prove long-run stability, bound wall
discipline or rule out unobserved clock excursions. A future grant
needs independently evidenced adjustments where relevant, actual
hold edges and workload validation. No per-flip attribution.

## Slips

None.

## Questions

None.
