# FLMAC-HISTORY — submission history lock order

## Plan

`flmac-history` at `ef8570e9`, CPU only, docs/14 FLMAC-HISTORY.
Use the offline finding in `b0ce657e` as a hypothesis, not a diagnosis
of frame 9117. Work only in `crates/gpu/src/services/platform/`
`in_flight.rs`, `in_flight_report.rs` and focused history siblings/tests.

1. Reproduce the inversion on the current history path with isolated
   state, controlled CPU completion proofs and bounded rescue. Check both
   normal history and loss reporting before changing lock order.
2. Move polling and final proof disposal outside the history lock. Retain
   bounded work and storage, submission order, exact generation identity,
   confirmation, readiness/error meaning and probe snapshots.
3. Exercise concurrent mutation, reuse, cap, disposal, failed readiness
   and probe mode. Run the four sequential CPU gates, 600 s each with
   the Mac validator and no device/game opt-ins. Record counts, PIDs,
   results and limitations here.

## Diagnosis and red gate

`ef8570e9` and `17f90755` have identical `platform/in_flight*` source.
The offline report (`b0ce657e:docs/waves/FLMAC-KEY-REUSE.md`, “Concrete
wait cycle”) describes this possible order:

1. A joined fence waiter holds its state while waiting for its proxy.
2. A producer holds global `STATE` and polls that fence to prune history.
3. `gpu-submit` needs `STATE` in `submitted` before it can assign the
   proxy. The loss reporter could hold the same lock across the same poll.

To test the history side without a device, I extracted the original
`sent`/`submitted` bodies and report entry behind a parameterized history
mutex. The production entry points use `STATE`; tests use private rings.
Before changing lock order, PID **89595** ran the exact focused filter:
10 passed, **4 failed**. Both prune and report returned
`history blocked confirmation needed by the poll`. Both ready removal and
capacity eviction returned `last owner dropped under history`.

The fake completion signals entry into `is_done` and cannot return until
the test supplies a proxy-assignment token. The test tries the **same**
mutex required by confirmation while the poll is parked. If available
it executes production `submitted` before allowing the poll to return;
if unavailable it releases the poll first and fails after joining. Both
channel waits have a five-second rescue bound. No sleeps or inference
from a slow thread. Drop sentinels independently check mutex availability.
This proves the lock dependency with controlled CPU proofs, not that
these three threads were in this order on frame 9117.

## Correction

* `in_flight.rs` routes the normal entry points through
  `in_flight_history.rs`. Under one lock, move the open recording,
  assign its monotonic submission number, enforce the 24-entry cap,
  publish the new submission, and copy just the older head's number and
  `Done` if present. Publish before polling so concurrent senders cannot
  reorder handoffs around a slow poll. A concurrent report may therefore
  see a still-unpruned prefix.
* Move any capacity victim out of the mutex. If that head was pending
  or snapshot-only, stop there, as the old ready-prefix rule did. For
  each ready candidate, reacquire only to remove the **same numbered
  front** and get the next older candidate. Stop on a changed front,
  pending proof, probe snapshot or this handoff's number. The popped
  submission and cloned proof are released outside the lock. No buffer
  handle comparison as a substitute for generation identity, no retry
  on concurrent replacement, no write-back of an old snapshot.
* At most 24 prior polls per handoff, including a capacity victim. Each
  successful match advances the front; later appends are excluded by the
  original number. No new per-submit snapshot vector or full history copy.
  A pending head needs no second lock. The cap remains in force even
  during a blocked poll. This bounds work, **not** time inside a poll.
  `submitted` still confirms the latest occurrence in buffer-list order,
  at most once, without skipping a contended lock.
* `in_flight_report.rs` copies just the bounded sent ring, not the open
  recordings or pipeline map. Sorting, readiness checks, formatting,
  printing and snapshot disposal occur outside `STATE`. Queue places
  and bindings reflect snapshot time; readiness is sampled later.
  `in_flight_probe.rs` only gains `Clone` on passive trace metadata.
  Probe records still have no live `Done`. Error readiness remains
  “ready or failed”, never proof of completion or submission acceptance.
  The existing one-shot loss thread and failure reporting remain in use.

## Regression coverage

`platform/tests/in_flight_history.rs`:

* The two blocked polls and two final-owner checks above now pass.
* Stall a ready poll, reuse the same buffer, let another sender prune
  and confirm in reverse order with a duplicate. The late result cannot
  remove the new generation or change either queue place.
* Hold a report snapshot over concurrent prune, reuse and confirmation.
  It retains the original proof and original unconfirmed record; the
  live report has only the new confirmed record. The last snapshot
  reference drops outside the mutex.

`platform/tests/in_flight_prefix.rs`:

* A full ready ring polls exactly the 24 older proofs, never the new one.
* Evicting a pending head does not prune through it. A later failed
  ticket remains reportable and its actual wait still returns error.
* More than a ring of probe generations on one buffer retain only 24
  snapshots, reject stale signal evidence, confirm only the latest,
  and perform zero polls or live proof retention.

Existing binding compression, report order, failed generation, joined
proof, handle reuse and empty replacement tests passed too.

## CPU gates

Sequential, 600 s each, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`
throughout. No device, game, dump or diagnostic opt-ins. Python wrappers
used `/usr/bin/python3` with `PYTHONDONTWRITEBYTECODE=1`. Loads below
are 1/5/15 minutes. All listed PIDs checked gone.

| Command | PID | Load | Exit / result |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib in_flight` original order | 89595 | 2.28/2.25/3.16 | 101, 10 passed / 4 failed |
| Same after correction and controls | 89619 | 2.07/2.19/3.03 | 0, 18 passed |
| Same with loss-owner race | 89642 | 2.24/2.19/2.96 | 0, 19 passed / 777 filtered |
| `cargo test --locked -p gpu` | 89660 | 2.43/2.24/2.97 | 0, 7653 passed / 0 failed / 43 ignored, 143 summaries |
| `cargo fmt --all --check` | 90313 | 9.89/5.41/4.17 | 1, assertion wrapping in `tests/in_flight_prefix.rs` |
| Same after scoped wrap | 90330 | 10.68/5.96/4.40 | 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 90348 | 12.25/6.61/4.67 | 0 |

The final filter ran 15 tests in `platform::in_flight` (nine new),
plus four other names containing `in_flight`. Device opt-in returns
in the full suite do not demonstrate device execution.

## Limits and next evidence

This removes the history-lock edge only. No evidence here identifies
the original stall, proves clean live shutdown, measures CPU cost or
verifies a real driver-loss report. The old-ticket proxy wait and
command-thread stop findings in the offline report are separate.
For attribution, first review bounded, nonblocking stage markers for
submission confirmation, pending proxies and command join. A future
separately granted Mac lift check should exercise ordinary history:
`PSXRS_DIAG_FLIGHT=1` changes the very proof-retention path at issue.
