# W-X4-NATIVE - Real native startup

Wave agent doc (docs/04 sections 3-5). Branch `wave-x4-native`, worktree
`D:\Projects\psxrs-x4-native`, corrected base `52e5932`. The owned source is the inFAMOUS Second Son PS4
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

The corrected release package has 1,012 imports and 3,849 patches. The initial substrate stopped before
guest execution with 421 host imports and no process/module startup metadata. The completed G8 work and
its replacement evidence follow.

## G8 Evidence

The relinker now records import symbol/relocation classes, `PT_SCE_PROC_PARAM`, `PT_TLS` image/size/
alignment/module id/variant-II offset, standard `DT_INIT`/`DT_FINI`, and a decoded startup boundary.
It also fixes two execution-blocking R1 formulas: fixed-image `R_X86_64_RELATIVE` uses load bias zero,
not the first segment address, and `DTPMOD64`/`DTPOFF64`/`TPOFF64` use the module TLS layout.

The real metadata is:

- process entry `0x939050`, process parameters `0x1080000`, main `_init` `0x400020`;
- no bundled PRX declares `DT_INIT`; their declared `DT_FINI` values remain in module metadata;
- main TLS: image `0x1080040`, 4 file bytes, 48 memory bytes, alignment 8;
- libc TLS: image `0x1402c0000`, 544 file bytes, 1,168 memory bytes, alignment 16;
- Fios TLS: zero-file 56-byte block, alignment 8;
- sourced 2 MiB main-thread stack, variant-II static TLS/DTV, TCB self at `+0`, DTV at `+8`, thread
  handle at `+0x10`, and canary at `+0x28`.

The process-entry decode proves the boundary: after runtime setup and `_init`, the direct call at
`0x93908a` targets user `main` at `0x63b9c0`. The stop hook triggers at that callsite, restores the
validated entry prologue's saved SysV state, returns status zero, and never enters GPU or VideoOut.

All 1,012 slots bind nonzero: bundled exports first; six host-data relocations bind the sourced stack
guard, program name, libc need flag, and stdout objects; all callable host slots bind registry trap
stubs. The observed trace required these sourced shared-`os` implementations:

| Library | NID | Name | Calls |
|---|---|---|---:|
| libkernel | `9UK1vLZQft4` | `scePthreadMutexLock` | 253 |
| libkernel | `tn3VlD0hG60` | `scePthreadMutexUnlock` | 253 |
| libkernel | `cmo1RIYva9o` | `scePthreadMutexInit` | 41 |
| libkernel | `F8bUHwAG284` | `scePthreadMutexattrInit` | 36 |
| libkernel | `smWEktiyyG0` | `scePthreadMutexattrDestroy` | 36 |
| libkernel | `iMp8QpE+XO4` | `scePthreadMutexattrSettype` | 35 |
| libkernel | `2Tb92quprl0` | `scePthreadCondInit` | 5 |
| libkernel | `1j3S3n-tTW4` | `sceKernelGetTscFrequency` | 1 |
| libkernel | `pO96TwzOm5E` | `sceKernelGetDirectMemorySize` | 1 |
| libkernel | `rTXw65xmLIA` | `sceKernelAllocateDirectMemory` | 1 |
| libkernel | `L-Q3LEjIbgA` | `sceKernelMapDirectMemory` | 1 |

The first unique call sequence is mutex-attribute init, set type, mutex init, attribute destroy, then
TSC frequency, direct-memory size/allocation/mapping. `scePthreadSelf` is sourced and registered but is
not reached before the deliberate pre-main stop. The other 393 host slots (351 library+NID identities)
remain uncalled named `Unimplemented` traps: 153 libkernel slots and 240 across 25 `libSce*` libraries.
No unknown-library identity remains.

`/app0` is validated against the owned `CUSA00223` folder. Each repeat uses separate `/data` and
`/temp` roots below ignored `target/x4-native-evidence/runtime/run-{1,2}`. The release runner executes
both lifecycles in one invocation, compares all X4F semantic trace records, and reports 663 calls,
status 0, three released module mappings, one joined thread, and zero leaked mappings, VEH handlers,
or TLS slots. The final release package conversion took 2,764 ms and the two-lifecycle runner took
1,999 ms. The
663-record trace SHA-256 is
`873416754b034bd8e17d2e3ce181224c3eafec215ac40e6876f51db9c0284259`. The final manifest SHA-256 is
`359c65480162b471fc316af852f2e9336d20b8a24c981851c7e36e596ecdb429`; the PE SHA-256 remains
`7ff91a421f078f41999b17d8404f1511f1825d6e3cc08768400aa24c4febee3f`.
