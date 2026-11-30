# Wave X4-PARITY: Final dual-backend parity

## Goal

Make the generated-C lift and native backends reach the same proven real
inFAMOUS user-main callsite/post-runtime boundary headlessly through the shared
`os` registry, with semantically comparable import traces.

## Required work

- Bridge generated-C import stubs from real guest CPU registers, stack, and XMM
  arguments into `os::Registry`, and bridge return values and callbacks back to
  the guest CPU. Dispatch is library-and-NID qualified, with bundled exports
  taking precedence. Do not fake successful imports.
- Make the lift runner consume X4-NATIVE process parameters, static
  TLS/DTV/TCB, module initialization order, main stack, VFS roots, and deliberate
  boundary metadata through shared models rather than duplicated constants.
- Use the sourced startup HLE implementations merged from X4-NATIVE. Unknown
  uncalled imports may remain named traps; every import called before the
  boundary must have a real implementation.
- Run the real lift package to callsite `0x93908a`, targeting user main
  `0x63b9c0`, then exit successfully through a deliberate stop. Do not initialize
  GPU or VideoOut.
- Rerun the real native backend to the same boundary.
- Compare semantic import traces by library, NID, name, result, and compatible
  call order. Normalize backend-only mechanics only where the trace schema
  permits it, and explain rather than hide differences.
- Keep `psxrs-build build ... --backend lift|native`; headless runners and
  harness reports identify the backend. Add a parity command or test if useful.

## Verification

- Cover synthetic argument, import, and callback parity and malformed import
  contexts.
- Build and run real release artifacts for both backends twice.
- Confirm each backend's semantic trace is identical across its two runs and
  that no runtime resources leak.
- Record trace and package hashes, build and cache timings, call counts, and
  boundary evidence.
- Keep formatting, Clippy, Rust tests, style checks, and the Python harness
  green.
- Preserve lift deterministic/cache behavior and existing native evidence.

## Out of scope

- First flip, GPU, and VideoOut work remain X5 or later.
- Keep real authorship and trailer metadata accurate.

## Completion

Produce the standard report only after all acceptance criteria and verification
steps are complete.

## Results

The generated-C runner now maps the lift-specific relocated guest images in a
sparse guest arena, establishes the native manifest's process parameters,
variant-II TLS/DTV/TCB, module order, two MiB stack, VFS roots, and deliberate
boundary, and transports real GPR, stack, XMM, memory, mapping, and return state
to the shared `os::Registry`. Bundled library-and-NID exports remain guest
targets and take precedence over host registry targets. Unknown imports retain
named traps.

The original `0xa06fa9` blocker was a valid shared-tail branch target reached
from generated function `0xa06f2c`. Dense heuristic roots made nearest-root
bounds assign that tail to another candidate and exclude it. Single-function
demand CFG traversal now follows branches without merging callees, recursively
records direct callees, and uses the enclosing FDE/sized symbol or next strong
metadata boundary. Runtime failures record target, source instruction, dispatch
kind, caller, and 16 target bytes. The two remaining runtime-demand roots are
qualified by the exact eboot SHA-256 in `demand_roots.tsv`:

- `0xb4a640`, bytes `554889e541574156`, a valid decoded indirect target.
- `0xa06f2c`, bytes `c7431400000000c7`, reached by indexed jump at `0xa06f06`.

The repeated indirect calls at `0x400082` came from the eboot's legacy reverse
constructor table, not unrelated functions. Discovery decodes `DT_INIT`, finds
the `R14` table-end address, walks backward with a 4,096-entry bound, resolves
each exact relocation, skips zero entries, and stops at `UINT64_MAX`. Every
addition passes the normal unsupported-instruction scan.

Both real backends run two equal lifecycles and deliberately stop at callsite
`0x93908a`, target user main `0x63b9c0`, with status zero. Each emits 663 import
calls and leaks zero mappings, handlers, or TLS slots; native also reports one
joined thread and three released module mappings. No GPU, window, or VideoOut
initialization occurs.

## Semantic parity

The ordered semantic projection is sequence, library, NID, registered name, and
result. All 663 projected records are equal with SHA-256
`349dce8f7456cd050c2d774533560be1d014aacdcfeba680a8dd08426322728a`.
The full lift trace hash is
`01606bf810b4200184acf08d1f7840d95e9eb3817fde44a2ec7c2139a38b75bb`;
the full native trace hash is
`a43a3f1edd0cb1112651db13bfd9a8a374da50523948af0e6b7af271b6b439e4`.
They intentionally differ because full records retain backend identity and raw
backend address mechanics: lift uses arena-relative guest stack/dynamic-memory
addresses, while native uses identity and host-stack addresses. Those fields,
plus backend/thread/caller metadata, are excluded only by `parity_eq`; no call,
name, or result is hidden.

## Build evidence

- Lift schema 2 records 53 demand functions and 1,272 demand instructions in
  addition to the accepted 45,194 functions and 2,334,215 instructions.
- Lift emits 707 chunks and 708 objects. Two cached builds each report 708 hits
  and zero misses and produce identical 227,031,552-byte images with SHA-256
  `455cc48e43b76593a4d4180cf612c14920f6be7048e96999ff77bf14b270fe31`.
- The recorded cached lift stages are load 9,955 ms, translate 1,935 ms,
  generate 3,180 ms, compile 221 ms, link 614 ms, total 16,082 ms. Manifest
  hashes differ when elapsed timings differ; executable and content hashes do
  not.
- Two native packages are byte-identical. Manifest SHA-256 is
  `359c65480162b471fc316af852f2e9336d20b8a24c981851c7e36e596ecdb429`;
  PE SHA-256 is
  `7ff91a421f078f41999b17d8404f1511f1825d6e3cc08768400aa24c4febee3f`.
  The measured native conversion took 1,507 ms and retained 1,012 imports and
  3,849 patches.

## Verification results

- `cargo build --release`: pass.
- `cargo fmt --all --check`: pass.
- `cargo clippy --all-targets -- -D warnings`: pass.
- `cargo test`, including style, malformed package/runtime contexts, shared
  Args/import/callback parity, demand-root qualification, and generated-C
  fixtures: pass.
- `PYTHONDONTWRITEBYTECODE=1 py -m unittest discover -s scripts -p
  '*test*.py'`: five tests pass.
- Real lift and native release builds and two-lifecycle runs: pass with equal
  semantic traces and zero leaked runtime resources.
