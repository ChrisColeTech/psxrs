# W-FL60-DISPATCH-COST — X9 Windows lift

Plan, Dec 13 2026, `wave-fl60-dispatch-cost` from `7022ad87e`.
Court-09 (`d42f711f`) and `3ed513da` motivate two separate checks:
which packets returned, and where command-thread dispatch own
time went. Neither a successful packet nor an elapsed span proves
a device record, guest flip or recoverable cost.

Under measured progress, opt in with `PSXRS_DIAG_DISPATCH_COST=1`.
Keep existing spans and lines. Count draw and direct dispatch
outcomes at the executor packet boundary, identify indirect zero
skips, report outside-submit observations separately. Aggregate in
the measured submit and publish with DONE. Partition dispatch own
time by bounded program/path keys and nested host scopes, subtract
existing children, expose residuals, missing attribution, overflow
and separate wave settles. No execution, overlap or driver changes.

Expected files: GPU measured services, indirect draw and compute/
wave hooks, constants, CPU fixtures and this report. Run the five
ledger gates serially with 1200 s bounds. No live work.

## Built

Windows X9 lift, code `6fd27aed`. Diagnosis: Court-09 groups 35/36
had 449,444 timed draw packets vs 526,526 renderer draws, a gap of
77,082. The old timer covers only three opcodes. The 90,880 direct
dispatches took 6,270.8 ms own, separate from 3,419.6 ms wave settle
own in 19,567.5 ms submitting. These are historical observations,
not a run of this change. The change measures; it fixes no game path.

Use normal `PSXRS_LIFT_PROGRESS=1` and `PSXRS_DIAG_DISPATCH_COST=1`.
Fine progress also works. Plain progress bypasses measurement.
No lane timing, solo, inline, queue, wait or driver option is needed.
The switch is read at measurement start. Off: no new lines, group
allocation or part clock reads. Legacy packet timer selection stays
the same. There are extra branches and depth bookkeeping.

`measured/packets.rs` observes executor returns, including children of
indirect buffers. `executor/draws.rs` marks a zero count or instance
skip after validation and register updates. `Open` owns the counts and
rows until `Submit::drop` adds them to DONE under its existing lock.
`take_measures` takes that same total once, then formats outside the
lock. A completed submit means its guard closed, including on errors.
No per-command lock or wait added.

Read the `dispatch-cost v=1` block as follows:

- Per opcode, attempts = `ok_including_skip + error`. Sum attempts
  for DRAW_INDEX_2, DRAW_INDEX_OFFSET_2 and DRAW_INDEX_AUTO to check
  `legacy_draws`; check DISPATCH_DIRECT against `legacy_dispatches`.
  Add DRAW_INDIRECT and DRAW_INDEX_INDIRECT for all draw attempts.
  Subtract errors and `zero_skip` once for successful non-skip
  packets. Compare that population with renderer counters only after
  checking their separate take windows and semantics. An early error
  before packet entry is invisible. DISPATCH_INDIRECT is out of scope.
- `outside_open_unclassified_swap` is a separate atomic swap per
  opcode for returns without a diagnostic group; no outcomes or time
  attributed. Never add these to DONE. `missing_submit_data` flags a
  nonempty take wholly without diagnostic data; don't toggle mid-run.
- Every measured direct return contributes once. `zero_dims` means
  at least one zero among the first three words, `short` fewer than
  three; both describe input, not a skip. `ok/error` describe return.
  Program is the existing 64-bit hash, not a unique module or state.
  `missing` and `Unknown` cover unreached hooks. Last attempted path
  wins (Lane, Wave, Checked, checked NoStores), including prior refusal
  costs. `again` counts lane retries. `lane_records` counts successful
  recording calls, possibly multiple for cut runs. Direct vs copied
  **or kept** counts binding placements, not bytes or actual copies.
- All packets, no sampling. At both submit and DONE merge: at most
  64 named path/hash pairs plus missing and overflow per path (74
  rows maximum). Admission follows encounter/merge order, not rank.
  `overflow_packets` retains counts and time by path but loses hashes.
  Sum detail once, including overflow, to reproduce `total`.

`Open::leave` supplies the legacy own duration directly. Scopes start
only at the active direct timer depth. Each charges elapsed minus
the change in completed child timers/tracking and already charged
inner parts. A nested dispatch saves/restores the parent. For valid
data require `invalid=0`, total `ok + error = legacy_dispatches`,
`own_ns = legacy_own_ns` on the total, and on each row and total:

```
own_ns = program_ns + setup_ns + before_ns + resolve_ns + images_ns
       + device_ns + prepare_ns + flight_lock_ns + record_ns
       + send_ns + checked_run_ns + residual_ns
```

These are command-thread elapsed times. `program` covers lookup and
binary construction; `setup` the remaining renderer work including
selection, compilation and checked validation. `before` is the live
pre-dispatch callback. `resolve` covers lane inputs/ranges/retries and
the non-image wave run wrapper. `images` includes image handling and
write-back. `device` covers selected recorder access boundaries.
`prepare` covers remaining runner work, `flight_lock` the two recording
lock acquisitions, `record` placement and command recording including
copy commands, `send` barriers and queue handoff, `checked_run` the
checked buffer run. All exclude measured children. Residual includes
executor work, unscoped returns and instrumentation. Invalid subtraction
or parts exceeding own are flagged; residual saturates at zero.

`nested_settle_ns` is context only, a subset of the header's `settle_ns`
(legacy retirement and oldest-run own time across the whole take).
Do not add either to dispatch own. Existing measured phases, including
bind drains, are excluded too. Send before retirement can still be
dispatch own. Neither lock acquisition nor device access isolates pure
blocking. Other locks, host copies, checked waits and driver work inside
these boundaries remain mixed; recording a copy does not time GPU work.

## Tests

Six new CPU fixtures passed. No pre-change execution: the diagnostic
API and lines did not exist on the base.

- `same_returns_and_registers_with_and_without_costs`: real nested
  executor stream, all five draw opcodes, zero count/instances,
  read/register failures, normal/zero/failed/short direct packets;
  compares recorder calls, registers, errors and historical counts.
- `unfinished_submits_are_not_split_by_a_take`: take mid-packet,
  close, check hash zero vs missing, retries, placements and reset.
- `outside_open_does_not_become_a_finished_submit`: separate swap
  without DONE counts.
- `nested_packets_restore_parent_and_bill_only_legacy_own_time`:
  coarse progress, nested direct and settle, phase, error, restored
  program/path, unassociated settle and exact legacy own sum.
- `exclusive_scopes_remove_nested_timers_tracking_and_inner_parts`:
  synthetic 150 ns = 25 resolve + 20 setup + 30 residual + 20 phase
  + 15 tracking + 40 settle; invalid subtraction flagged.
- `bounded_keys_preserve_costs_on_both_sides_of_merge`: both limits,
  overflow count and nanoseconds preserved.

## Verified

Dec 13 2026 UTC−05, Windows lift CPU only. Serial 1200 s bound each.
Final runs below, Cargo PID, local time, total CPU % at start/end.
All exited 0.

| Command | PID | Time | CPU | Result |
|---|---:|---|---|---|
| `cargo test --locked -p gpu --lib dispatch_cost` | 79472 | 22:22:58–22:23:10 | 0/3 | 6 pass |
| `cargo test --locked -p gpu` | 85456 | 22:23:21–22:25:19 | 2/3 | 7,792 pass, 45 ignored across 143 summaries |
| `cargo fmt -p gpu --check` | 75012 | 22:25:26–22:25:39 | 2/5 | clean |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 27872 | 22:25:47–22:25:59 | 1/10 | clean |
| `cargo test --locked -p cli --test style` | 43596 | 22:26:09–22:26:29 | 4/1 | 2 pass |

Earlier passes of the same two test commands: 62768 22:17:29–22:17:52
3/8, 78708 22:18:10–22:20:29 17/3, both exit 0 with same counts.
First fmt check (shell 71940, CPU 12% at entry; end record truncated)
reported formatting differences. Corrected, 90152 22:21:20–22:21:33
4/1 exit 0. Initial Clippy 88156 22:21:51–22:22:07 2/3 exit 101:
changed fixture word chunks to `as_chunks_mut`. Split program and
before scopes and exercised coarse progress before the final series.
No device, release, relink, package, dump, script or window run.

## Unproven

No live attribution, overhead bound, renderer reconciliation, visual
equivalence, speedup or recoverable fraction. Extra clock reads, row
maintenance and progress output can perturb the workload. Next, under
a separate grant, check the equations and outside/overflow counts in
strict interior capture-free courtyard groups under normal overlap.
Compare against a switch-off control before using path costs to guide
further probes. Keep renderer swaps and wave retirement separate.

## Slips

Some editor patch calls grouped multiple files instead of one per call:
GPU constants and test mirror, measured modules and fixtures, executor
draws and fixture, renderer compute and platform wave hooks in `6fd27aed`.
No scripted file rewrites.

## Questions

None.
