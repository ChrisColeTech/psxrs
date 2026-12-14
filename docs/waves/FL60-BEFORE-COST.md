# W-FL60-BEFORE-COST — Windows X9 lift

Plan, Dec 13 2026. `wave-fl60-before-cost` from `9f2571a6`,
allocation `a86bb6b4`. City-cost-10 (`2e14ab3a`) measured 19.284 s
in `before` across mixed groups. Distinguish the unsent check from
recorder send and device access through guard drop, without changing
the existing dispatch partition. No inference of GPU wait or savings.

Only GPU renderer `live_reads`, `measured/dispatch_cost`, their CPU
fixtures and this report. Use the existing opt-in, completed submits
and bounded path/program keys. Account for skips, errors, stored
argument shape, nested exclusions, overflow, invalid and residual.
Check disabled behavior, order, failures, reset and conservation.
Run the five ledger gates serially, 1200 s each. CPU only.

## Built

Code `dd62fe8f`. Diagnosis: city-cost-10's 19,284,285,200 ns in
`before` included 13,870,289,300 ns for named Lane `00000000a2fcc356`
and 3,603,199,800 ns for `00000000a8b68717`. The old aggregate
cannot distinguish range checks from recorder calls. That run includes
startup through dock and no matched courtyard. This change instruments
the callback; it does not correct or replay that run.

Under normal measured progress with `PSXRS_DIAG_DISPATCH_COST=1`,
`renderer/live_reads.rs` observes the same sequence once:

1. `unsent_ns`: check the existing unsent ranges and consume them on
   a hit. `None` checks anywhere. `Some` includes the empty slice.
   A miss returns immediately. Current compute callers pass `None`.
2. `send_ns`: `recorder.send(Flush::LiveRead)` through dropping its
   returned value. Error returns immediately. `sent` means the API
   returned success, not that work finished.
3. `device_ns`: `recorder.device()` through dropping the guard, or
   returning an error. Includes recorder checks, drain and acquisition;
   does not isolate any one of them. No lock or wait was added.

The original `Part::Before` scope in `renderer/compute.rs` still
owns the callback. `dispatch_cost/before.rs` uses the same active
direct depth and snapshots as v1: subtract changes in completed
inner timers, tracking and already classified v1 parts. No TLS borrow
spans renderer work. The probe never increments v1 classified time.
With the switch off it takes no clock readings or TLS snapshots.

After all unchanged `dispatch-cost` lines, `dispatch-before v=1`
prints `total` then every matching `path=… program=…` row in the
same order, including zero-call rows. Join by group and key, not by
packet count: one packet can call the callback several times or never.
Rows share the existing final attempted path, 64 named keys and
per-path missing/overflow buckets at submit and DONE merge. No
separate sample, key table or swap. The parent header reports overflow
**packets**; sum subordinate `program=overflow` rows for lost-hash
**calls** and costs. Each numeric field sums from detail to total.

Require both levels valid, then check each row and total:

```text
calls = stored_none + stored_some
calls = skipped + send_errors + sent
sent = completed + device_errors
errors = send_errors + device_errors
calls = skipped + completed + errors
before_ns = unsent_ns + send_ns + device_ns + residual_ns
before_ns = matching dispatch-cost before_ns
```

A failed device access still counts its successful send. `completed`
means both recorder calls succeeded. Do not add `errors` to `sent`
as if disjoint. Subordinate send and device fields are inside
`before_ns`, distinct from the v1 fields of the same names. Never
add this breakdown to v1 own time. Residual includes unscoped edges
and probe bookkeeping. Reversed or excessive exclusions flag invalid
and charge zero; invalid parent subtraction propagates. Packet finish
checks counts and overcharge before merging, saturating residual at
zero on overcharge. `invalid` counts diagnostic failures, not packets.

## Tests

Four new CPU fixtures, all passed. Not run on the base: the probe,
output and injectable recorder boundary were absent.

* `real_ranges_skip_or_send_once_and_release_in_order_even_on_failure`:
  real live ranges, empty/disjoint/overlapping `Some`, `None`, skip
  after consumption, retained host protection, send failure and device
  failure. Fake results record drop order. Off/on traces and errors
  agree; off emits no diagnostic. Six calls, three skips, two sends,
  one completion, one error at each recorder stage; separate keys.
* `child_spans_phases_tracking_and_v1_parts_stay_out_of_both_levels`:
  synthetic 120 ns dispatch, 62 ns own, 10 ns separate Record,
  35 ns Before = 4 check + 6 send + 15 device + 10 residual. Phase,
  tracking and settle excluded; children do not bill v1 again.
* `invalid_subtraction_or_incomplete_accounting_cannot_hide_in_another_packet`:
  excessive and reversed exclusions, failed parent subtraction,
  overcharge retained across merge, missing device outcome.
* `same_done_keys_and_overflow_across_two_submits_then_reset`:
  132 distinct programs, two calls per packet, nested settle and
  v1 send scope. Mid-submit take empty; 264 calls, 136 overflow
  calls, exact parent joins and field sums; next take empty.

Six existing dispatch tests also passed: real nested executor returns
off/on, open-submit take/reset, outside-OPEN swap, parent restoration,
exclusive arithmetic and bounded key merge.

## Verified

Windows X9 lift, Dec 13 2026 UTC−05, serial 1200 s per command.
Shell→Cargo PIDs, start/end total CPU percentages. All final exits 0.

| Command | PIDs | Local time | CPU | Result |
|---|---|---|---|---|
| `cargo test --locked -p gpu --lib dispatch_cost` | 74592→85264 | 22:51:46–22:52:03 | 1→2 | 10 passed |
| `cargo test --locked -p gpu` | 89760→24096 | 22:52:36–22:54:55 | 3→0 | 7838 passed, 0 failed, 45 ignored across 143 summaries |
| `cargo fmt -p gpu --check` | 76616→66336 | 22:55:33–22:55:45 | 1→3 | clean |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 50568→74164 | 22:55:54–22:56:06 | 4→12 | clean |
| `cargo test --locked -p cli --test style` | 84004→60476 | 22:56:17–22:56:30 | 9→6 | 2 passed |

Initial format check 43708→81908 22:55:05–18, CPU 0→3%, exit 1:
wrapped the overflow lookup in the measurement fixture and rechecked.
The GPU total includes fixtures compiled into multiple test binaries.
No release build, device, package, script, dump or window work.

## Unproven

Live distribution and instrumentation overhead are unknown. Under a
future grant, check both sets of equations, overflow and residuals
before comparing named programs. Recorder access cannot distinguish
drain from lock contention or other work. No GPU wait, recoverable
cost, speed or route-equivalence conclusion.

## Slips

None.

## Questions

None.
