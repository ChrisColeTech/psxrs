# W-FL60-RECORDER-COST — Windows X9 lift

Plan first, `wave-fl60-recorder-cost` at `560c9116`, allocation
`bad0feec`, audit `d5787273`, NVMe-13 `2c5cbf0a`. Test whether
caller wall time covers prefix backlog, target work, later jobs
inside the drain snapshot, or unassigned return time. A miss
does not prove a block; an ended ordinal does not prove success.

Expected files under `crates/gpu/src/services`: command_thread
and queue for enqueue ordinal and bounded drain observation;
renderer recorder, recorder_sent and live_reads for the two
exact caller paths; completion and measured/dispatch_cost family
for composition, switches, exclusive rows and coverage; CPU tests
beside those owners. No queue policy or success change. Observe
under existing locks only; leave ambiguous time unassigned.
Use the same packet key, overflow and completed submits. Only
enable with dispatch cost and `PSXRS_DIAG_RECORDER_COST=1`.

Force prefix, later jobs, ready, errors and incomplete evidence;
check parent identities, overflow, reset and disabled behavior.
Serial CPU gates, 1200 s each: locked GPU lib recorder_cost,
dispatch_cost, command_thread, recorder, full GPU tests, GPU
fmt check, locked all-target GPU Clippy denying warnings, locked
CLI style. Code and §5 report separately, no push or live work.

## Built

Windows X9 lift, 2026-12-14. Code `ce0b4c21c1682426431c97f0b41479f015831ea8`
on `560c9116`. Diagnostic only. NVMe-13's before/device and
resolve/sent costs motivate the two windows; that archive cannot
tell us their new split.

At measurement start, both `PSXRS_DIAG_DISPATCH_COST=1` and
`PSXRS_DIAG_RECORDER_COST=1` must match exactly. New lines follow
the existing rows: `recorder-cost v=1 source=device` and
`source=sent`, each `total` or `path=… program=…`. They use the
existing active direct packet, last path, 64 named pairs, missing
program, per-path overflow, completed-submit merge and take/reset.
No independent worker totals, event log or additional parent charge.
Each key has two additive field sets; the active packet's storage
is recycled within a submit. A nested direct packet saves its parent.

* `command_thread`: capture T from `queued` under the enqueue lock.
  Inline has no ticket. The observed drain captures Q = `queued`
  and C = `ended` under the original snapshot lock. It still
  releases that lock and waits with the same condition, stop and
  retained-error checks. Capture R = `ended` under the existing
  return lock. Keep one optional watcher per queue, no job list.
  Only a watched T or later job through Q needs an end clock;
  later jobs get a start clock on dequeue. A competing observer
  gets `busy` and cannot take the first observer's data.
* `renderer/recorder_sent`: one optional trace per send, shared
  by its proof and worker. Single-writer cells for T, start of
  worker send before device lock, and publication immediately
  after setting the outer Option under its existing mutex.
  `Some(None)` is published. A dropped or failed job can advance
  `ended` without publishing. No new locks, waits, per-draw
  allocations or clocking of unrelated draws. Queue start/end
  hooks check the optional watcher even when diagnostics are off.
* `live_reads` passes only the exact trace across the existing
  send-result drop to the following device call. The shared
  acquisition still runs bind quiet, timed drain, then lock, with
  the original early errors. Other device calls use an off probe.
* `executor/deferred_value`, `completion`, `resolve`: observe the
  actual pending entry's `Done`, not counts matched by program.
  Direct `Both` is identified by a default-false diagnostic method.
  Existing ordered child calls and short circuit stand. Only a
  reached `Sent::sent` inside a measured land proof counts. Ready
  returns immediately; miss or poisoned check takes the existing
  drain result, without re-reading the proof or waiting on device
  completion. `wait` and `is_done` are separate and untouched.

### Reading the rows

All times are caller wall ns. Reconcile each key including spill
and the total. First compare `parents,parent_ns` to dispatch-before
`sent,device_ns` or dispatch-resolve `sent_calls,sent_ns`. Then:

```text
parent_ns = quiet_ns + lock_ns + ready_ns + miss_check_ns
          + drain_ns + residual_ns
drain_ns  = prefix_ns + service_ns + publication_to_end_ns
          + later_ns + return_ns + unknown_ns + unmatched_ns
```

Do not add either partition back to its parent. `residual_ns`
includes guard drop, wrappers, non-recorder children and gaps.
If the excluded legacy/part counter moved during a slice, skip
that slice (`excluded`) rather than guessing where an exclusion
fell. Reject invalid identities per packet before aggregation.

* Device `calls` counts instrumented acquisitions. `quiet_errors`
  and `lock_errors` locate early returns. Send refusal before an
  acquisition stays in dispatch-before `send_errors`.
* Sent `calls` counts recorder children, not outer proofs.
  `composed` counts directly composed outer proofs, `no_recorder`
  outer proofs reaching zero recorder children. `missing_done`
  counts proofless one/two-word refusals before a sent call.
  `repeated` counts subsequent measured queries of the same trace.
  `ready` and `miss` split the outer Option check; `check_poison`
  is a subset of miss. Outer errors remain in `sent_errors`.
* `missing` means no trace, `inline_send` no enqueue ordinal.
  `drains`, `snapshots`, `ticketed`, `returned` distinguish stages;
  `inline_drain` has no wait-return sample. `drain_errors`,
  `queue_poison`, `failed`, `stopped`, `publication_poison` and
  `unpublished` are observations, not disjoint outcomes.
  `dropped_seen` sums queue drop counts seen by these callers,
  **not** distinct drops. `unpublished` requires a trace.
* `ahead` sums max(T−1−C,0); `already_ended` counts C≥T;
  `snapshot_done` counts C≥Q. `with_later` counts Q>T,
  `later_queued` sums Q−T, `later_pending` sums max(Q−max(C,T),0).
  `beyond_snapshot` sums max(R−Q,0). These are ordinal gaps,
  not successful service counts. Jobs arriving after Q do not
  extend the predicate.
* Coverage: `joined/drains` and `(drain_ns−unmatched_ns)/drain_ns`
  where denominators exist. Join requires a successful non-inline
  return covering the ticket and snapshot, worker start, ordered
  publication and consistent times. Failure, missing evidence and
  inline leave the entire drain unmatched. `invalid` flags broken
  timing/order checks; inspect before using totals.
* Inside a join, clamp pre-start prefix and start→publication
  service to the caller drain. Prefix includes scheduling and
  lock delays before start. `target_ends` and `snapshot_ends`
  count observed T/Q end clocks. Charge publication→T end only
  when seen. `later_jobs`/`later_ns` count only fully observed
  later job intervals through Q, including their idle work.
  `return_ns` is Q end→caller return, **not** pure wake delay.
  Other joined post-publication time is `unknown_ns`: e.g. Q
  already ended, a later job already running, contention for
  the watcher, or gaps between jobs.

## Tests

15 new Windows lift CPU fixtures passed. No pre-change failing
baseline claimed; the observation interfaces were new.

* Both consumers: block a prefix, enqueue T=2, later job 3,
  wait for Q=3, then enqueue job 4 held until caller return.
  Each sees one ahead, one pending later job, one measured later
  span, both ends and positive prefix/service/later; job 4 cannot
  be required for return. Separately T=Q already running gives
  zero prefix, later and unknown. A second observer cannot steal
  the first snapshot or time a job beyond it.
* Published empty proof before job end: two ready children of one
  composed proof, one repeat, no drain. A later acquisition sees
  Q already ended. Inline send/drain cannot claim ticket service.
* Stop and prefix failure drop T; target failure never publishes;
  later failure after publication still fails the draining caller.
  Subsequent ready check retains its original success. Poisoned
  publication/check preserves drain success and wait refusal.
  Quiet, device-lock and queue poison stop at the correct stages.
  Unobserved proof cannot acquire a fabricated ticket.
* Real pending words with earlier settle failure: missing proof
  and composed first-child failure publish nothing; no recorder
  child is claimed. Synthetic clocks verify clipping, gaps,
  missing/inverted milestones and unmasked parent overcharge.
* 130 packets across two submits exercise nested exclusions,
  off-scope proof rejection, 64 named keys plus spill, field sums,
  both identities, open-submit invisibility and reset. Switch
  witness and five fresh children check actual trace/row presence.

## Verified

Windows lift CPU, rustc 1.99.0, UTC−05. Serial, 1200 s limits,
no ambient PSXRS switches. Wrapper→Cargo PID, local times and
host CPU samples at boundaries. All final exits 0.

```text
cargo test --locked -p gpu --lib recorder_cost -- --show-output
80872→81224 00:55:51–56:04 CPU 1→6% 15 passed
cargo test --locked -p gpu --lib dispatch_cost
61112→83960 00:56:11–12 CPU 0→6% 17 passed
cargo test --locked -p gpu --lib command_thread
61112→62956 00:56:12 CPU 1→2% 11 passed
cargo test --locked -p gpu --lib recorder
61112→58868 00:56:13 CPU 3→6% 17 passed
cargo test --locked -p gpu
86584→53612 00:56:24–58:46 CPU 0→3% 7913 passed, 45 ignored; lib 877/3
cargo fmt -p gpu --check
48292→67248 00:58:54–59:07 CPU 1→2% clean
cargo clippy --locked -p gpu --all-targets -- -D warnings
48292→86716 00:59:07–21 CPU 1→1% clean
cargo test --locked -p cli --test style
48292→59688 00:59:22–40 CPU 1→5% 2 passed
```

Focused children (dispatch/recorder): absent/1 PID 47716,
1/absent 90648, 1/true 42464, 1/0 86504, 1/1 87356.
Only 1/1 had the trace and new rows. The captured panics and
send errors in `--show-output` are intentional failure fixtures.
Local stdout pins, SHA-256:

```text
target/recorder-cost.log e3e51dd2a0929fed85ba7c4c966e808c95c210db8abcbb1d7834db1f09e59fd2
target/recorder-full.log 74053c652a3211bb6dd3df4a35f2719aae54d61ffc98b5e7d5d9b3a96174d3c9
```

Development wrapper PIDs: 83292 compile before fixtures, 87640
and 87852 passed intermediate 7/10. Clippy 81928/47916 found
partial service-tree imports in GPU integration targets; made
the measured drain accept a callback and composition an owner
query; 85596 passed. 90336 rejected private queue access in the
label fixture; used real failed settle instead. GPU fmt 60412,
46260. No failing production behavior inferred from these checks.

## Unproven

No live grant. No game, device, package, player build, scripts,
dump access or reach work. No route attribution, CPU overhead
estimate, speed claim or evidence that narrowing either wait
would help. The probe does not split bind stages, device lock
holders, reservation/handoff, retirement, GPU completion, open
vs reused batch or worker CPU vs scheduling. No persistent
label-serial/ticket trace, per-attempt histogram, unique job
census or reconstruction of pre-snapshot ends. Later work
after Q can coincide with return; it is not billed as required.
Next: separately granted matched run; reconcile all keys and
coverage first, then compare both consumers including the next
LiveRead boundary before proposing any queue change.

## Slips

None.

## Questions

None.
