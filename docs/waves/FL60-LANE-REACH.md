# W-FL60-LANE-REACH — Windows X9 lift

## Plan

`0e4e45d5` allocation, `wave-fl60-lane-reach` from `560c9116`.
`4176e0f2` identified repeated immutable IR traversal. `2c5cbf0a`
measured 2.550 s in the lengths region, including other work; it
does not measure the removable scan alone.

In renderer `compute_lane.rs`, keep optional static reach inside each
successful compiled entry, selected only by `PSXRS_LANE_REACH=1`.
Pass it through `compute_lane_run.rs` at the existing lengths step;
share the actual binding filter in `compute_lane_for.rs`. Preserve
the default owned scan and the standalone callers. No cached ranges,
shader changes, backend changes or persistence.

Add CPU tests under `compute_lane` for real gfx7 compiles, distinct
modules, empty and multiple reaches, current descriptor boundaries,
first match, absent bindings, overflow and changing specializations.
Reject any difference in ordered lengths or compiled behavior.
Compare identical inputs using interleaved black-box batches,
separating cold preparation, retained bytes and hot filtering.

Serial 1200 s gates: `cargo test --locked -p gpu --lib lane_reach`
and its release form with `-- --nocapture`, `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets
-- -D warnings`, `cargo test --locked -p cli --test style`. CPU only.
Separate implementation and §5 report commits, no push.

## §5 report — Dec 13 2026

### Built

`6d6d5273`, Windows X9 lift, shared GPU renderer. Scan remains
the default. `PSXRS_LANE_REACH=1` alone selects reuse (read once
on the first renderer lane compile attempt). The process-wide
boolean holds no module data. A successful `LaneState.modules`
value owns the original module and pipeline key plus
`Option<Box<[(u32, u32)]>>`. `None` means scan; `Some([])` is a
valid empty plan. The existing `(Key, LaneFor)` lookup still
controls lifetime, including planning, unassumed and specialized
entries. A miss computes reach once after successful compilation
and existing cut dumps, not on refusal. No lookup by pipeline hash.

`compute_lane/reach.rs` now holds the shared filter originally in
`compute_lane_for.rs`. Both paths preserve reach order and find
the first current match. Absent bindings are omitted; present
zero lengths remain. Divide bytes by four, saturate to u32, then
cap at the module endpoint. The default retains the owned iterator;
the cached path copies pairs from the slice into a fresh result.
No cached guest data or dynamic length vector.

`compute_lane_run.rs` still reads formats, tables, stores and
buffer memory, in order, before the lengths step on every attempt
that reaches it. The existing comparison returns `Again` on
changed lengths; the next attempt takes its own entry. No changes
to error branches, cut selection, shader words, queue ordering,
disk formats or cache keys. Standalone `run_lane` passes `None`.
The `Lane` result enum moved alongside `LaneFor`, re-exported as
before to keep the standalone API and file limits.

### Tests

Six new CPU tests under `compute_lane/tests`, no pre-change test
failure: this removes repeated work, not a known output defect.
The tests inject both modes without mutating process environment.
They compile synthetic gfx7 instructions with the renderer's real
compile function and reuse the shader crate's CPU fixtures.

* Sorted maxima: four loads, two bindings reaching 5/6 dwords.
  Reversed and duplicate ranges, missing entries, 0/3/4/19/20/21
  bytes, 2^34, u64::MAX and a final shrink verify first match,
  truncation, overflow handling and exact ordered results.
* Isolation: one and 32 loads and a shared-memory cut deliberately
  use identical pipeline numbers. Reach differs (3 vs 33 on the
  first binding); the cut has a retained empty slice and both
  halves match the scan compile byte for byte.
* Specialization: a real `LaneState` map follows V# lengths
  12→13→11→0→4096 bytes. Four entries including planning. The
  proven key returns on growth, both short variants retain one
  additional conditional branch, and scan SPIR-V matches each.
* Refusals: identical short user-data errors and gfx10 compile
  refusals in both modes.
* Table V#: read 0x8000/4/8 for 20 and 19 bytes, stop on unreadable
  second word, then observe 32 bytes on the next attempt. Verify
  guest address order and lengths 5→4→error→5 in each mode.
* Timing fixture: equal lengths for every input on five compiled
  programs in debug and release. Only release runs timed batches.

### Verified

Windows x86_64 MSVC, rustc 1.99.0 `b940084d7`, Core Ultra 9 285K,
24 logical processors. Serial, 1200 s limit per command, UTC−05.
PIDs are PowerShell→Cargo; CPU is total host load at the endpoints.
All final commands exited 0, no device or source opt-ins.

```text
cargo test --locked -p gpu --lib lane_reach -- --nocapture
90052→90836 23:53:59–23:54:11 CPU 1→3%  6 passed
cargo test --locked -p gpu --lib lane_reach --release -- --nocapture
81224→87312 23:54:20–23:54:49 CPU 0→7%  6 passed
cargo test --locked -p gpu
72816→90992 23:54:59–23:57:02 CPU 0→4%  7876 passed, 0 failed, 45 ignored
cargo fmt -p gpu --check
71324→65580 23:57:34–23:57:46 CPU 0→0%  clean
cargo clippy --locked -p gpu --all-targets -- -D warnings
87236→15584 23:57:53–23:58:01 CPU 0→2%  clean
cargo test --locked -p cli --test style
88576→83956 23:58:07–23:58:30 CPU 0→0%  2 passed
```

Earlier focused debug/release 73588/81184 passed five tests;
86436 passed six after the table case. Formatting checks
74276/88588 requested wraps; Clippy 90212 flagged a range-index
loop in the timer. Applied wraps and enumerated mutable pairs.
Only a test line wrap followed the final GPU suite. Raw suite
output retained locally in `target/lane-reach-gpu.{log,err}`.

#### Release CPU comparison

`timing.rs`, PID 87312. Identical compiled module and same cycle
of eight prebuilt binding lists for both modes: unrelated first
binding, then reached bindings reversed with bytes
0/3/11/12/23/24/4096/u64::MAX. `black_box` on module, optional
plan, inputs and result. One warm batch each, eight pairs of
16384 calls per arm alternating scan-first and cache-first.
Median of batch means [min–max], ns/call, from printed samples.
Cold is a separate 16384-iteration mean of scan + box + drop
on the compiled module, not shader compilation or cold CPU caches.

| Loads | IR values | Held payload B | Cold ns | Scan ns | Cached ns |
|---:|---:|---:|---:|---:|---:|
| 0 | 6 | 0 | 10.39 | 11.42 [11.39–11.88] | 4.07 [3.89–4.83] |
| 1 | 12 | 8 | 90.11 | 50.63 [50.56–50.67] | 35.48 [35.36–35.57] |
| 4 | 28 | 16 | 94.31 | 55.35 [55.06–56.90] | 36.54 [36.35–37.23] |
| 32 | 168 | 16 | 170.22 | 135.57 [134.48–138.67] | 36.93 [36.35–37.65] |
| 128 | 648 | 16 | 402.42 | 363.79 [360.46–366.58] | 37.17 [36.58–43.60] |

`size_of` compiled value and its `Result` each rose 920→936 B:
**16 B inline even with reuse off**, not twice that. Enabled
payload is 8 B per distinct reached binding per successful entry,
not per load. Empty slices need no heap allocation. Excludes
allocator overhead, map slack, temporary scan capacity and the
per-attempt lengths vector. Failed entries retain no plan.

At two bindings, increasing IR size mainly raises scan cost.
For the one-load case the ~15 ns hot saving takes about six
visits to cover the measured preparation and drop; for 128 loads
the ~327 ns saving takes about two. These are fixture estimates.
One-use compiles and attempts refused before lengths can lose.

### Unproven

The prior 2.550 s region includes setup, dynamic filtering and
comparison. Neither removable time nor actual entry reuse, memory
growth, whole-dispatch cost or gameplay benefit follows from these
CPU numbers. No game, package, device, P:/E: or live run. The
CPU tests exercise the compile and length paths, not the device
loop. Keep opt-in pending a separately granted matched workload
checking specialization counts, lengths-region totals and parity.

### Slips

None.

### Questions

None.
