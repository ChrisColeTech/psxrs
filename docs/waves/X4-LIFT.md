# W-X4-LIFT - Production C-lift build and runner

Wave agent doc (docs/04 sections 3-5). Branch `wave-x4-lift`, worktree
`D:\Projects\psxrs-x4-lift`, corrected-main base `52e5932`. Source owned read-only: the inFAMOUS Second Son PS4
folder (`CUSA00223`).

## Goal

Turn X2 loader output and the L1-L3 translator/runtime into a deterministic production C-lift build.
Publish complete lift packages atomically, reuse content-addressed objects, and run them headlessly
through the shared `os` boundary until success or a named unresolved HLE import.

## Plan

1. Expose loader executable bytes, module identity, bounded function extents, imports, and exception
   metadata through backend-neutral model values. Preserve module boundaries and reject overlapping,
   empty, out-of-range, or unowned instruction extents.
2. Decode and translate every discovered function. Aggregate every unsupported or invalid instruction
   by stable name, guest RIP, and count; a nonempty list is a build failure and publishes nothing.
3. Emit stable runtime headers, function tables, and fixed-size C chunks ordered by module and guest
   address. Include module identity and resumable metadata in generated tables.
4. Compile chunks in parallel with the bundled llvm-mingw clang and the measured L1/L2 flags. Key each
   object by compiler identity, flags, runtime header, and chunk bytes; write cache entries atomically.
5. Link deterministically with the lift runner/runtime shim and publish the executable, generated
   metadata, and manifest by atomic directory rename.
6. Add a headless runner that validates package hashes and dispatches through the existing shared `os`
   registry. Unknown HLE imports stop by library and NID; no import is faked.
7. Extend `psxrs-build build <source> --backend lift --outdir <dir>` to run the pipeline and print
   manifest counts, hashes, cache hits/misses, and per-stage elapsed times.

## Expected Files

- `crates/loader/`: narrow production-image/function assembly API and synthetic fixtures.
- `crates/translator/`: production translation assembly and deterministic chunk metadata.
- `crates/runtime/`: package validation and headless lifted runner support.
- `crates/build/`: lift toolchain, object cache, atomic publisher, manifest, CLI, and tests.
- `docs/waves/X4-LIFT.md`: plan and recorded production evidence.

## Verification

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, style tests,
   Python harness tests, and `cargo build --release` pass.
2. A synthetic multi-module image compiles, links, and runs through a shared OS NID and callback trace,
   then exits zero. Malformed extents and unsupported instructions fail with module, RIP, name, count.
3. Two identical synthetic builds prove object-cache reuse and byte-identical clean outputs.
4. A release inFAMOUS build reports exactly 61,651 functions and 2,525,652 instructions, then a second
   build reuses cached objects and a clean rebuild is byte-identical. Build time, output size, cache
   hits/misses, and hashes are recorded here.
5. The real package runs headlessly as far as the current shared registry permits and stops at the
   first named unresolved library/NID rather than returning a made-up result.

## Limits

No shared `os` HLE implementation changes, native backend changes, front, GPU, window, audio, input,
gameplay, or claim of real-title `main` parity. X4-NATIVE owns shared HLE expansion concurrently; this
wave consumes only the existing `os` interface.

## Results

- Loader production assembly retains module identity, imports, exception/resume ownership, and every
  discovered root. It assigns each reachable instruction to exactly one bounded function and rejects a
  build unless assembled function/instruction totals equal the X2 census exactly.
- Translator production input accepts non-contiguous owned instruction extents, relocates each module
  into a deterministic address partition, emits one declaration header rather than declarations in
  every chunk, and scans every instruction before generation. Failures aggregate by module and name
  with the first guest RIP and exact count.
- The lift CLI stages generated headers, tables, chunks, runner, objects, executable, and JSON manifest.
  Objects compile in parallel with `-O2 -fno-vectorize -fno-slp-vectorize`; cache keys include compiler
  identity, flags, include policy, header, and source. Linking disables the PE timestamp. Publication
  replaces the output directory only after every stage succeeds.
- The opt-in synthetic production fixture compiles and links with llvm-mingw, runs the lifted entry and
  exits zero. Its second build has zero misses, all objects are cache hits, and the executable SHA-256
  is unchanged. Existing shared-OS tests prove the lift adapter's NID/callback trace and named unknown
  import, but generated-C-to-Registry import bridging is not yet present.
- G7 partitions the original 77,552 unsupported sites exactly: 19,507 came only from X2's unqualified
  relocation/addend or unbounded indirect candidates; 22,742 were outside an FDE, sized function symbol,
  or next-strong-root bound; 35,303 were retained for semantics. The production graph additionally
  proves 3,726 compare-bounded indexed jump-table targets, adding two function roots and 35,221 accepted
  instructions that X2 had decoded only as anonymous blocks.
- The accepted real set is 45,194 functions and 2,334,215 instructions. The manifest retains the full
  X2 census (61,651/2,525,652), records 16,459 conservative-only functions and 226,658 excluded
  instructions by the two reasons above, and records the two/35,221 strict-table-only additions.
- Genuine coverage adds `NOP`/pause/prefetch/fence, BMI1, atomic exchange/compare-exchange, double shifts,
  sign extension, byte swap/MOVBE, flag/stack operations, loops, string operations, `VDPPS`/`VDPPD`,
  `VLDDQU`, and saturating word addition. Privileged I/O, segment access, `HLT`, `INT`, and `UD` sites
  retain exact context in the G7 oracle and lower to explicit runtime exception outcomes, never no-ops.
  The accepted strong set has zero unsupported records.
- The clean real build took 330.414 seconds with 0 hits/355 misses. It emitted 354 deterministic C
  chunks and 355 objects; `lift-image.exe` is 223,956,480 bytes with SHA-256
  `c3060027038f1456c3839d51f977f499ed0afcdb50a2ba17b2ff2abfc4e74ac7`. A second identical build took
  17.724 seconds with 355 hits/0 misses and the same size/hash. Cached manifest stages were load 8.962 s,
  translate 2.003 s, generate 3.662 s, compile 1.689 s, link 0.483 s, total 16.981 s. Header SHA-256 is
  `ed52603022eb902abb0be33b2513c4fabe3dc911cfb90b34432c4dcaa36247c5`.
- The packaged runner validates the image hash, enters the existing shared `os::Registry`, and stops by
  name at requester `eboot.bin`, slot `0x1093c50`, import `libc:zr094EQ39Ww` because it is not registered.
  Exit 1 is the accepted split boundary; no guest result or HLE success is fabricated.

## Acceptance Status

G7 is closed on this branch. Synthetic and real generation, parallel compile, cache reuse, clean
byte-identical output, manifest, atomic publication, and the named shared-OS boundary are verified. Real
main/HLE parity remains deliberately outside this split and follows X4-NATIVE/shared-HLE integration.
