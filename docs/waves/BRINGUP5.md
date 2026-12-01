# W-BRINGUP5 - PS5 per-title bring-up with the fix loop

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `9b92221`.

Sources, per the owner's direction ("add this initial run as a wave and let's see how far we get;
add follow-up waves as needed"): every PS5 title present under `E:\Games\PS5` at run time. The set
is enumerated from the folder contents each session; no title list is hardcoded here, in code, or
in any command. A title may be present as a folder dump (plain, or the dump-tool layout `app0` +
`sce_sys` + `source`) and as a `\x7FFIH` package; each readable root is censused. The sources are
read-only: nothing is written into them, and the owner's `psxrs.ini` and `run.log` beside them are
left alone. Folders of other projects in the same directory (`GTA6-Kyty*`) are not psxrs sources
and are skipped by their bytes (no `param.json`/`param.sfo` layout psxrs reads) or by the session.
Runtime evidence lands under `target/` (ignored) and as command transcripts in
`docs/waves/evidence/`.

## Goal

The W-BRINGUP loop on PS5: find out how far a PS5 title's startup gets on the shared HLE, fix what
is small and well-defined in-wave, and name what needs its own wave (PS5-only libraries, AGC,
RDNA shaders, structural items) with scope and evidence. This is an initial run: the deliverable
is the measured boundary and the proposed follow-up waves, not a flip.

## Method (binding; docs/04 section 4 verification tiers, the owner's W-BRINGUP direction)

1. **Census and static diff first.** Each source root's import inventory, by library and NID,
   against the `os` registry as it is after W-BRINGUP: how many of the 736 unresolved NIDs
   (ledger G3) are covered, and what the rest are by library. `psxrs-build bringup <source>` is
   the tool; it is extended where a PS5 source needs it.
2. **Implement in batches without game runs.** Small, well-defined functions first: kernel,
   libc/POSIX, threads, time, and the PS5 forms of calls the registry already has. Each does the
   caller-visible work, has unit tests with mock `Args`, and records its provenance
   (`console-sourced` / `reference-matched` with the reference path and line) in this doc. Facts
   come from the rps5e, AnyPS5, shadPS4Plus and PS4Recomp clones under `D:\Projects`; no code is
   transcribed (docs/02 section 2.8).
3. **Then build and run.** The lift backend first, through `psxrs-build build`'s scheduler at
   Below Normal with a `--jobs` cap and a memory watchdog (the title is about 5.2 M instructions;
   other waves are building on the same machine). Every instruction the translator refuses is
   named, the crypto gaps (AES-NI, VAES, SHA-NI, PCLMULQDQ, VPCLMULQDQ; 2,708 sites at W-L2)
   included, and lowered with tests. Then one run at a time, GPU 1, to see how far startup gets;
   what the run exposes is fixed in source with a test that fails before and passes after.
4. **Name what needs its own wave.** Written below as proposed follow-up waves; the lead owns the
   ledger.
5. Full gate (`cargo fmt --all -- --check`, workspace clippy `-D warnings`, `cargo test`) before
   each report and at commit boundaries.

## Sharing `crates/os` with W-X6 and W-X78

Three waves add to `crates/os` at once. This wave's HLE lives in new files, one concern per file;
the only lines it touches in shared files are registration lines (`lib.rs` `mod` lines, the
`register_*` call list). `main` is merged into `wave-bringup5` often. Another wave's files are not
edited beyond such lines.

## Expected files

- `docs/waves/BRINGUP5.md`: this doc; `docs/waves/evidence/bringup5-*.txt`: transcripts.
- `crates/build/src/cli/bringup.rs` (and a sibling file if it grows): PS5 names in the diff.
- `crates/os/data/ps5_nid_names.tsv` or an extension of the existing name table: PS5 NID names,
  checked byte-equal against the pinned rps5e merged exports.
- `crates/os/src/ps5_*.rs` / `startup_*.rs` (new files only): the batches, with
  `crates/os/tests/*_queries.rs`.
- `crates/translator/src/*` (new files for new lowering families) with `crates/translator/tests/`.
- Whatever the first run exposes in `loader`, `relinker`, `build/src/lift`.

## Verification

1. The static diff of every enumerated root is recorded below, before and after each batch.
2. Unit tests cover every implemented function's caller-visible behavior, malformed arguments
   included; default `cargo test` stays seconds-fast.
3. The lift build's outcome is recorded: functions, instructions, chunks, wall time, peak memory,
   refused instructions by name.
4. The real run's boundary is recorded by library, NID and name, with the import count before it.
5. Runs end by themselves or are closed by PID; no owned process remains.

## Limits

No AGC, PM4, Vulkan, shader, audio, pad, movie, save or gameplay claim. A boundary inside a
PS5-only subsystem is recorded and proposed as a wave, not worked around.

## Decisions (owner away; docs/04 section 6)

Recorded as they are made, each with the sources checked.

## Static diff

(filled from the first run of the verb)

## Batches

(filled as they land)

## Build and run

(filled from the first build)

## Proposed follow-up waves

(filled as the run names them)

## Handover

Nothing built yet. Next step: run `psxrs-build bringup` on each enumerated root and record the
diff.
