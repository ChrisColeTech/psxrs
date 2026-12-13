# W-FL60-DRAW-LRU — X9 CPU prototype

Base `9478a6fd`, Windows `wave-fl60-draw-lru`. Prior live evidence
`487fdd82`: 43,052 Draw evictions in 150 walk intervals, 318.155 ms
oldest-entry scans. That is elapsed work, not a prediction of frame gain.

## Plan and falsifier

Keep `Kept` as both default and oracle. Only Draw with `PSXRS_DRAW_LRU=1`
uses a private address → slot index and a bounded circular doubly linked
list in `renderer/draw_lru.rs`. Oldest is the head. A present lookup moves
its slot to newest *before* validation (including failed remakes). Replace
in place. When full, recycle the head, remove its old address, rotate once.
No additional guest reads, victim data cache, dependencies or other cache
policy changes. `sources.rs` and `source_miss.rs` share this dispatch.

Measure selection **and** full-slot maintenance in the observed eviction
interval, nested in insertion. Do not time hits in miss telemetry. Instead
measure complete `Sources::get` loops including hit refresh, validation,
loads, allocations and destruction with telemetry off. CPU A/B/A/B: scan
then indexed, repeat; cyclic overflow, mixed ~8% absent, hot hits. No
timing assertions. Reject on any victim, result, identity, read, watch,
error or capacity divergence. A cheaper selection timer alone does not
qualify: require lower total mixed and thrash times in both pairs and
report the hot-hit cost. No live grant or claim about frame exposure.

Use only the five CPU commands in lead `docs/05` (1200 s each).

## Implementation `541164c5`

`constants/prepare.rs` names the switch. Selection happens at construction,
not on lookup. `Store::Scan` delegates to unchanged `Kept` for off, Fetch
and Compute. `Store::Indexed` preallocates up to 1,024 slots and a KeyMap
index. Slot storage is 32 KiB at capacity on this 64-bit host (key, Arc,
two indices), plus the hash table. No unbounded stale queue. A newest hit
needs no edits; an oldest hit rotates the head; an interior hit unlinks
and appends. A singleton is its own newest. At zero capacity the incoming
key itself is the reported victim. Only the returned Arc survives.

The existing observer sees the actual victim once. In indexed mode
`search_ns` covers head selection, index removal/insertion, rotation and
value swap. The initial presence probe, allocation, observer call and old
value destruction are outside that subinterval but inside `insert_ns`.
Legacy search still covers only the scan. **Do not compare search alone.**
Lookup refresh is outside both timers, including on failed validation.
No hit clocks added. Diagnostic mode must be identified from run settings.

## CPU evidence — Dec 13 Windows, all five gates exit 0

* `cargo test --locked -p gpu`: 8,375 passed, 45 ignored across 143
  summaries (including repeated targets). Six focused debug tests.
* `cargo fmt -p gpu --check`: corrected initial module order and stamp
  formatting; final clean. `cargo clippy --locked -p gpu --all-targets
  -- -D warnings` clean. `cargo test --locked -p cli --test style`: 2/2.
* `cargo test --release --locked -p gpu --lib draw_lru -- --nocapture
  --test-threads=1`: six correctness cases plus timed fixture passed
  (shell 61492 → cargo 72336, 17:04:09–17:05:14). No pre-change red
  run: baseline was correct but scanned all live entries.

`tests/draw_lru.rs` checks exact flag/kind selection; 16,384 deterministic
operations at each limit 0/1/2/3/31/97 against `Kept` (every lookup,
replacement, insertion and victim, ring links and bounds); three cycles at
1,024/1,025; and failed remake refreshing the oldest with survivor identity,
eviction, quick-return and timer checks. `tests/source_miss.rs` compares
dirty equal, changed, failed validation/remake, stamps and Arc identity,
plus 4,096 seeded source operations with changing bytes and injected read
errors. Same returned generation, errors, reads in order and watch stamps
with indexed diagnostics on and off as scan off.

### Release A/B/A/B, ns per complete warm source lookup

| Workload | Calls per arm | Makes per arm | Scan A1 | Indexed B1 | Scan A2 | Indexed B2 |
|---|---:|---:|---:|---:|---:|---:|
| Cyclic 1,025 | 200,000 | 200,000 | 1571.77 | 306.77 | 1575.21 | 307.94 |
| Mixed 8% | 1,000,000 | 80,000 | 243.86 | 138.56 | 242.84 | 140.61 |
| Hot 1,024 | 2,000,000 | 0 | 119.74 | 122.54 | 119.34 | 119.56 |

`tests/draw_lru_cost.rs` precomputes keys and warms each fresh map twice.
Overflow starts with key 1,024; mixed inserts two unique keys per 25,
otherwise visits the newest 256 by stride 73. Hot visits all by stride
73. Stable mock memory, 8 then 1,280 B on load, unchanged after first
stamped compare. Each arm checks expected makes and ordered result
checksum. Timed loop includes discarded Arcs and eviction destruction,
not setup or final map teardown. No source diagnostics.

Mixed saved 105.30 and 102.23 ns/op; overflow saved 1,265.00 and
1,267.27 ns/op. Hot cost +2.80 and +0.22 ns/op. Both mixed and overflow
pairs pass the CPU screen. Two pairs do not establish significance.
The scan arm shares the new dispatch, so this does not bound default
overhead against the old binary. Synthetic keys, stable watch responses
and cheap loaders cannot predict title behavior or GPU overlap.

Next falsifier, **only under separate grant**: compare matched pinned
walk bursts for byte/eviction parity and total insertion cost, then
diagnostic-off paired full intervals including low-miss controls. Reject
if hot overhead offsets the burst reduction or the work is hidden.
No device, title, package or relink run in this wave.
