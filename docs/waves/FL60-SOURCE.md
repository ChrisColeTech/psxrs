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

`source-miss` stderr records are written on map drop, **not at row time**.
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
and coverage spanning the cut. Missing teardown, truncated output or a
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

## Live Windows lift probe — isolated `06171990`

Plan on `wave-fl60-source-live`: add `fl60-source-probe` to
`scripts/scenarios.toml`, restrict its exact supervised settings in
`scripts/play_preflight.py`, cover isolation and route in `test_play_*`.
Repeat the four visual gates, timed nine-second neon, endpoint after
neutral. Apply the above coverage and byte checks to walk +2…11 s
(split +6) and early neon +2…4.17 s from press acknowledgements.
No qualification or comparison. Follow lead ledger CPU, isolated release,
verified `fl60-source` copy, relink and single 02 gates in order.

### Harness and input pins (Dec 13, Windows local UTC−05)

`663b423c`: `PYTHONDONTWRITEBYTECODE=1 py -B -m unittest discover -s scripts
-p 'test_play_*.py'` (180 s, shell 78672, 16:16:48–50) exit 0, 171 passed.
New synthetic checks (no pre-change run) compare the expanded scout prefix,
nonce gates, timed press and post-neutral shots; reject wrong scenario,
missing/extra switches, altered base environment, missing frame rows,
wrong bus, missing snapshot, discovery, unsupervised or over-budget use.

Read-only `py -B -` 74372 16:17:05–07: reject reparse components, nonregular
files and file link counts other than one. SHA256 over default Python JSON
of sorted (package-relative POSIX name, lowercase file SHA256) pairs:
6,574 files `1097b3ce10c4ce52a1ae09702e8c6bd10a727fd1168590ff2ee7cb8b517b238c`;
6,327 cache bins `1fcff945f6b9a415ef2316bb3912adf20a72567b99a32a59dbf5f857116712da`,
pipelines `7c1a528e`. Original pair `ffc2bd0d`, image `f3bb72d8`, manifest
`ebe83ad2` match `155303` full pins; runner.c `34217976`. Helper 58652
verified incoming and Windows snapshot inventories against `d035597d`.

### Blocked at retained-image check — no launch

* `cargo test --locked -p gpu -p cli -p os` (1800 s, shell 81276 →
  cargo 82096, 16:17:05–16:20:30) exit 0. 312 summaries: 9,335 passes,
  45 ignored, no failures (includes repeated fixtures). No opt-ins.
* `cargo build --release -p cli --locked --target-dir target/source-host`
  (1800 s, 83452 → 82548, 16:20:39–16:21:28) exit 0. Release host SHA256
  `6c785d8221cbd5a440404f8f9007ef48ade3c383bcd0a829e3ef31ffecbb95b3`.
* `py -B -` (76380 → Python 75232, 16:21:38–45): checked original,
  `shutil.copytree` from `target/packages/fl60` to absent sibling
  `fl60-source` with `symlinks=True` to avoid following links. Repeated
  link and hash checks on both. All three inventories identical to above.
* `target/source-host/release/psxrs-build.exe relink --outdir
  target/packages/fl60-source -o FirstLight --machine` (900 s, 56628 →
  81824, 16:21:53–16:25:27) exit 0, **117/117 objects compiled again**
  due to a changed header item. Private stdout/stderr under `%TEMP%\opencode`
  `source-{cpu-81276,release-83452,relink-56628}.{log,err}`.
* `py -B -` (68200 → Python 82084, 16:25:40–44) exit 1 on retained-image
  assertion. No links. Original full inventory unchanged. Both cache
  inventories identical, including pipelines. Staged pair matches release
  host, `runner.c` unchanged, manifest `45c8e883`, 6,691 files aggregate
  `31c3a486b568d53b06129a8797f3f3db2564b32ceafc18005d720145220a288e`.
  Staged image `bd3ede3e35d34af31c0dfa7f54b93664b62a8dcf25ae351dc3a112f4535ca02f`
  differs from required
  `f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560`.
  `git diff --no-index` on `psxrs_cpu.h` shows four added lines at 211
  for an Apple-only `LX_MAC_CLOCK_STOP` branch of `lx_cancel_poll`.
  `psxrs_runtime.c` also differs. No Windows equivalence inferred.

Recorded cargo/build/copy/relink/check PIDs gone. Preserved the isolated
copy for review. No retry, bus 02 launch, live measurements or causal
ceiling. Recommend a new grant with a host built against the retained
image's matching header/runtime and fresh staging; do not bypass pins.
