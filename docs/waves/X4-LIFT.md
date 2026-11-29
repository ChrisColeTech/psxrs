# W-X4-LIFT - Production C-lift build and runner

Wave agent doc (docs/04 sections 3-5). Branch `wave-x4-lift`, worktree
`D:\Projects\psxrs-x4-lift`, base `4d2950d`. Source owned read-only: the inFAMOUS Second Son PS4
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
- The real inFAMOUS preflight assembles the required 61,651 functions and 2,525,652 instructions in
  5.229 seconds, then correctly publishes nothing. It finds 353 unsupported records at 77,552 sites in
  the X2
  conservative reachable set, including 45,394 `NOP`, 3,232 `VDPPS`, 5,010 `OUTSD`, 4,868 `OUTSB`,
  3,096 `INSB`, 1,954 `INSD`, privileged/system forms, segment registers, and malformed SIMD operand
  forms. Treating these as no-ops would violate the named-failure rule.

## Acceptance Status

Synthetic generation, parallel compile, cache reuse, deterministic executable output, manifest, and
atomic publication are verified. The real production build, its second cached build, clean rebuild,
output size/hash, and headless unresolved-HLE stop remain blocked by uncovered translator semantics and
X2's intentionally conservative code ownership. No real artifact or boot claim is made.
