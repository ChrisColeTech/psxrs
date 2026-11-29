# W-KRAKEN - full Kraken and package VFS

Wave agent doc (docs/04 sections 3-5). Branch `wave-kraken`, worktree
`D:\Projects\psxrs-kraken`, base `e5d5741`. This is KRAKEN-FULL from docs/01 section 2.
Owned sources are the GTA VI package and extracted folder named in `PKG5.md`; the package is
opened positionally and read-only and is never copied or extracted.

## Goal

Finish the PS5 package read path with tANS (entropy 1), RLE (3), and recursive entropy (5),
bounded parallel block decoding, and a read-in-place VFS offering list, stat, range-read, and
file-read. Every decoded span has checked input bounds and exact output size. Unsupported entropy
values remain named errors rather than guessed output.

## Reference boundary

- `pkg-to-anyps5/src/kraken.rs` implements raw and two-/four-way Huffman only; it explicitly
  refuses tANS, RLE, and recursive arrays.
- `rps5e/crates/ps5pkg/src/kraken.rs` implements recursive concatenation with an eight-level
  nesting limit, but explicitly refuses tANS and RLE.
- Therefore those references establish framing and recursive behavior, not tANS/RLE behavior.
  tANS and RLE will be implemented only from documented Oodle/newLZ facts and checked fixtures.
  If those facts do not settle a field, the decoder will refuse it by name rather than infer it.

## Entropy census

The first code change is a read-only census which visits every resolved compressed block in the
owned package and reports block kind plus every entropy-array type. It does not decode unsupported
arrays or allocate from unchecked array sizes. The complete pre-implementation run finished in
5,964.55 seconds on 2026-11-29:

| Kind | Blocks/arrays before implementation |
|---|---:|
| stored blocks | 53,944 |
| sparse blocks | 0 |
| Kraken blocks | 2,160,869 |
| raw entropy (0) | 3,016,754 |
| tANS entropy (1) | 0 |
| Huffman two-way (2) | 14,166,082 |
| RLE entropy (3) | 0 |
| Huffman four-way (4) | 0 |
| recursive entropy (5) | 0 |
| unknown entropy (6/7) | 0 |

Command: `PSXRS_DUMP_PS5=<pkg> cargo test -p package --release --test
dump_ps5_tests the_real_ps5_package_reports_a_complete_entropy_census -- --nocapture`. The counts
sum to 2,214,813 resolved blocks and 17,182,836 entropy arrays. The owned package therefore cannot
serve as a tANS/RLE/recursive correctness oracle; those codecs require independent documented
fixtures and remain unproven on this package even after implementation.

The opt-in test uses `PSXRS_DUMP_PS5`; absent input skips immediately. Any unsupported or unknown
value is a named error carrying package path, physical offset, and field until its decoder lands.

## Plan

1. Add entropy header inspection and a package census API/test, run it over the complete owned NAPS
   block map, record exact counts here, and commit before adding codecs.
2. Split tANS, RLE, and recursive decoders by concern under `formats/kraken/`, keeping every source
   below 200 lines. Add known-answer or round-trip fixtures plus truncation, malformed-size,
   excessive-nesting, unsupported-value, and exact-output tests.
3. Add bounded parallel range decoding. Worker count is clamped to the requested count, available
   parallelism, and touched block count. Jobs produce indexed block results and are copied in index
   order, so output and errors are deterministic. Header sizes are validated before allocations.
4. Add `services/pkg5_vfs.rs` and related models/constants. The VFS lists and stats normalized inner
   paths and reads a whole file or checked range directly from the package. Each read opens its own
   read-only file handle, making concurrent calls independent; errors retain package, physical or
   logical offset, and field.
5. Extend synthetic package tests with ranges crossing stored/compressed/sparse boundaries and
   concurrent deterministic reads. Keep real checks opt-in through `PSXRS_DUMP_PS5` and
   `PSXRS_DUMP_PS5_FOLDER`.

## Expected files

- Updated: `formats/kraken/{mod,entropy}.rs`, `formats/inner/{mod,read}.rs`,
  `services/{mod,pkg5}.rs`, relevant constants/models, `tests/kraken_tests.rs`,
  `tests/pkg5_tests.rs`, and `tests/dump_ps5_tests.rs`.
- New, split as needed: `formats/kraken/{tans,rle,recursive,census}.rs`,
  `services/pkg5_vfs.rs`, VFS/census models, and focused tests below 250 lines.
- Narrow PKG5 changes only route reads through the VFS. No changes to `front`, `config`, `build`,
  or `services/probe.rs`.

## Verification

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and the
   workspace style test are green; the default suite remains seconds-fast.
2. Codec fixtures prove exact output and reject truncated headers/bodies, oversized declarations,
   malformed states/runs, recursive overflow/depth, trailing bytes, and entropy values 6/7.
3. Parallel tests compare worker counts 1 and N byte-for-byte and verify the configured bound.
4. VFS tests cover list/stat/file/range, missing paths, offset overflow, concurrent reads, and ranges
   crossing stored, compressed, and sparse blocks.
5. The opt-in real census records all block and entropy counts. The real VFS range test crosses a
   block boundary in one file.
6. Hash verification covers every file below 256 MiB, `eboot.bin`, and at least one file per observed
   codec/run kind unless the complete 540.70 GiB image finishes in-session. The report records exact
   unverified file and byte totals and does not claim complete equality without a full run.
7. The heavy run records total MiB, wall time, bounded worker count, aggregate MiB/s, and MiB/s per
   thread against the 55 MB/s/thread reference. Only one heavy run executes at a time.

### Worker comparison and diagnosis

The apples-to-apples benchmark set is the merged PKG5 baseline: every inner file at most 16 MiB
plus `eboot.bin`, in package list order. It is exactly 108 files, 295,297,060 logical bytes
(281.6 MiB), 122,952,651 physical compressed bytes, 1,189 physical reads per trial. Four trials
alternated order to balance cache state; every run produced the same aggregate SHA-256:

| Trial | Order | Workers | Wall | Aggregate |
|---:|---:|---:|---:|---:|
| 1 | 1 | 1 | 2.928 s | 96.2 MiB/s |
| 1 | 2 | 16 | 0.558 s | 504.8 MiB/s |
| 2 | 1 | 16 | 0.544 s | 517.4 MiB/s |
| 2 | 2 | 1 | 2.901 s | 97.1 MiB/s |
| 3 | 1 | 1 | 2.947 s | 95.6 MiB/s |
| 3 | 2 | 16 | 0.534 s | 526.9 MiB/s |
| 4 | 1 | 16 | 0.533 s | 528.6 MiB/s |
| 4 | 2 | 1 | 2.817 s | 100.0 MiB/s |

Median: one worker 2.914 s / 96.6 MiB/s; 16 workers 0.539 s / 522.1 MiB/s aggregate
(32.6 MiB/s/thread). The corresponding median focused stages were approximately 1.902 s physical
read, 0.896 s decode, 0.087 s assembly for one worker; parallel worker-time sums were 2.317 s read,
1.169 s decode, 0.088 s assembly. Parallel work costs more total CPU/I/O time but overlaps enough
to reduce wall time 5.4x. The data was cache-resident from prior verification; alternating order
prevents a systematic second-run advantage but does not establish cold-storage throughput.

The original 71.34 s / 30.6 MiB/s figure timed package reads together with folder-oracle reads,
two SHA-256 passes, and SELF handling, so it was not decoder throughput. The corrected default hash
run verified 123 files below 256 MiB plus `eboot.bin` (2,180.5 MiB): package reads took 1.85 s,
while complete oracle verification took 4.63 s. The measured automatic default is therefore
`min(available_parallelism, 16)`; one worker remains explicit through `open_with_workers`.
The default produced 1,176.6 MiB/s aggregate / 73.5 MiB/s/thread on that warm run, above PKG5's
87.6 MiB/s single-thread aggregate baseline, but no cold-cache 55 MiB/s/thread claim is made.

A package range read crossed an inner block boundary in
`data/ttdb/graphics/ttdb_graphics.ttpf`. The remaining 62 files total 578,278,740,160 bytes and
were not hash-verified; complete package/folder equality is not claimed by this wave.

## Risks

- Census must distinguish nested entropy arrays without trusting their declared sizes. A block that
  cannot be safely traversed stops with a named offset instead of being omitted from totals.
- Parallelism can multiply 256 KiB work buffers. The worker cap and one-block-per-job design bound
  live decode memory; full files are allocated only by explicit file-read, while range-read allocates
  exactly the caller's checked range.
- The benchmark establishes the faster mode for the owner's current cache/storage state, not cold
  media. An uncached source on slower random-access storage may favor explicit one-worker mode.
- The references do not provide tANS/RLE implementations. Missing normative facts are a blocker,
  not permission to produce plausible bytes.

Lead rerun recorded in ledger: 1 worker 95.4 MiB/s vs 16 workers 510.2 MiB/s (this doc's medians:
96.6 and 522.1 MiB/s).
