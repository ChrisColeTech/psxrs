# W-FL60-DRAW-REPLAY — X9 CPU verification

`wave-fl60-draw-replay` from `c9315768`. `c31b5a8a` found 60,356 vs 66
Draw evictions on different walking streams. Comparing those totals does
not test whether the two policies choose the same victims.

## Plan and falsifier

Use `PSXRS_DIAG_DRAW_SHADOW=1` alongside `PSXRS_DIAG_SOURCE_MISS=1`.
The pinned Windows probe `1f7c0358` and its isolated Python preflight
used `PSXRS_DIAG_DRAW_REPLAY=1`. Keep that spelling only for the
historical pair. The integration candidate reserves `PSXRS_DIAG_DRAW_REPLAY`
for the existing `<file.drec>` GPU test. There is no boolean alias.
Prefer scan primary (`PSXRS_DRAW_LRU` absent) with indexed shadow.
In `renderer/sources.rs`, `source_miss.rs` and new `draw_replay_*`
siblings, start an empty equal-capacity opposite-policy `Store<()>`
with the Draw trace. Observe each lookup before validation, including
hits and failed remakes. Only the primary reads or returns guest data.
Feed its make result and successful loader byte count to the comparison;
check presence, insertion vs replacement and each ordered victim online.
No event tape, key output, new lock or independent guest-byte oracle.
Use the existing close/Drop ownership and one terminal aggregate. Leave
the unrelated device `renderer/draw_replay.rs` alone.

Reject on any mismatch, missing or repeated report, incomplete map
coverage, dropped events or aggregate disagreement. Test deliberate
desynchronization and retained close. Separately compare full synthetic
source lookups on the same deterministic stream with failures, hits and
cyclic bursts. Check ordered victims outside the timed runs; measure
scan/index/scan/index without shadow or miss telemetry. CPU gates only
as assigned in lead `docs/05`, 1200 s each. No live or speed inference.

## Implementation `05939146`

Both settings must be exactly `1` at construction. Replay alone creates
no trace. Only Draw gets a shadow. The actual primary store variant
selects the opposite `Store<()>`, not a second environment read.
`PSXRS_DRAW_LRU=1` would put the scan in the shadow, with its full cost;
leave it unset for the intended future correctness probe.

* The real `get` refreshes first, then the shadow `get` refreshes before
  validation. This also covers hits, changed bytes, failed reads and a
  failed remake that keeps the old entry. No further lookup on a hit.
  A failed make does not insert into either map. For success, compare
  insert vs replace from the prior presence of that key in each store.
  Compare actual `Option<victim>` values for that insertion, including
  no victim. Equal final counts cannot hide a swapped pair.
* Shadow insertion runs **after** the primary insertion timer. Only the
  primary reads, watches, validates, invokes the loader and returns the
  value/error. The comparison does not repair or redirect a mismatch.
  No extra hot locks. Off still checks whether the optional trace exists
  on lookup, but no replay storage, clocks, counters or shadow operations.
* Live state is a same-limit store (1,024 keys for Draw), constant counters
  and one presence bit, no retained stream. The indexed store uses the
  existing preallocated slots and key index; unit Arcs still cost allocation
  on insert and reference counting on hit. No guest payload or address
  appears in the aggregate. Shadow work perturbs execution and is not
  measured by primary make/insert; shadow runs cannot measure speed.

### Terminal evidence contract

`draw_replay_report.rs` writes one `draw-replay` line after the Draw
`source-miss end` through the existing once-only close/Drop path. Match
the map ID, `primary` and `capacity`. No new close lock or fallback
writer. Busy/poisoned or missing-map close remains incomplete. Reject
truncated or interleaved output without complete framing, any missing
map, duplicate, dropped row or absent aggregate. Require a nonempty
workload with actual hits and evictions, `rows_match=1 valid=1`, and:

* `lookups = hits + attempts = present + absent`, `attempts = absent +
  changed + read_failed`, `attempts - failed = inserted + replaced`.
  `failed` is make failure, not validation failure. `present` includes
  the entries that fail validation. Check primary and `shadow_` present,
  inserted, replaced and evicted totals and zero `presence_errors`,
  `action_errors` and `victim_errors`. A mismatch invalidates the run
  even if later accesses converge. Error categories can overlap.
* `shared_bytes` is successful pre-coalescing loader input, including
  partial reads on failed makes. `paired_bytes` counts those same inputs
  only when pre-validation presence agreed. These are **not independent
  guest reads**. At close, separately sum the existing Draw rows for
  attempts, changes, failed reads, make failures, replacements, evictions
  and bytes. Dropped rows or disagreement invalidate the aggregate.
  This tests policy decisions with shared outcomes, not the correctness
  of guest memory or validation itself. Use the prior per-window source
  contract separately for CSV reconciliation; replay is whole-map only.

## CPU evidence — Dec 13 Windows

All five grants exit 0, 1200 s bounds. No pre-change red test: this
adds an oracle for the unmatched-run question, not a known policy fix.

* `cargo test --locked -p gpu` shell 84056: 8,381 passed, 45 ignored
  across 143 summaries including repeated targets.
* `cargo fmt -p gpu --check` initially requested formatting; corrected,
  final clean. `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  clean. `cargo test --locked -p cli --test style` 2/2. Staged diff clean.
* `cargo test --release --locked -p gpu --lib draw_replay -- --nocapture
  --test-threads=1` shell 30404 → cargo 58076: 6/6. Cargo reported
  46.07 s compilation and 0.72 s suite. Output files last written
  17:42:44, shell returned 17:57:45; do not use shell wall duration
  for the comparison.

Focused cases under `renderer/tests/`:

1. `draw_replay_source.rs`: both primary directions with and without
   shadow. Dirty failure refreshes the survivor, retry after validation
   failure changes identity. Same 16 reads, four looks, 2,608 loader B
   including an eight-byte prefix on failure.
2. Inject one extra shadow refresh. First eviction differs despite
   equal counts: one victim error, invalid report. Later actual hit
   keeps its Arc, then insert vs replacement diverges; two presence,
   one action and two victim errors. No extra guest load for shadow.
3. Non-Draw and malformed opt-ins suppressed, zero capacity reports
   every victim, tampered byte total and dropped row invalidate output.
4. Four cycles of 1,025 keys with immediate repeat hits, 3,076
   evictions from empty, exactly three reads and one look per pair.
5. `draw_replay_close.rs`: retained Modules and Codes report once
   outside the guard, repeated close silent, busy gives only incomplete.
6. `draw_replay_cost.rs`: two independent full `Sources::get` passes
   over identical synthetic input. Compare every returned generation
   or failure and every `(lookup ordinal, victim)` in order using the
   passive miss observer, without a shadow. Only this CPU test keeps
   synthetic sequences. No victim keys printed.

Release input: 32 rounds of three cycles over 1,025 keys followed by
4,096 resident lookups (stride 73) with byte changes, failed validations
and failed remakes. Both proof passes agreed on 229,472 calls, 122,448
hits, 107,024 makes, 1,376 failures, 374,992 reads, 162,320 watches,
54,947,968 successful loader bytes and **66,128 ordered victims**.

Fresh empty stores, same stream, **both diagnostics off**, checking
counts and ordered result digest after each run:

| Policy | Full loop ms | ns/lookup |
|---|---:|---:|
| Scan A1 | 137.7005 | 600.08 |
| Indexed B1 | 61.4649 | 267.85 |
| Scan A2 | 137.1188 | 597.54 |
| Indexed B2 | 60.2535 | 262.57 |

Includes synthetic memory, watches, read accounting, hit maintenance,
validation, loader, failures, insertion, eviction and result consumption;
excludes input generation, initial construction and final store teardown.
No timing assertion. This synthetic mix cannot resolve the live workload
difference. Next falsifier is a separately granted pinned scan-primary
probe with nonzero Draw churn, complete rows and zero online mismatches.
No device run, game, package access, relink or branch switch here.
