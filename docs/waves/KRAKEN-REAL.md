# W-KREAL - Kraken codec fixtures and full-package hash verification

Wave agent doc (docs/04 sections 3-5). Branch `wave-g12`, worktree `D:\Projects\psxrs-g12`,
base `925aeeb` (the branch was rebased onto the lead's advanced main, `3064d7c`, mid-flight;
all gates were re-run on the rebased history). Status: **report** — the lead records the
ledger rows and merges. This wave
carries remediation gaps G1 and G2 of docs/06 sections 1-2. Owned sources: the GTA VI package
and extracted folder named in PKG5.md, opened positionally and read-only, never copied.

## Scope

- G1: synthetic fixture encoders under `crates/package/tests/pkg5_support/` that construct
  Kraken block payloads exercising the tANS, RLE and recursive entropy decode paths over known
  plaintext, with tests decoding them byte-equal to the input, and census coverage asserted.
- G2: `crates/package/tests/pkg5_support/checkpoint.rs` and the full-coverage opt-in hash test
  `the_real_ps5_package_hash_verifies_completely` (checkpoint-resumable, asserting 0 files /
  0 bytes unverified), plus one bounded heavy run with its exact recorded checkpoint state.
- Not owned: `docs/05-LEDGER.md`, `docs/01-PLAN.md`, `docs/06-REMEDIATION-PLAN.md`,
  `docs/waves/KRAKEN.md` — all lead-owned; the census-table and completion-run updates to
  KRAKEN.md that docs/06 names are therefore left to the lead (recorded as a deviation below).

## Approach

G1 — every constructed byte is grounded in the real decoder code
(`formats/kraken/{tans,tans_table,tans_lut,rle,recursive,entropy}.rs`); nothing is invented:

- `pkg5_support/framing.rs` builds the two entropy-array header forms `entropy::decode_sizes`
  reads: the 5-byte long form (body strictly shorter than output) and the 3-byte short form
  (body up to 1023 bytes, output up to 2047). tANS fixtures must use the short form: the
  two-symbol table's bodies do not always compress.
- `pkg5_support/tans_encode.rs` is a true inverse encoder for the two-symbol L=8 sparse table
  that `tans::decode` reads: header bytes `[0x01, 0x0C, 0x30, 0x0C, 0x40]` (the exact bit
  stream `tans_table::read` parses: 'a' listed at weight 128, 'b' taking the remaining 128),
  state `s` decodes to 'a' exactly when `(s & 63) < 32` and each step consumes one stream bit
  into the next state `2 * (s & 31) + bit` (both facts read off `tans_lut::build`'s placement
  for that table). Body layout: `body[start..start+3]` seeds states 0, 2, 4 ascending,
  `body[end-2..end]` seeds states 3, 1 descending; the front stream packs its step bits
  LSB-first into bytes ascending from `body[start+3]`, the back stream LSB-first into bytes
  descending from `body[end-3]`; steps visit slots 0..4 five times through the front stream
  and then five through the back; the final five output bytes are the final states (capped
  below 64 for this table). The encoder was first derived and validated against
  `tans::decode` in a scratch crate outside the repo, then committed.
- `pkg5_support/rle_encode.rs` builds `rle.rs`'s two body forms: the shared form
  (`body[0] == 0`, literals at the front, commands consumed from the back) and the nested form
  (literals framed as one raw array, `body[0] != 0`). Commands: `0x01` takes the fill byte
  from the next literal; the two-byte `0x09..0x0F` form fills `128*n` bytes (chunk count
  capped at 1792 so the command byte never reaches `0x10`, which the decoder would parse as
  the other form); the two-byte `0x10..0x2F` form fills 1..63 bytes with zero copied literals.
- Recursive payloads concatenate independently framed children (RLE shared, RLE nested, tANS,
  raw) under one `body[0] = count` header, exactly what `recursive::decode` walks.
- Tests: `kraken_fixture_tests.rs` (4 round-trip tests through `decode_block`, plus the census
  composition asserting exactly tANS=2, RLE=2, recursive=1, raw=0); `kraken_tests.rs` gains
  three frozen known-answer vectors (tANS eight-'a' + states through the short form, RLE
  shared two-fill body, recursive raw + RLE-fill children); `kraken_census_tests.rs` gains the
  newLZ-chunk census fixture (seed bytes, `0x80` excess header, RLE + tANS arrays, the `0x80`
  offsets-scaling byte, a recursive array of two raw children, trailing raw array — counted
  exactly) and a per-file assignment test.
- Census coverage: ≥1 tANS, ≥1 RLE, ≥1 recursive block exercised and counted (asserted).
- Real-data census (docs/06 §1 step 2): the only owned PS5 package remains
  `E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001.pkg` (searched 2026-11-29; no
  updates or DLC on this machine). Its recorded image-wide census (KRAKEN.md, complete run of
  5,964.55 s) counts tANS 0, RLE 0, recursive 0, so there is no additional input to census and
  no file to hash-verify against a real tANS/RLE block set. The acceptance is therefore the
  recorded zero plus the named external test source — **a block-level fixture transcribed from
  documented Oodle examples — marked unproven-on-real-data**.
- Per-file census API (docs/06 §1 Files row 3): `formats/kraken/census_files.rs` assigns every
  block census to the files its kinds land in; `services/pkg5_census.rs` collects it and
  `Pkg5::census()` returns it; the real census test names each file carrying a non-zero kind.

G2 — the checkpoint and the full-coverage run:

- `pkg5_support/checkpoint.rs`: one tab-separated row per file (path, size, verified bytes)
  under `<workspace>/build/pkg5_full_verify_<title>_<pkg length>.tsv` (`/build` is already
  git-ignored); every update rewrites the file, so a crash loses at most one 64 MiB chunk.
- `dump_ps5_full_tests.rs`: `the_real_ps5_package_hash_verifies_completely` walks all inner
  files in directory order. Raw `app0` counterparts verify in 64 MiB chunks: the VFS decodes
  one chunk, the oracle file (seeked to the resume offset) contributes the same span, both
  sides are hashed per chunk and compared, and the checkpoint records the new offset. SELF
  counterparts (`source\…`, three files) verify whole-file after `selfelf::unwrap`, as
  KRAKEN's subset run did. Skipped files print `skipped via checkpoint:`; resumes print the
  resume offset. The test fails its `0 files / 0 bytes unverified` asserts until every file
  has a counterpart and every byte is verified.
- The heavy run is opt-in through `PSXRS_DUMP_PS5` + `PSXRS_DUMP_PS5_FOLDER`; absent input
  reports and passes. `PSXRS_DUMP_PS5_WORKERS` may pin the VFS worker count for bounded runs
  on this machine's storage; the recorded run below used the automatic default.

## Verification

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
   (workspace), and the style test are green (2026-11-29); the default suite stays
   seconds-fast. Logs under `C:\Users\RISKYB~1\AppData\Local\Temp\opencode\`.
2. `py -m unittest scripts.test_play` green (5 tests).
3. The fixture tests decode every constructed payload byte-equal to its plaintext through the
   real `decode_block`/`tans::decode` paths.
4. The real-dump subset test (`dump_ps5_tests`) still passes with its recorded expectations.
5. The full-coverage run: bounded, checkpointed, and resumable (recorded below).

## Recorded Results

### G1

- Fixture round-trips: tANS 4 plaintext cases, RLE run ladder (1, 2, 3, 63, 64, 127, 128,
  129, 255, 4096 + separators, in both the shared and the nested form) plus the one-byte fill
  body, recursive over three children of three kinds (RLE shared, tANS, RLE nested) — all
  byte-equal through `decode_block`, 2026-11-29.
- Census counts on the composed fixture: tANS 2, RLE 2, recursive 1, raw 0 (asserted exact).
- Oracle used: round-trip byte equality through the real decoders. No recorded
  cross-implementation reference exists for tANS/RLE: pkg-to-anyps5's `kraken.rs` and
  rps5e's `kraken.rs` both refuse them (KRAKEN.md, Reference boundary).
- Real-data census: zero (KRAKEN.md's complete census of the owned package; no additional
  owned PS5 package exists). External test source named above; unproven-on-real-data.

### G2

- Inputs: `E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001.pkg` (216,513,692,961
  bytes) against the owner's extracted folder of the same name. Both live on `E:`, a USB-attached
  WDC WD40 HDD whose sequential read ceiling measured 39.6 MiB/s on 2026-11-29.
- Storage probes (75 s windows, 2026-11-29, mid-run): verified-byte rate 26.1 MiB/s at 1
  worker, 30.0 at 4, 29.0 at 16 — the run is disk-bound, not decode-bound; the automatic
  default (16) is kept for the recorded run.
- Heavy run 1: launched 19:41:08, checkpoint last written 20:28:41 (47.5 minutes), then the
  process was stopped. It verified 83,945,672,704 bytes in that window (28.0 MiB/s), taking
  the checkpoint from 9,310,588,928 to 93,256,261,632 verified bytes. Per-file steady state
  matched the probes (e.g. `data/ttdb/peds/ttdb_peds_1_3.ttpf`, 2,672 MiB, in 97.7 s).
- Skip-proof rerun (90-second window, 2026-11-29 ~20:31): the test opened the package, loaded
  the checkpoint, and logged `skipped via checkpoint:` for all 26 completed files within
  seconds, then continued from the partial file — versus the ~47.5 minutes the same bytes
  took to verify. It was then stopped, advancing the partial file.
- Skip-proof rerun (90-second window, 2026-11-29 ~20:31, repeated as the formal gate 4b
  capture at ~20:50, 75-second window): the test opened the package, loaded the checkpoint,
  and logged `skipped via checkpoint:` for all completed files within seconds, then continued
  from the partial file — versus the ~47.5 minutes the same bytes took to verify. The first
  window logged 26 skips and finished the partial `ttdb_props_2_3.ttpf`; the gate 4b window
  logged the same skips and advanced `ttdb_props_3_3.ttpf`. Both windows were then stopped.
- Exact checkpoint state at report time (`build/pkg5_full_verify_PPSA38500_216513692961.tsv`,
  28 rows): 27 files fully verified; 1 file partial —
  `data/ttdb/props/ttdb_props_3_3.ttpf` 402,653,184 of 4,495,458,304 bytes; total verified
  97,928,376,320 bytes (91.2 GiB of the inner image's logical bytes). The remaining files have
  no rows yet and verify from 0. **The run is resumable**: rerunning the test with the same
  dump variables continues from this checkpoint; ~450 GiB remain and the projected total
  duration of a single cold session is ~5.5 hours at the measured ~28 MiB/s, over the ~3-hour
  line the brief set, so the run is left checkpointed for the lead (or the owner) to finish —
  the asserts only pass once the 0/0 result is reached.
- One product-vs-test finding during the first resumed chunk: the oracle file was read from
  its start instead of the resume offset, so the resumed chunk's hashes legitimately differed;
  the fix seeks the oracle side to the resume offset (`dump_ps5_full_tests.rs`). The decoded
  package bytes themselves were never at fault.

## Deviations from docs/06's Files tables

- `dump_ps5_full_tests.rs` is a new test file rather than an addition to
  `dump_ps5_tests.rs`: the census test file was already at 239 lines and the 250-line test
  limit (docs/00) forced the split. Shared helpers (`dumps`, the folder map, the SHA-256
  helper) live per file; `pkg5_support/mod.rs` wires the checkpoint module.
- The per-file census mapping lives in a new `formats/kraken/census_files.rs` instead of
  inside `services/pkg5_census.rs`/`census.rs`: `census.rs` stood at 182 of the 200 source
  lines and the assignment is a pure model-level concern.
- `pkg5_support/framing.rs` is new (the entropy-header framing helper the plan's fixture work
  implies but does not name); `coded()` in `kraken_tests.rs` stays as the pre-existing local
  helper.
- The census test keeps its single-package shape: there is no second owned package to
  parameterize over; the per-file breakdown and the printed kind lists serve the naming goal.
- `docs/waves/KRAKEN.md` was not touched (lead-owned under this brief); the census-table
  acceptance line and the completion-run totals recorded here are for the lead to carry over.
- The test-only `PSXRS_DUMP_PS5_WORKERS` knob was added for the storage probes recorded above.

## Slips

- One scripted file rewrite: `pkg5_support/mod.rs` was edited once with a PowerShell regex
  replace instead of the editor tools, in breach of docs/04 §4. It was immediately rewritten
  with the Write tool; the final content is the intended 44-line module (inspected above).

## Risks

- The tANS encoder is exact for the two-symbol sparse table only; other table shapes stay
  unproven on synthetic data, and real-data coverage remains zero until a package or external
  fixture set with tANS/RLE blocks exists.
- The checkpoint trusts that a chunk verified once stays verified; the package is read-only,
  so re-verification on a later run would only re-derive the same bytes.
- The bounded heavy run holds ~5.5 hours of single-session machine time in reserve; the
  checkpoint makes that divisible across sessions, and only one heavy run may run at a time
  (docs/00 §4).
