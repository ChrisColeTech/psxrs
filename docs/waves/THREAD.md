# W-THREAD - Dual-backend guest threads and callbacks

Wave agent doc (docs/04 sections 3-5). Branch `wave-thread`, worktree
`D:\Projects\psxrs-thread`, base `3b61619`. Source owned read-only: the inFAMOUS Second Son PS4 folder
(`CUSA00223`). Runtime evidence is written only below ignored `target/`.

## Goal

Give shared HLE one real guest-call and thread-lifecycle boundary that behaves identically for the
generated-C lift and native backends. Run the observed inFAMOUS `scePthreadCreate` call on both backends,
execute guest entry `0x14002d750`, and continue to the same next named HLE boundary without fake
scheduling success.

## Plan

1. Extend shared `os::Args` with an explicit guest-call operation and lifecycle context. HLE bodies
   validate guest pointers and pthread state through that boundary without selecting a backend.
2. Replace the lift runner's synchronous import pipe with framed, request-ID and thread-ID-qualified
   bidirectional messages. A dedicated reader and dispatcher route concurrent imports, callback requests,
   replies, faults, timeouts, and peer exit without making a waiting request own transport progress.
3. Give each lift guest thread independent `Cpu`, stack, TLS/DTV/TCB, resume, unwind, and return state.
   Generate a Windows runner that safely starts and joins host threads, invokes arbitrary guest entry and
   argument pairs, and routes imports to the shared registry. Serialize shared memory and trace effects
   only where guest semantics require ordering.
4. Generalize the active native VEH/runtime thread substrate to the same guest-call and lifecycle model,
   retaining stack limits, TCB/TLS setup, fault handling, return values, and deterministic cleanup.
5. Implement sourced `scePthreadCreate`, join, detach, exit, once, and lifecycle operations reached by
   the real trace. Validate the real attribute representation, names, priorities, entry/output pointers,
   ownership, state transitions, and errors; unsupported behavior remains a named refusal.
6. Add a backend-neutral stress scenario with concurrent imports, host-to-guest and nested callbacks, TLS
   isolation, ordered joins, detach cleanup, injected guest fault, timeout, and peer exit. Require parity
   traces and zero leaked threads, mappings, handlers, synchronization objects, or TLS slots.
7. Build and run release lift and native inFAMOUS artifacts through pthread creation. Record the observed
   arguments, guest return/lifecycle trace, next named HLE boundary, hashes, timings, and cleanup counts.

## Expected Files

- `crates/os/src/` and `crates/os/tests/`: guest-call boundary, lifecycle context, pthread state and tests.
- `crates/runtime/src/`: lift per-thread CPU/lifecycle state and transport-facing execution support.
- `crates/runtime_native/src/`: native guest-call implementation and host-thread lifecycle integration.
- `crates/build/src/` and generated runner inputs: framed lift protocol, dispatch, and Windows threads.
- Backend integration tests: concurrency, callbacks, TLS, ordering, fault/timeout/exit, parity, and leaks.
- `docs/waves/THREAD.md`: exact results and evidence.

## Verification

1. Synthetic tests prove concurrent imports and callbacks make progress while another request waits, each
   guest thread has isolated CPU/TLS/resume state, nested callbacks return correctly, joins are ordered,
   and detach cleanup is deterministic.
2. Injected guest fault, timeout, malformed frame, and peer exit propagate stable errors and release every
   runtime resource without deadlock. Lift and native semantic traces match.
3. Real release lift and native runs pass `scePthreadCreate` with entry `0x14002d750`, execute that entry,
   and stop at the same next named HLE boundary. Each backend repeats deterministically with zero leaks.
4. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, style and Python
   tests, and `cargo build --release` pass.

## Limits

No first-flip, GPU, VideoOut, window, audio, pad, save, movie, or gameplay claim. No scheduler success is
reported unless guest code ran with real lifecycle state. If either real backend cannot cross pthread
creation, independently verified substrate is committed and the exact sourced blocker is recorded instead
of producing the standard completion report.

## Substrate Results

Shared HLE now expresses `Current`, `Spawn`, `Join`, `Detach`, `Exit`, and synchronous `Invoke` guest
operations with an explicit entry, argument, stack size, detach state, priority, and name context. The
sourced PS4 lifecycle NIDs are registered for create, join, detach, exit, once, self, and equal. Attributes
use the sourced one MiB default stack, priority 700, inherited scheduler value 4, explicit priority range
256 through 767, and 16 KiB minimum stack. Null, stale, unterminated-name, duplicate lifecycle, and backend
refusal paths do not report success.

The native VEH path resolves the active thread handle and TCB from thread-local state rather than one
process-wide main-thread value. A session-owned broker starts bounded Windows host threads, gives each an
independent TLS image, DTV, TCB and host stack, calls an arbitrary SysV guest entry and argument, returns
its value through join, retains detached handles for deterministic shutdown, and joins all outstanding
work before removing VEH or mappings.

The lift protocol is framed with request and guest-thread IDs. One reader owns child stdout, replies are
routed to independent waiters, import dispatch runs concurrently, nested memory and guest-call requests do
not own reader progress, and timeout or peer exit completes pending callers with a stable error. Generated
C starts Windows guest threads with independent `Cpu`, stack, TLS/DTV/TCB, resume, unwind, and return
state; serialized output preserves complete frames while guest memory remains shared.

## Demand Root Correction

The original runtime target `0x1402194a0` is libc offset `0x194a0`, not a Fios2 offset: libc is selected
at `0x140200000`. Its exact normalized module SHA-256 is
`fa0dd38e38bcaef2dd86efd6d3b48e6348fd80f0384e6beb1b90c1855a43cbaf`. Source `0x140219172`
is libc offset `0x19172`, a `jmp rax` fed by a bounded table: subtract `0x58` from the input character,
require the unsigned result to be at most `0x20`, load one of 33 signed dwords from `0x198f8`, and add
the table base. Every resulting target is executable; `0x194a0` has bytes
`807b526c0f843efc`, decodes as valid CFG, and shares an enclosing FDE with the source. Native execution
proved that exact table arm. The root is therefore qualified by libc hash in `demand_roots.tsv`.

This added one demand function and 65 instructions: totals are now 54 functions and 1,337 instructions,
with zero unsupported records. The first rebuild compiled only libc's changed chunk and the function table;
the repeat rebuild had 708 cache hits and zero misses.

The first corrected-root run exposed an independent existing translation defect rather than another root.
Libc's 24-byte `va_copy` reaches bundled `memcpy`, whose `rep movsq` lowering incorrectly consulted ZF and
stopped after one qword; its post-decrement loop also published `UINT64_MAX` instead of zero to RCX.
`REP MOVS/STOS/LODS` is now count-only, while `REPE/REPNE CMPS/SCAS` alone applies the ZF stop condition,
and RCX records the true remaining count. The real formatter then completed and execution reached pthread.

## Real Evidence

Release lift and native packages were rebuilt from the owned inFAMOUS folder. Lift emitted 45,194
functions, 2,334,215 instructions, 707 chunks, and 708 objects. The final cached rebuild had 708 hits and
zero misses; `lift-image.exe` is 227,562,496 bytes with SHA-256
`5ab39bdf3814b169b9c38dabd01b059ab25dc56a6d8cf0c25ff3a9d97766418b`.
Native retained 3,849 patches and 421 host slots.

Native passed the observed call at caller `0x14002d706`: output `0x305b1feb80`, attribute pointer
`0x305b1feb88`, entry `0x14002d750`, argument `0x140050ef8`, and name `0x140050f10`. It returned zero,
destroyed the attribute, executed the guest entry on thread handle 2 with a distinct TCB, passed repeated
`scePthreadSelf` and `scePthreadEqual(2, 2)`, and reached the next named HLE boundary
`scePthreadCondWait` (`libkernel:WKAXJ4XBPQ4`).

Lift passed the same call with guest-relative output and attribute pointers, returned zero, destroyed the
attribute, and ran entry `0x14002d750` on guest thread 2. The generated runner uses an explicit Windows TLS
slot for `{thread_id, Cpu*}`; the main and worker retain IDs 1 and 2, separate `Cpu`, stacks, TLS/DTV/TCB,
resume/unwind state, and multiplexed import waiters. The first worker fault cooperatively halts main guest
execution, then every worker handle, VEH registration, TLS slot, and guest reservation is released.

## Lifecycle Parity

Two independent real runs per backend produced the same ordered lifecycle projection and results:

```text
thread 1: scePthreadSelf=1, scePthreadCreate=0, scePthreadAttrDestroy=0
thread 2: scePthreadSelf=2 x4, scePthreadEqual(2,2)=1,
          scePthreadSelf=2, scePthreadEqual(2,2)=1,
          scePthreadCondWait=Unimplemented libkernel:WKAXJ4XBPQ4
```

Concurrent main/worker scheduling may interleave main's attribute destruction with the worker's first
`scePthreadSelf`; each thread's semantic order and all results are equal. Both stop at the same named HLE
boundary without a fake condition-wait result. Lift joins and closes outstanding workers before exit;
native synthetic fault cleanup retains zero mappings, handlers, TLS slots, or threads, and each real native
run exits as a fresh process at the named VEH import trap without a deadlock or retained process resource.

## Limits

No first-flip claim is made. `scePthreadCondWait` remains the sourced next X5 implementation. Native
`scePthreadExit` nonlocal transfer and cancellation remain unexercised by this real trace. Synthetic
coverage retains out-of-order request routing, nested invoke, isolated TLS, join/detach cleanup, injected
runtime fault, peer exit, timeout behavior, malformed frames, and generated-C compilation.

## Verification Results

- `cargo fmt --all --check`: pass.
- `cargo clippy --all-targets -- -D warnings`: pass.
- `cargo test`, including workspace style: pass.
- `cargo build --release`: pass.
- Python harness discovery: five tests pass.
- Qualified real-source libc demand-root test: pass.
- llvm-mingw generated-C differential fixture: pass, byte-identical final state.
- Opt-in native Windows execution: three tests pass, including injected-fault cleanup and clean rerun.
- Opt-in CLI generated-runner build/run/cache fixture: pass.
- Two real lift and two real native lifecycle runs: equal lifecycle projection through
  `scePthreadCondWait`; no deadlock.
