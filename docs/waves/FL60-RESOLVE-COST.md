# W-FL60-RESOLVE-COST — Windows X9 lift

Plan Dec 13 2026, `wave-fl60-resolve-cost` from `da41e7af`.
Ledger `177a881b`, audit `4176e0f2`. Test the label submission
hypothesis for cfe61c5c against descriptor work for 5b1e2375;
measure draw shell eligibility before comparing renderer counts.

Expected files: GPU measured dispatch_cost, lane resolve, narrow
label/deferred and draw shell hooks, CPU fixtures and this report.
Keep both v1 outputs and the existing switch. Partition resolve
without adding to it, bound detail, isolate nested sent time,
report residual and invalid. Keep outside observations separate.
No new waits, guest reads or execution changes. Verify disabled
parity, real branches, exclusions, overflow and reset with the
five serial CPU gates, 1200 s each. No live work.

## Built

Code `2e71d443`. The cost audit found 23.775 s of mixed-workload
resolve in city-cost-10 and 32,898 fewer renderer draws than successful
non-skipped draw packets. Those totals cannot identify a submission
delay or explain the draw difference. This change adds observations
for a future run under `PSXRS_DIAG_DISPATCH_COST=1`.

### A. Resolve

`dispatch-resolve v=1` follows the original `dispatch-cost` and
`dispatch-before` lines. Both v1 formats and accounting stay intact.
Join total and each `(path, program)` to the corresponding v1 row in
the same completed-submit take. Same 64 named pairs, per-path missing
and overflow buckets, including spill at DONE merge. The last attempted
path owns all attempts, including earlier refusals and retries. No
per-label, guest address or additional program table.

`compute_lane_run` starts inside the existing Resolve scope. Adjacent
checkpoints share a clock read; eight reads for seven stages if all
are reached, plus two per observed `done.sent()`. Early return closes
the current stage. Calls count stage visits, not unique packets.

| Field stem | Interval |
|---|---|
| `formats` | Untyped formats, image tables and read closure setup |
| `store_formats` | Formatted stores through tables |
| `buffer_memory` | Buffer bindings |
| `known_dwords` | Proven lengths, first specialization check and dispatch memory setup |
| `lane_inputs` | Resolve inputs from that memory |
| `ranges` | Texel numbers, orders, degamma, second specialization check, ranges, GDS and stores |
| `land_other` | One visit per `land_reached`; elapsed excluding nested sent |
| `sent` | Only `Ordered::queue_words` submission proofs inside that visit, including errors |

Compare `00000000cfe61c5c` land and sent against `000000005b1e2375`
descriptor stages by key, calls and ns. `sent_errors` is a subset
of `sent_calls`. An error can lead to fallback; it need not be a
packet failure. An already queued word needs no new proof. One
multiword label can require only one proof. No extra guest read,
queue scan, submission, wait or lock. Disabled probes take no clocks
or measurement TLS snapshots. No borrow spans the measured work.

```text
land inclusive ns = land_other_ns + sent_ns
resolve_ns = formats_ns + store_formats_ns + buffer_memory_ns
           + known_dwords_ns + lane_inputs_ns + ranges_ns
           + land_other_ns + sent_ns + residual_ns
resolve_ns = matching dispatch-cost resolve_ns
```

Each interval excludes completed child timers, tracking and nested
v1 parts using the parent depth and exclusion counter. Subtract the
sent delta separately for each land visit. No subordinate charge
increments v1 classified time. Residual is computed per packet before
merge: includes later unclassified lane work, non-lane resolve and
edges. Shared checkpoints can bill bookkeeping to the following
stage. Require zero invalid at both levels: bad exclusions, sent
overrun, unfinished land, parent subtraction failure or overcharge
invalidate attribution. Detail sums to total including overflow;
never add resolve components to parent time again.

### B. Primary draw shells

`request_draw/area.rs` extracts the original target, viewport,
raster and scissor checks in order. No target succeeds immediately;
viewport/raster refusals still precede scissor. `empty_before` means
already empty after register intersections; `empty_clamp` means only
the target extent made it empty. `execution.rs` notes one outcome
per returning primary shell path after the pre-draw boundary. A
diagnostic `draw_record` reconstruction is deliberately not counted.

```text
draw-shell v=1 source=done
entered = no_target + empty_before + empty_clamp + shell_error + accepted
accepted = local + local_error + handoff + handoff_error
```

Accepted means a shell was built. The two error suffixes are later
synchronous failures; `handoff` means the handoff returned success,
not that recording finished. Pre-shell boundary failures are outside
entered. Compare non-skip packet returns to entered first, then
successful shell paths to independently taken renderer draws at
drained cuts. Do not fold later asynchronous observations or
`source=outside_open_swap` into DONE. The latter swaps independent
outcome counters, not an atomic submit cut.

## Tests

Four new fixtures passed. Not run on the base, which lacks these
interfaces. The ten existing focused fixtures also passed.

* `real_pending_words_count_only_sent_inside_land_even_on_failure`:
  real deferred queue and fake proofs, off/on identical serials and
  queued words. Three proof calls, two in land, one failed; no repeat
  for an already queued label, host write or completion wait.
* `sent_is_exclusive_within_each_land_and_parent_includes_neither_child_twice`:
  synthetic 100 ns = 30 buffers + 43 other land + 25 sent + 2 residual;
  rejects excessive exclusions, sent overrun and parent failure.
* `nested_timer_and_part_exclusion_early_exit_overflow_and_reset`:
  two submits, 130 packets, early error before inputs, 129 counted
  sent calls including 66 overflow. Nested settle and v1 Send;
  checks every parent join, field sums, conservation and empty reset.
* `target_viewport_and_scissor_priority_with_done_and_outside_separate`:
  real register gates off/on, missing viewport, both empty cases
  and one surviving pixel of width. Synthetic local/handoff results,
  eight DONE entries, four accepted, one separate outside, reset.

## Verified

Windows X9 lift, Dec 13 2026 UTC−05. Serial CPU gates, 1200 s each,
shell→Cargo PIDs and total CPU at start/end. All final exits 0.

| Command | PIDs | Local time | CPU % | Result |
|---|---|---|---|---|
| `cargo test --locked -p gpu --lib dispatch_cost` | 89592→89316 | 23:05:11–17 | 2→4 | 14 passed |
| `cargo test --locked -p gpu` | 89660→82896 | 23:05:28–23:07:42 | 0→0 | 7870 passed, 0 failed, 45 ignored, 143 summaries |
| `cargo fmt -p gpu --check` | 37564→79296 | 23:08:43–56 | 1→0 | clean |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 69304→78464 | 23:09:07–23 | 1→0 | clean |
| `cargo test --locked -p cli --test style` | 91028→32764 | 23:09:29–48 | 0→1 | 2 passed |

First focused run 9612→87872 23:04:31–51 CPU 0→3%, exit 101:
13 passed; fixture incorrectly assumed default scissor empty.
Explicit zero-width screen rectangle fixed the fixture. First fmt
88596→77448 23:07:51–23:08:04 CPU 3→0%, exit 1; applied requested
wrapping and rechecked. GPU aggregate includes repeated fixtures
across binaries. No release, device, window, package, dump or script work.

## Unproven

Live key distributions, skip shares, recorder reconciliation and
instrumentation overhead need a separately granted run. A proof
can return immediately; its elapsed time does not establish GPU wait,
drain cost or recoverable time. No retroactive allocation to city-cost-10.

## Slips

None.

## Questions

None.
