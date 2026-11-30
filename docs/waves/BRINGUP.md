# W-BRINGUP - DUMPS per-title bring-up with the fix loop

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup`, worktree
`D:\Projects\psxrs-bringup`, base `c89ddd5`.

Sources, per the owner's direction: every PS4 game present in `P:\Games\PS4\DUMPS` at run time.
The set is enumerated from the folder contents each session; no title list is hardcoded here, in
code, or in any command, and no title has special status. A title folder may hold several readable
source roots (folder dumps, fake packages, patch packages); each root is censused and recorded, and
the root whose `param.sfo` reports the greatest version is the title's run source, chosen from the
bytes at run time. The inFAMOUS folder under `P:\Games\PS4\RECOMPS` is historical evidence only and
is never run by this wave. Runtime evidence lands under `target/` (ignored) and as command
transcripts in `docs/waves/evidence/`.

## Goal

Bring every DUMPS title up on the shared HLE using the fix loop. A title's bring-up is complete for
this wave when its real-run boundary is the GPU side (the VideoOut family or named graphics
imports) or a named structural failure this wave is actively fixing - never a silently recorded
missing function. G12 (lift TLS/dlopen cycle at caller `0x1402189c8`) is expected to reappear and
is diagnosed and fixed here.

## Method (binding, docs/04 section 4 verification tiers)

1. Enumerate DUMPS at run time. Census each readable source root (read-only, fast) and statically
   diff its NID-level import inventory against the `os` registry's implemented set. The diff is the
   worklist; most of it needs no real run.
2. Implement missing HLE backend-neutral in `crates/os`, one concern per file, each function with
   focused unit tests using mock `Args` (seconds). Amended no-stub policy (docs/00 section 2):
   caller-visible work with the best available values, tagged `console-sourced` or
   `reference-matched` with reference path/line in this doc. Facts are checked against the
   shadPS4Plus, PS4Recomp, AnyPS5(-ps4) and rps5e clones under `D:\Projects` and reimplemented in
   our Rust; no reference code is copied.
3. Only when a title's static diff is exhausted for its reached surface, run it for real (one heavy
   run at a time) to discover dynamic boundaries: demand roots, TLS/dlopen cycles (G12), loader
   gaps, retail/SELF variants. Fix what the run exposes in-wave.
4. Full gate (fmt --check, workspace clippy -D warnings, cargo test --workspace, release build,
   real runs) at commit and wave boundaries only.
5. NID facts go in `crates/os/data/ps4_nid_names.tsv`, verified byte-equal against the pinned rps5e
   merged exports at `D:\Projects\rps5e\crates\ps5nid\data\merged_exports.tsv`.

## Expected files

- `crates/os/src/registry.rs`: implemented-set enumeration for the static diff.
- `crates/loader/src/services/` and `crates/loader/src/model/`: NID-level missing import inventory
  (no disassembly, seconds-fast).
- `crates/build/src/cli/bringup.rs`: the `psxrs-build bringup <source>` verb - census summary plus
  the implemented-vs-missing diff with names.
- `crates/os/src/startup_*.rs`: one concern per file for each newly implemented HLE group, with
  `crates/os/tests/` query tests using mock `Args`.
- `crates/build/src/lift/` and `crates/os/src/startup_tls.rs`: the G12 diagnosis and fix.
- `crates/os/data/ps4_nid_names.tsv`: new NID name rows, byte-equal verified.
- `docs/waves/evidence/bringup-*.txt`: command transcripts and counts.
- `docs/waves/BRINGUP.md`: this doc, with the per-title status table below filled from run-time
  results.

## Verification

1. Unit tests cover every implemented function's caller-visible behavior with mock `Args`,
   including malformed arguments (seconds-fast; `cargo test`).
2. The static diff for every enumerated source root is recorded below with implemented vs missing
   counts, before and after the wave's HLE work.
3. Every title's real run either stops in the VideoOut/graphics family by its own named trap, or
   stops at a named structural failure with an in-wave fix or exact evidenced diagnosis (G12).
4. Runs end by themselves; zero owned processes remain; only owned PIDs are closed.
5. Full gate at commit boundaries: `cargo fmt --all -- --check`, workspace clippy with warnings
   denied, `cargo test --workspace`, `cargo build --workspace --release`.

## Limits

No PM4 execution, Vulkan, present, window, shader, GPU, audio output, pad delivery, movie, save,
or gameplay claim: the GPU side is the boundary, not a deliverable. Reference projects supply
facts only (docs/02 section 2.8). If a run stops at a sourced but unimplemented operation before
the GPU side, the exact next call is recorded by name and becomes the next worklist item; it is
never silently recorded.

## Per-title status

Rows are added from run-time enumeration results only (census counts, static diff before/after,
real-run boundary, commands, package stats); the row set is evidence, not a source list.

| Title id | Census (executables/imports/unresolved) | Static diff before -> after | Real-run boundary | Evidence |
|---|---|---|---|---|
| CUSA03235 | 10 / - / 736 | 521 missing (baseline) -> in progress | lift: `Unimplemented libkernel:m5-2bsNfv7s` (`scePthreadCondattrInit`, rps5e merged exports), the next worklist item | `docs/waves/evidence/bringup-milestone1-20261130.txt` |

## Session 2 (takeover, 2026-11-30)

The previous session's uncommitted work was committed unchanged as a checkpoint (`6e6e13e`) and
`main` merged in (`1af8024`: W-BP's capped compile and G13's demand bounding; the one conflict, the
usage text, keeps both lines). Gate fixes: a constant assertion and two test files' `expect` allowances.

Milestone 1, Estival lift (all builds through W-BP's scheduler at Below Normal inside the scratch
job-object harness):

1. **G13 proven on the real build.** With this wave's relocation-target seeding, the lift now emits
   216.8 MB of C in 73 chunks (largest 3.18 MB) instead of 983 MB in 712, and 125,749 demand
   instructions, equal to the unique demand addresses. Clean build 200 s, peak 4.9 GB, 24 compilers at
   Below Normal, probe 0.75 ms late on average. The same seeding previously never finished (two runs
   stopped after 20 and 31 minutes).
2. **Structural fix: jump tables were never recognized in production.** The run stopped at a dispatch
   to `0x14200fd99` from the indirect jump at `0x14200fa92` (libc `movsxd`/`add`/`jmp` switch). Two
   causes: production functions were decoded from instruction extents with an empty image, so no table
   could be read; and the bounding `cmp` sat five instructions before the `jmp`, outside the 4-wide
   window. Now each module's virtual image (`loader::formats::virtual_image`) is attached to its
   functions, the bound is searched six instructions back from the table load and refused if the
   selector is written in between, duplicate targets give one case, and a value outside the table
   dispatches rather than falling through. Tests: `translator/tests/jump_tables.rs` (5).
3. **Boundary now:** the run reaches `scePthreadCondattrInit` (`libkernel:m5-2bsNfv7s`), unimplemented
   by name. The static worklist continues from there.

## G12 status

Open at wave start: lift main loops a libc TLS/dlopen cycle (sixteen `__tls_get_addr` at caller
`0x1402189c8` returning the same block, under mutex lock/unlock cycles) while native passes the
region. Suspected DTV-presence handling for dynamic modules. Diagnosis and fix recorded below
when a run reproduces it.

## Provenance for new functions

Every newly implemented behavior carries `console-sourced` or `reference-matched` with the
reference path/line in the table added by the implementing commit.
