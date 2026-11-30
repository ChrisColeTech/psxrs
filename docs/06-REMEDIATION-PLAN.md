# 06 - Remediation plan

The six open gaps from the 2026-11-29 audit (docs/05 §Audit) and how each closes. Every gap is real:
each one is a documented boundary where the product works on the inputs it was verified against and is
unproven beyond them. The rule that governs remediation: **a gap rides the wave that naturally touches
it, or gets a dedicated verification slice only when it blocks a wave.** Nothing here opens feature
work; no gap adds a crate, and no gap changes a merged wave's recorded numbers.

The audit's ledger corrections are recorded in docs/05. Commit ids are intentionally not used as the
source of truth because local history was rewritten while correcting attribution; paths, wave docs and
the ledger are authoritative. Every gap section names its exact files and the function or section that
changes. New directories/files follow docs/00's rules (data files as `.tsv`/`.bin`, no
`utils`/`helpers` modules, test files below 250 lines).

## 1. G1 — Kraken tANS/RLE/recursive codecs exercised only by synthetic data

What: KRAKEN implemented all three codecs behind the owned package's back, and the pre-implementation
census (docs/waves/KRAKEN.md) counted zero tANS, RLE, and recursive entropy arrays in the GTA VI
package. Only memcpy and Huffman decode paths ever touched real bytes.

Why it matters: any future PS5 title, update, or DLC that packs tANS or RLE blocks decodes through
code with no real-data coverage. A silent corruption there defeats the hash-oracle habit the package
lane is built on, because the corruption is introduced before the hash is taken — the folder oracle
would catch it only if a matching extracted folder exists.

Remediation:

1. Extend the synthetic mini-package encoder (`crates/package/tests/pkg5_support/`) to emit entropy
   kinds 1 (tANS) and 3 (RLE) and recursive (5) blocks, with known-answer fixtures carrying exact
   expected bytes; extend `crates/package/tests/kraken_tests.rs` with round-trip and malformed-input
   cases per kind (this part is already merged; the fixture set stays and grows).
2. Census other owned inputs for real coverage: run
   `PSXRS_DUMP_PS5=<pkg> cargo test -p package --release --test dump_ps5_tests
   the_real_ps5_package_reports_a_complete_entropy_census -- --nocapture` over any additional owned
   PS5 package (updates and DLC are candidates) and record counts in the wave doc.
3. If a real tANS/RLE block set is found, hash-verify those files against the owner's extracted
   folder, or against an independent reference decode recorded as an evidence file (G6 convention).
   pkg-to-anyps5's `kraken.rs` cannot serve: it refuses tANS and RLE (KRAKEN.md §Reference boundary).
4. Deferred until a real source exists: recursive-entropy proof beyond fixtures; cold-storage
   throughput claims.

Acceptance criteria: a census test over some owned package reports ≥1 tANS or ≥1 RLE block, and every
file containing one decodes hash-equal to a reference (folder oracle or recorded independent decode);
the proving command and counts are recorded in docs/waves/KRAKEN.md. If after census over all owned
inputs no such block exists, the acceptance is the recorded zero plus a named external test source
(A block-level fixture transcribed from documented Oodle examples) marked unproven-on-real-data.

Priority: quality (nothing owned today hits these paths). Size: M (census runs are hours; fixtures
are small).

**Files**

| Path | Verb | What changes |
|---|---|---|
| `crates/package/tests/kraken_tests.rs` | update | extend `tans_sparse_table_known_answers`, `rle_one_byte_body_fills_exact_output`, and `recursive_arrays_concatenate_nested_outputs` with more known-answer vectors; split the file first if the additions would pass 250 lines |
| `crates/package/tests/kraken_census_tests.rs` | update | extend `unsupported_entropy_types_are_counted_before_decode` and `recursive_arrays_count_their_children` to census fixtures that contain tANS/RLE/recursive kinds alongside stored/Kraken blocks |
| `crates/package/src/services/pkg5_census.rs` | update | expose a per-file entropy-kind breakdown API so the real census test can name which files carry which kind |
| `crates/package/tests/dump_ps5_tests.rs` | update | parameterize `the_real_ps5_package_reports_a_complete_entropy_census` over additional owned packages; add `every_real_entropy_kind_hash_verifies` asserting tANS/RLE files hash-equal to a reference |
| `crates/package/src/formats/kraken/{tans.rs, rle.rs, recursive.rs}` | update | only if a new fixture exposes a defect (fix the product, not the test) |
| `docs/waves/KRAKEN.md` | update | the census table gains the new package/kind counts and the acceptance outcome |

## 2. G2 — 62 files / 578,278,740,160 B decoded unverified

What: the KRAKEN hash run verified 123 files below 256 MiB plus `eboot.bin` (2,180.5 MiB); the
remaining 62 files, 578,278,740,160 B, decode but were never compared to the folder oracle
(docs/waves/KRAKEN.md §Worker comparison).

Why it matters: a block-map, sparse-region, or decode error that only affects large archives stays
invisible until the runtime serves corrupted bytes to a game — at X5 or later, where it presents as a
title bug rather than a package bug.

Remediation:

1. Add a resumable full-coverage mode to the opt-in package/folder test: the run records a checkpoint
   (per-file verdict and offset) to the ignored `build/` area, so the 540.70 GiB decode splits across
   sessions; a single trial re-runs only unverified files. One heavy run at a time (docs/00 §4).
2. Run it to completion against the owner's GTA VI package/folder pair; record the final totals in
   docs/waves/KRAKEN.md.
3. Deferred: cold-storage throughput numbers during the same run (different question, same machine
   constraints); verification of any package without a folder oracle stays bounded by G1's rules.

Acceptance criteria: `PSXRS_DUMP_PS5=<pkg> PSXRS_DUMP_PS5_FOLDER=<folder> cargo test -p package
--release --test dump_ps5_tests -- --nocapture` passes with the report stating 0 files and 0 bytes
unverified; docs/waves/KRAKEN.md carries the date, wall time, and totals.

Priority: quality. Size: L (machine-hours, not code; the checkpoint code is the S part).

**Files**

| Path | Verb | What changes |
|---|---|---|
| `crates/package/tests/pkg5_support/checkpoint.rs` | create | resumable per-file checkpoint (verdict, offset) written under the ignored `build/` area; a re-run skips verified files |
| `crates/package/tests/pkg5_support/mod.rs` | update | wire the new `checkpoint` module into the shared test-support module |
| `crates/package/tests/dump_ps5_tests.rs` | update | add `the_real_ps5_package_hash_verifies_completely`: full package vs folder oracle, checkpoint-resumable, asserting 0 files / 0 bytes unverified |
| `docs/waves/KRAKEN.md` | update | record the completion run's date, wall time, and final totals (0 unverified) |

`.gitignore` needs no change: `/build` is already ignored, so checkpoint state stays out of git.

## 3. G3 — 736 unresolved NIDs in the GTA VI relink

What: R1's GTA VI conversion leaves 736 import slots unresolved (docs/waves/R1.md), matching X2's
census (docs/waves/X2.md). They bind to host libraries that do not exist yet.

Why it matters: the relinked image cannot pass `main` on the native backend until each slot binds to a
bundled export or a registered host function; an unknown NID traps by name. The C-lift backend needs
the same resolution through the shared `os` registry. Unresolved imports also mask which libraries a
title actually uses first — the real HLE order for X5.

Remediation:

1. Extend the census verb to partition unresolved NIDs by module and library with stable identities
   (`crates/loader`, using the ID-to-name maps W-X4F added in `crates/loader/src/formats/
   identifiers.rs`), and record the GTA VI partition as data.
2. At W-X5 entry: import PS4 module/NID name facts (OpenOrbis / ps4libdoc, README credits) as data
   files under `crates/os/src/constants/` naming rule; register the resolved subset in the shared
   `os::Registry` (`crates/os/src/registry.rs`); every remaining slot keeps a named refusal —
   `Unimplemented` by function name, never a made-up success (docs/00 §2).
3. Deferred: implementing any HLE function body (X5's own work); binding the PS5-side equivalent
   tables beside it.

Acceptance criteria: the census output partitions all 736 by library with zero unknown-library IDs;
a native run of the GTA VI package reaches the first unimplemented function as a named
`Unimplemented("sce…")` (or a registered host return), and unknown-NID trap count is 0; both numbers
recorded in the wave doc carrying the work. Note: this gap gates the real-title runs (W-X4 after its
two sub-waves, W-R3), not the synthetic X4-LIFT/X4-NATIVE boot fixtures.

Priority: blocks real-title execution (W-X4/W-R3 on a real image, and W-X5's first flip). Size: L.

**Files**

| Path | Verb | What changes |
|---|---|---|
| `crates/loader/src/services/census.rs` | update | partition the unresolved set by module and library in the same pass that sets `counts.unresolved_imports` |
| `crates/loader/src/model/report.rs` | update | `Counts` gains the per-library unresolved fields; `CensusReport`'s serde output extends |
| `crates/build/src/cli/census.rs` | update | print the unresolved-by-library block after the existing counts |
| `crates/build/src/constants/words.rs` | update | add the partition's label constants |
| `crates/build/tests/cli_tests.rs` | update | assert the printed partition on a synthetic census fixture |
| `crates/loader/tests/dump_tests.rs` | update | assert the GTA VI partition (736 total, zero unknown-library IDs) on the real sources |
| `crates/os/data/ps4_nid_names.tsv` | create | NID→name facts from OpenOrbis/ps4libdoc as a data file (docs/00 §2 rule) |
| `crates/os/src/nid_names.rs` | create | load the `.tsv` (`include_bytes!`) and expose name lookups for `os::Registry` registration |
| `crates/os/src/lib.rs` | update | wire the new `nid_names` module |
| `crates/os/tests/shared_hle.rs` | update | add registered-name coverage: a resolved NID answers by name; an unimplemented one refuses as `Unimplemented("sce…")` |

## 4. G4 — Web execution path unproven

What: L2's wasm SIMD128 lowering is structurally gated (emitted C checked for 16-byte halves,
unaligned-safe access, two-half 256-bit traversal) but never compiled or run; no emsdk installation
exists on this machine (docs/waves/L2.md §Recorded Verification).

Why it matters: the Web lane is part of the plan's primary-backend premise (docs/01 §0); the gate
proves shape, not semantics — a wrong two-half traversal or an unaligned load assumption would pass
every current test and fail in a browser.

Remediation (carried by W-L4, only when the owner asks for Web Play):

1. Install emsdk as a machine tool (not a repo dependency); compile the existing generated-SIMD128
   fixtures with it.
2. Run the same differential corpus L2 uses natively (10,000 edge/random iterations, MXCSR
   equivalents) through the wasm build; record results per the G6 evidence convention.
3. Deferred: wasm64, workers, and the browser harness beyond the first passing fixture.

Acceptance criteria: an emsdk-compiled SIMD128 fixture passes the L2 differential corpus with
checksum equality, and the wave doc records the emsdk version, the command, and the result; if the
corpus cannot pass, that is the finding, recorded, not normalized.

Priority: hygiene until W-L4 is requested; then it blocks W-L4. Size: M.

**Files**

| Path | Verb | What changes |
|---|---|---|
| `crates/translator/tests/generated_c.rs` | update | add an `PSXRS_EMSDK=1`-gated path that compiles the generated SIMD128 fixture with `emcc` instead of llvm-mingw |
| `crates/translator/tests/simd_generated_c.rs` | update | run the L2 differential corpus (10,000 edge/random iterations, checksum equality) against the wasm build |
| `crates/translator/src/{c_simd.rs, c_header.rs}` | update | only if the wasm corpus fails (fix the product, not the test) |
| `docs/waves/L2.md` | update | replace "Web execution remains unproven" with the recorded emsdk run and its evidence path |
| `docs/waves/evidence/l2-wasm-corpus.txt` | create | the run's summary per the G6 convention (emsdk version, command, result) |

## 5. G5 — physical Sony pad delivery unproven

What: P1 proved the shared event path with synthetic DualSense reports and real keyboard/control
transitions, and logged a real connect event, but no physical button transition was observed during
automated runs (docs/waves/P1.md §Send-Back Verification).

Why it matters: the HID monitor's real-report decode path (`crates/input/src/services/platform/
hid_discovery.rs`, `hid_device.rs`) never carried a genuine button change end to end; a report-format
or routing defect would surface only when a game needs real input — at X8, the worst time.

Remediation (carried by W-X8, the harness/input wave):

1. During the first interactive menu-navigation scenario, run a `play.py` scenario with the DualSense
   connected and drive at least one real button transition (cross/press, menu navigate).
2. Assert the transition appears as a named event in the run's metrics rows and input-event log, and
   as a checkpoint in the scenario route.
3. Deferred: DS4 and XInput physical verification to the same session where those pads are attached;
   no synthetic substitutes count for this gap.

Acceptance criteria: the scenario report shows ≥1 physical (non-synthetic, non-keyboard) button press
and release pair with its source named, and `py scripts/play.py <scenario>` exits 0 on-route; the
report path recorded in the wave doc.

Priority: quality. Size: S.

**Files**

| Path | Verb | What changes |
|---|---|---|
| `docs/waves/X8.md` | create | the wave doc at the W-X8 brief (docs/04 §3.4); carries this gap's acceptance record |
| `scripts/scenarios.toml` | update | add a pad-transition scenario (press/release through the physical pad, not the pipe) |
| `scripts/checkpoints.json` | update | add the menu-navigation route checkpoint the scenario asserts |
| `scripts/play_report.py` | update | attribute input events to their source (`hid`, `pipe`, `keyboard`) in the report, if the field is not already present |
| `crates/input/src/services/platform/hid_discovery.rs` | update | only if a real report misroutes (fix the product, not the test) |

## 6. G6 — lead-rerun benchmark numbers not traceable to stored artifacts

What: five waves' ledger numbers are lead reruns with no stored artifact (docs/05 §Gaps table:
PKG5, KRAKEN, L1, L2, X3); heavy evidence lives in ignored `target/r1-evidence/`-style paths by
design, so nothing in-repo backs the figures.

Why it matters: reruns on different machine/cache state produce different numbers (the audit found
five such pairs); without a stored artifact, the ledger's figures cannot be re-derived or challenged,
and two authoritative documents disagreed until the audit's cross-reference notes.

Remediation:

1. Adopt the convention: each measuring test/probe also writes a small text or JSON summary
   (command, date, host, medians, totals) under `docs/waves/evidence/` when run — committed, a few
   hundred bytes each, produced by the tool itself (`cargo test … -- --nocapture` output trimmed to
   the report block); large binaries stay out of git per docs/00 §3's data-file rule.
2. On the next natural rerun of each of the five waves' benchmarks (not on demand), store the
   evidence file and update the ledger row and wave doc to cite it, replacing the pair with one
   number.
3. Open question for the owner (docs/01 §4 style): whether a permanent artifact store beyond the
   committed summaries is wanted for heavy outputs (multi-GB logs, full census dumps); until
   answered, summaries only.
4. Deferred: retroactively generating artifacts for numbers never re-run (the cross-reference notes
   stand as the record).

Acceptance criteria: every "Numbers recorded" cell for waves verified after this plan cites an
in-repo evidence path that exists; the five historical pairs shrink as reruns land evidence files;
`git ls-files docs/waves/evidence/` shows one file per stored run.

Priority: hygiene (immediate convention; gradual coverage). Size: S.

**Files**

| Path | Verb | What changes |
|---|---|---|
| `docs/waves/evidence/README.md` | create | the convention: what a summary contains (command, date, host, medians, totals), the opt-in gate (`PSXRS_EVIDENCE=1`), the size budget |
| `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md` | update | §5 gains one bullet: measuring tests store their evidence summary under `docs/waves/evidence/` when gated |
| `docs/01-PLAN.md` | update | §4 gains the owner open question: a permanent artifact store for heavy outputs beyond the committed summaries |
| `crates/package/tests/kraken_bench_tests.rs` | update | `print_row`/`print_median` also emit the evidence summary when gated |
| `crates/translator/tests/simd_benchmark.rs` | update | same opt-in summary emission for the scalar/SIMD128/SIMD256 medians |
| `docs/05-LEDGER.md` | update | process note: future "Numbers recorded" cells cite their `docs/waves/evidence/` path |

`.gitignore` needs no change: `docs/` is tracked, and the summaries are a few hundred bytes each;
large binaries stay out of git per docs/00 §3.

## 7. G7 — X4-LIFT real build blocked by code ownership and unsupported sites

What: production assembly reaches all 61,651 functions / 2,525,652 instructions in the inFAMOUS input,
but refuses 353 unsupported records covering 77,552 sites. The set includes data-like decoding admitted
by conservative CFG roots plus genuine missing semantics. No incomplete output was published.

Remediation: partition each site by strong/weak code ownership; exclude only bytes proven non-code,
then implement every genuine instruction family through translator semantics. `NOP` and `VDPPS` bulk
counts are separately measured; privileged I/O and malformed operand forms remain named until proven
code. Re-run a clean build, cached build and deterministic output hash.

Acceptance: **resolved on `wave-x4-lift`.** The accepted 45,194-function/2,334,215-instruction strong
set has zero unsupported records. The clean 355-object build and all-hit rebuild produce the identical
223,956,480-byte image SHA-256 `c3060027038f1456c3839d51f977f499ed0afcdb50a2ba17b2ff2abfc4e74ac7`.
The headless runner stops through shared `os` at `libc:zr094EQ39Ww`. Carrier: W-X4-LIFT.

## 8. G8 — X4-NATIVE real startup binding and metadata incomplete

What: native binding now has 1,012 valid relocation slots and zero unknown library ids, but 421 host
imports are unresolved and the real runner lacks process parameters, PRX `DT_INIT`, module TLS and
main-thread startup metadata. It refuses before executing guest code.

Remediation: partition/import names through the shared registry; implement sourced startup HLE facts;
emit and consume process/module/TLS metadata; initialize bundled modules in dependency order; execute
to a deliberate main/post-runtime boundary with repeatable cleanup.

Acceptance: no zero/unbound import slot; every unimplemented call is named; the real native runner
reaches the documented boundary twice with identical trace and no leaked mappings/threads/TLS/handlers.
Carrier: W-X4-NATIVE; shared HLE bodies later serve C-lift too.

Closed by W-X4-NATIVE: all 1,012 slots bind nonzero, the 421 host slots use sourced shared-`os`
implementations or named traps, real process/TLS/stack metadata is consumed, and the release runner
reaches callsite `0x93908a` for main `0x63b9c0` twice. Its 663-call semantic traces match and cleanup
reports zero mappings, threads, TLS slots, and VEH handlers retained. Full evidence and inventory:
`docs/waves/X4-NATIVE.md`.

## Summary

| Gap | Carrier | Priority | Size | Files | Status |
|---|---|---|---|---|---|
| G1 Kraken codecs synthetic-only | dedicated verification slice beside the package lane (rides any wave reading the PS5 package) | quality | M | 6 update | open |
| G2 62 files / 578,278,740,160 B unverified | same dedicated verification slice (checkpoint run to completion) | quality | L | 1 create + 3 update | open |
| G3 736 unresolved NIDs | W-X5 entry work (census partition first, at any time) | blocks real-title execution | L | 2 create + 8 update | open |
| G4 Web execution unproven | W-L4 (on request) | hygiene; blocks W-L4 once requested | M | 1 create + 4 update | open |
| G5 physical Sony pad delivery | W-X8 | quality | S | 1 create + 4 update | open |
| G6 evidence artifacts | convention landed; next natural reruns close historical rows | hygiene | S | evidence README + per-run summaries | in progress |
| G7 X4-LIFT unsupported/code ownership | W-X4-LIFT | blocks lift real build | L | loader/translator/build/tests | closed |
| G8 X4-NATIVE imports/startup metadata | W-X4-NATIVE | blocks native real run | L | os/relinker/runtime_native/tests | closed |

## Sequencing

- G6 lands first: the convention is free and every later remediation and wave records evidence under
  it. No wave depends on it.
- G3's census partition (step 1) can run immediately — it is read-only loader work — and its
  resolution is W-X5 entry work. The synthetic W-X4-LIFT and W-X4-NATIVE waves do not wait on any
  gap; G3 gates only the real-title runs that follow them (W-X4 on a real image, W-R3).
- G1 and G2 share one dedicated verification slice because they are the same run shape (package
  census + hash verification); it runs beside any wave under the one-heavy-run rule (docs/00 §4) and
  blocks nothing.
- G5 waits for W-X8's interactive scenario; G4 waits for an owner request for W-L4.
- No gap changes a merged wave's status. The docs/05 issue list mirrors every open gap and closes a row
  only when this document's acceptance criterion is met.
