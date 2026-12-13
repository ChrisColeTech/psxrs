# FL60-SOURCE — Windows lift X9, program-source miss attribution

Base `5ba472ec`, `wave-fl60-source`. CPU diagnostic only. The `155303`
walk in `b9445139:docs/waves/FL60-SAVE-VERIFY.md` showed a sustained
~1.19 MB/flip program-load burst without builds. Distinguish absent keys,
changed bytes and failed validation reads, then test whether actual
oldest-entry searches could account for appreciable time. A burst without
evictions or with negligible search service falsifies that explanation.

Plan: `crates/gpu/src/services/renderer/sources.rs` and diagnostic siblings,
draw/fetch/compute constructors, minimal `services/kept.rs` search observer,
constants and focused CPU fixtures. `PSXRS_DIAG_SOURCE_MISS=1` only; bounded
per-map aggregates with clock and coverage, no guest data in output. Keep
read order, errors, cache policy and identities. No queue or device work.

Lead gates (1200 s each, no opt-ins): `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`,
`cargo test --locked -p cli --test style`.

## Evidence contract

`modules.rs` creates Draw and Fetch maps; `compute_codes.rs` creates
Compute. Each reads the switch at construction (exact `1` only). Off:
no diagnostic allocation, clock, output or history; the option is tested
after a miss and successful-read accounting is compiled out of
`Noting<false>`. On: one map ID allocated at setup, private preallocated
storage, no added shared hot lock. Hits don't touch the trace. The
existing watch and exact comparison stop on the same first difference
or read error; dirty but equal still reuses the Arc and updates the stamp.

`source-miss` stderr records are written at explicit close, with map drop
as fallback if close never ran, **not at row time**.
Group by process and map ID. Each `begin` identifies kind, Unix ns at
construction, bucket width and limits. Each `row` is a nonempty 250 ms
bucket indexed from that map's monotonic origin by **completion**. `first_ns`
is the start of its earliest rebuild, `last_ns` the last completion, both
offsets from origin. A long rebuild can start in an earlier bucket. `end`
samples monotonic elapsed ns and Unix ns before output and reports row
count and dropped misses. At most 4,096 populated buckets plus two lines
per map (at least 1,024 s at continuous activity); later misses count as
dropped. No keys, hashes, guest bytes or error text are printed.

- Attempts = `absent + changed + read_failed` (first validation failure).
  `make_failed` is a subset, not another reason. Successful insertions
  = attempts minus failures; `replaced` counts successful rebuilds of
  present keys. Failed makes leave any old entry subject to revalidation.
  `bytes` sums successful loader reads **before** prefix coalescing, even
  on failed makes. It excludes comparisons and unsuccessful reads.
- `make_ns` starts after validation, includes loader, noting and source
  construction or failure cleanup. `insert_ns` covers successful insertion
  including replacement, eviction and observer overhead. `search_ns` is
  **inside** insertion: only the over-limit oldest-entry scan through
  victim selection, before cloning/removing the key. `evictions` counts
  those selections (one possible per insertion into a bounded map).
  All are elapsed wall including preemption, not exposed frame cost.
- `quick` counts successful absent loads matching one of the preceding
  64 evictions of this map before recording any new victim. `expired`
  counts history slots displaced. No match does not prove first use;
  an address match does not prove identical content. History maintenance
  and bucket updates are outside the reported times.

## Window checks for a separately authorized run

Require complete begin/end pairs for all expected maps, contiguous `seq`
from zero, increasing bucket indices, matching row counts, zero dropped,
and coverage spanning the cut. Reject any `source-miss incomplete` marker.
Missing teardown, truncated output or a
clock jump invalidates attribution. Check end Unix minus begin Unix
against elapsed; anchors are sequential clock samples, not simultaneous.
Align each offset as `(begin_unix_ns + offset_ns)/1e9 - spawned_unix`.
Compare with whole counted intervals from `frames.csv` on the same
harness clock. Sum rows wholly inside the actual interval edges; include
all touching rows separately as an upper envelope. Widen edges for clock
uncertainty and reject conclusions sensitive to the boundary choice.
Only within complete coverage do gaps mean no completed rebuilds.

Compare summed bytes across kinds to `read_programs_bytes` over the same
span. CSV counts requests, including failed reads and possible survey
loads outside these maps; individual reads can post before the rebuild
finishes. Investigate discrepancies beyond these and edge effects; reject
unexplained divergence, builds or material perturbation vs an off control.
No hit counts, validation cost, flip IDs, worker exposure or queue timing.
Never add these timers to Programs or read-kind totals. Compare the walk
split near 164.17 s and early neon independently. If even the upper search
envelope divided by walk flips falls below 1.795 ms (3% of 59.831 ms),
reject search removal as a standalone 3% explanation for that workload.
Exceeding it warrants exposure work only; it establishes no speedup.

## CPU evidence

New fixtures in `renderer/tests/source_miss.rs` inject the setting locally,
without changing process environment. No pre-change run: these exercise
new counters and compare the enabled path against the disabled one.

1. Dirty equal, changed, recoverable validation failure and failed remake:
   compare the ordered 13 reads, five watches, error, returned bytes and Arc
   identities. Three successful 8+512 loads and a successful prefix before
   a failed read yield 1,568 bytes, two replacements and no eviction.
2. Two cycles of 1,024 vs 1,025 keys: compare exact make order on/off.
   Expect 1,024 vs 2,050 attempts, zero vs 1,026 searches and zero vs
   1,025 quick returns. Search service cannot exceed insertion service.
3. Refresh before eviction: verify the surviving Arc, actual victim return,
   history expiry and isolation between Fetch and Draw.
4. Strict switch parsing and synthetic sparse bucket edges: verify 4,096
   rows plus framing, one dropped miss, timestamp placement and no victim
   key in output.

All four lead gates above passed (exit 0, no opt-ins). GPU: 8,363
passed, 45 ignored, zero failed across 143 summaries (includes repeated
fixtures across targets); CLI style 2/2. Initial formatting check found
layout differences, corrected before the passing check. No live run:
stderr capture on actual lift teardown and timing overhead remain unverified.

## CPU send-back at `159a246a` — explicit close reporting

`835c0758` recorded no source rows despite ordinary close statistics:
Windows lift can retain the renderer until process exit. Plan: transfer
draw, fetch and compute diagnostic ownership at the existing `host.rs`
close report via `renderer/device.rs`, map owners and source siblings.
Write after releasing the renderer guard. Cover retained owners, repeated
close, drop, empty maps, failed output, unavailable/poisoned lock and off
controls with CPU fixtures. No device work. Same four CPU gates as above.

**Code `5e036da5`** on `wave-fl60-source`, separate for transplant.
`Host::close_window` calls `renderer/source_close.rs::SourceClose::report`
at the original kept-statistics site after lift queue stop. One existing
renderer `try_lock`; ordinary kept lines still run on every successful
acquisition. With tracing enabled, the first close claims a per-host atomic
flag shared with its traces. No per-lookup flag check. Take the three boxes
from the actual Modules and DispatchState Codes, stamp one common end
before emission, then release the guard before writing diagnostic records.
Every empty map still gets a begin/end pair. Output errors stop the write
without panic or replay; missing framing still rejects the sample. The
report owns the buffers only through synchronous emission. No new worker,
blocking renderer lock, queue, recorder, cache or presentation changes.

Busy, poisoned and partial map sets give a single opt-in
`source-miss incomplete reason=busy|poisoned|missing-map` instead of
coverage. Never retry a report, including from Drop. Discard accessible
traces on failed coverage. A busy owner cannot be stripped without its
lock: its original buffers stay inaccessible until another successful
close discards them or the owner goes away. No copy or pending report
is retained. Off has no flag allocation or source output.

### CPU verification, Dec 13 Windows, 1200 s each, no opt-ins

* `cargo test --locked -p gpu` shell 30524, 16:43:17–16:45:54, exit 0:
  8,370 passed, 45 ignored across 143 summaries including repeated targets.
  Seven new `renderer/tests/source_close.rs` fixtures passed. No CPU red
  run before implementation; live `835c0758` was the failing observation.
  Retained Modules/Codes with two failed builds and one empty map emit all
  three reports with the mutex available before writing, repeat kept lines
  and never duplicate on Drop. Empty close vs Drop-only each emit six lines.
  Busy/poisoned on/off, busy then Drop without retry, partial maps, ordinary
  off close and short writer cover terminal failure and suppression. Tests
  capture the fallback writer locally instead of sending it to stderr.
* `cargo fmt -p gpu --check` initially requested a line wrap; corrected,
  exit 0. `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  exit 0 (66524 → 82344; final after added cases 84888 → 83332,
  16:46:07–41). `cargo test --locked -p cli --test style` 80364 → 78556,
  16:46:07–32, exit 0, 2/2. `git diff --cached --check` clean.

Still unverified: live Windows stderr capture, clock/byte reconciliation,
search cost and exposure. Next separately granted pinned probe must show
all three complete streams and pass the window checks above.
