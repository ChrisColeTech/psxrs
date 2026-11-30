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
