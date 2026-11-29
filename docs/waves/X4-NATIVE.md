# W-X4-NATIVE - Real native startup

Wave agent doc (docs/04 sections 3-5). Branch `wave-x4-native`, worktree
`D:\Projects\psxrs-x4-native`, base `4d2950d`. The owned source is the inFAMOUS Second Son PS4
folder (`CUSA00223`), read-only. Runtime evidence is written only below ignored `target/`.

## Goal

Extend the R1/R2 native backend from synthetic execution to the real inFAMOUS package. Bind every
relocation slot to a bundled export or a library-qualified shared OS implementation, establish process,
module, TLS, stack, and callback state in guest startup order, then deliberately stop at a sourced
`main` or post-runtime boundary before GPU initialization. Two runs must exit zero with equal semantic
import traces and no retained mappings, threads, TLS slots, or handlers.

## Plan

1. Convert every R1 import record into a runtime binding. Resolve bundled exports first by library and
   NID, then the shared `os::Registry`; reject duplicate, unknown, unbound, and zero-valued slots.
2. Map the real package and patch each relocation slot before final memory protection. Initialize guest
   process parameters, module state, static TLS, process callbacks, main-thread stack, initializers, and
   finalizers in the order established by ELF metadata and sourced startup behavior.
3. Extend shared `os` only for startup calls observed in the deterministic trace. Implement libkernel
   and libc memory, thread/synchronization, time, VFS, module/sysmodule, user, and process behavior from
   reference facts and title call sites. Unknown calls retain their identity and arguments, then trap.
4. Mount `/app0` read-only from the owned game folder. Put writable save and temporary roots below an
   isolated run directory under `target/x4-native-evidence`, and remove per-run state before repetition.
5. Record deterministic calls and results through the X4F trace schema. Identify a real `main` or
   post-runtime startup address from symbols or a documented startup callsite and install a deliberate
   boundary stop there. Do not initialize a window, VideoOut, or the GPU.
6. Run the release build and real package twice in one process or equivalent clean lifecycles. Require
   zero deliberate-stop exit status, semantically equal traces, and zero resource counters after both.

## Expected Files

- `crates/runtime_native/src/`: real-package validation, import-slot patching, startup state and ordered
  lifecycle, deliberate boundary stop, cleanup, and evidence runner integration.
- `crates/relinker/src/`: only manifest fields required to preserve exact startup and relocation facts.
- `crates/os/src/`: sourced startup implementations and library/NID registrations used by the observed
  trace; VFS roots remain backend-neutral.
- `crates/build/src/`: native build/run wiring only where the existing shared grammar requires it.
- `crates/runtime_native/tests/` and `crates/os/tests/`: synthetic regressions for every added behavior.
- `docs/waves/X4-NATIVE.md`: contract, exact boundary evidence, real commands, traces, and limits.

## Verification

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, style tests,
   and `cargo build --release` pass; the synthetic R2 execution suite remains green.
2. A package test proves every relocation slot is written exactly once, bundled exports precede OS
   entries, library identity is mandatory, and no resolved target or patched slot is zero.
3. Startup tests prove process/module/TLS/stack/callback ordering, named unknown-call traps with retained
   trace, strict VFS traversal and write policy, deliberate boundary exit, and cleanup on success/fault.
4. Release `build ... --backend native` runs against `CUSA00223`; release native execution runs twice,
   exits zero only at the documented boundary, and produces equal semantic traces with no leaks.
5. Evidence records all import calls and results through the boundary, the exact boundary symbol or
   callsite/address, package and trace hashes, slot counts, lifecycle counters, and commands.

## Limits

No C-lift changes, GPU, GNM, VideoOut, window, audio, pad, shader, gameplay, guessed HLE success, or
GPL transcription. Implementations are constrained to sourced behavior exercised before the boundary;
the first unsupported call remains a named failure and is not reported as completion.

## Substrate Evidence

The first real release package exposed four R1/R2 defects before guest execution. Relocated PRX import
slots retained original addresses, overlapping main RX/RW `PT_LOAD` ranges were rejected, bundled data
exports were rejected as non-executable, and real raw-system records included `INT3`/`ICEBP` classes the
runtime validator did not recognize. The independently tested corrections relocate slots with their
requester, require every slot to receive one nonzero library-qualified target, overlay a module's load
segments before ordered final protection while still rejecting cross-module overlap, accept mapped data
exports for relocation, and preserve all observed trap names.

The corrected release package has 1,012 imports and 3,849 patches. Its 421 host imports remain unbound;
the real runner now loads and validates the package, then deliberately refuses because R1 emits no real
module-init, process-parameter, or thread-entry metadata. No guest code ran and no startup-boundary claim
is made. The next required substrate is a SysV import-entry bridge that supplies shared `Args`, followed
by ELF process parameters and PRX `DT_INIT` metadata; only then can the first observed HLE call be named
and implemented.
