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
arrays or allocate from unchecked array sizes. This table is intentionally recorded before codec
implementation and will be replaced with the command's measured output in the census commit:

| Kind | Blocks/arrays before implementation |
|---|---:|
| stored blocks | pending census |
| sparse blocks | pending census |
| Kraken blocks | pending census |
| raw entropy (0) | pending census |
| tANS entropy (1) | pending census |
| Huffman two-way (2) | pending census |
| RLE entropy (3) | pending census |
| Huffman four-way (4) | pending census |
| recursive entropy (5) | pending census |
| unknown entropy (6/7) | pending census |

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

## Risks

- Census must distinguish nested entropy arrays without trusting their declared sizes. A block that
  cannot be safely traversed stops with a named offset instead of being omitted from totals.
- Parallelism can multiply 256 KiB work buffers. The worker cap and one-block-per-job design bound
  live decode memory; full files are allocated only by explicit file-read, while range-read allocates
  exactly the caller's checked range.
- The references do not provide tANS/RLE implementations. Missing normative facts are a blocker,
  not permission to produce plausible bytes.
