# W-TETRIS - PS5 bring-up on Tetris Forever

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `71ea603` (the same commit as `main`).

Source, read-only: `E:\Games\PS5\PS5JBPINAS-PPSA25646_TetrisForever-A0107-V0107` (folder;
PPSA25646, 01.007.000). It is the PS5 test title in place of GTA VI (owner, 2026-12-01: "we
still need to continue the ps5 path, but we dont need to spend 3-4 hours building a single
game").

## Goal of the first slice

1. A fresh static diff; the well-defined non-AGC missing functions implemented as one batch.
2. A lift build, with its times and sizes.
3. A traced run to the title's first libSceAgc / libSceAgcDriver call, or to a stop that is a
   subsystem, with the HLE-sized and loader-sized stops on the way fixed.
4. What the title's graphics need, so W-AGC and W-RDNA can be scoped into small slices.

What would disprove the approach: a stop before the first AGC call that is neither an HLE
function nor a loader rule (a subsystem, or a translator fault). It is named with evidence and
not worked around. No AGC function is written in this slice, and the translator, the generated
C's header, the lift runner and `crates/gpu` belong to other waves.

## Expected files

- `docs/waves/TETRIS.md`, and `docs/waves/evidence/tetris-*.txt`.
- `crates/os/src/ps5_*.rs` (and their submodules) with `crates/os/tests/ps5_*_queries.rs`;
  `crates/os/data/ps5_nid_names.tsv` for the title's new names.
- `crates/loader`, only if the run stops in it.

## State at the end of the first slice (2026-12-01, 09:37; build 2 and run 1 are below)

Items 1 and 4 are done. Item 2 (the build) was refused for two instructions the translator did
not lower; the lead took the fix to W-LIFT4, and item 3 (the run) follows the build. **Nothing
has been compiled or run yet: what is said below about calls, their order and the first stop
was read from the title's files.** Numbers: `evidence/tetris-static-20261201.txt`.

## Second slice: plan (2026-12-01, 09:55)

1. **M1.** `Args::protect_memory` and `Args::memory_protection`, and one record of the
   protection the guest asked for (GPU bits included), kept by each backend
   (`os/src/args/protections.rs`). Lift: a `PROTECT` request in the runner. Native:
   `VirtualProtect` over the guest's own ranges only. Then `sceKernelMprotect`
   (`os/src/startup_memory/protect.rs`). Files: those, `os/src/args.rs`, `ps5_args.rs`,
   `lift_protocol/{context,guest_access,protect}.rs`, `lift/runner_transport_c.rs`,
   `runtime_native/.../execution_{protect,dynamic,call_args}.rs`, and tests
   (`lift_protect.rs` with a guest program, the compiled runner, `os`, `runtime_native`).
2. The build, then runs until the first AGC call or a stop that is a subsystem.
3. Section 4's order corrected from the run.

Disproved if the references give a protected page an owner that still writes it: that would be
reported, and the check kept.

## Second slice: M1, memory protection (`e1b0e54`)

**What a call does.** The start is rounded down and the end up to 16 KiB pages. Every mapped
page in between takes the protection, whatever mappings it belongs to. Pages that are not
mapped are skipped; a range with none of them mapped is 0. A zero length is 0. Bits outside
`0x3f7` are dropped, and a range that wraps is EINVAL. Where the references differ:

| Case | rps5e (PS5 13.60), AnyPS5, AnyPS5-ps4 | shadPS4Plus (PS4) | Used |
|---|---|---|---|
| Other bits | dropped (`0x3f7` kept) | EINVAL | dropped: the PS4 build of AnyPS5 does the same |
| Zero length at an unaligned address | 0, nothing changes | one page is protected | 0 |

**The GPU's bits.** The host reaches GPU memory through the same pages as the CPU. As in
rps5e and shadPS4Plus, a page is therefore readable if the CPU or the GPU may read it, and
writable if either may write it. **A page the GPU may write and the CPU may not (`0x21`) can
still be written by guest code and by the host; it is not enforced.** Neither of this title's
two ranges is like that. The protection the guest asked for is recorded in full
(`os::Protections`): set by a mapping or a protect call and removed by an unmap.
`Args::memory_protection` answers what a query would report, adding each write bit's read bit
(`0x12` is reported as `0x13`). No registered import answers a protection query yet, and this
title imports none. `is_mapped` (`QUERY`) still says a protected page is mapped, even one with
no access. Not recorded: the protection a module's segments were loaded with, until a call
changes it. Not modelled: direct memory hides the execute bit from queries (shadPS4Plus).

**Lift.** `PROTECT` changes the committed pages with `VirtualProtect`. It never uses an
executable protection: `WriteProcessMemory` writes through `PAGE_EXECUTE_READ`, so the host's
check would not hold there. Guest code is never run from these pages. An image linked before
`PROTECT` answers `ERROR`, and the call fails by name. **A title needs a relink for this.**

**Native.** Only the guest's own ranges change (module segments and its mappings). A range
that includes memory of the host, which shares the process, is refused and nothing changes.
**That includes the guest's thread stacks and TLS, which are host memory there.** Once a page
has been protected, the host checks the pages before each access. A raw copy to a read-only
page would otherwise fault inside the handler that runs imports. A guest fault is reported by
the existing trap, which names its address.

**A console service that writes such a page:** none was found. The likeliest one here writes
only where the title allows it: `sceAgcCreateShader` (rps5e `agc/shader.rs:106-152,183-217`)
relocates the shader object, which stays writable (`0x12`), and never writes the code
(`0x11`). AnyPS5's GPU tests expect a change to a read-only page to be refused
(`libSceAgcDriver/tests/BdaResources.cpp:4276`). Read: the protect and query calls, this
function, and text searches of rps5e and AnyPS5 for read-only and protected pages (not every
service). The host's check is unchanged.

| Test | Shows | On the old code (scratch copy of `1df1bfa`) |
|---|---|---|
| `build/tests/lift_protect.rs` | the real `lift-run`: the call protects one whole page, a host write to the page before it works, and one to the page itself ends the run by name with its address | fails: `Unimplemented libkernel:vSMAm3cxYTY:sceKernelMprotect` |
| `lift::runner` `protect` (opt-in, `PSXRS_LIFT_PROBE`: it compiles the generated runner) | the real runner: a hole is skipped and stays unmapped, a protected page can be read, and a guest write to it ends the process with `c0000005`, `access=1 ... guest=<address>` | fails: `PROTECT` answers `ERROR` |
| `os/tests/protect_queries.rs` (3) | rounding, GPU bits, the answers above; a backend's refusal is never a success | not run there (its types are new) |
| `os` `args::protections` (3) | the record, the reported bits, the page access | not run there (new code) |
| `runtime_native` `execution_protect` (2) | two mappings and the hole between them, the host's refused write by name, the host's memory refused | not run there (new code) |

The native guest fault was not run: the native tests check the pages and the host's access,
not a guest write that stops a run.

## Known faults to check each run against (from the lead, 2026-12-01)

Neither is debugged or worked around in this wave.

1. **Found, being fixed in W-LIFT5: a lifted function that runs straight into the next one
   returns to its caller instead of continuing.** The 09:58 build has four such places:
   `0x33d1e0`, `0x3439b0`, `0x34a140` and `0x34fd20` (add `0x140000000` at run time). All are
   loop tops in an emulated CPU, entered at `0x33d1a0` from `0x36fd69`; which of the
   collection's games use it is not known. A strange return or a bad `rsp` near them is
   recorded as probably this. Before any later build, check whether main has the fix.
2. **Suspected from the code, not run:** `longjmp`, and the C++ unwinder's jump to a handler,
   may return to their C caller instead of going to their target (W-L3's support is not
   connected to the lift runner). If a run reaches `__cxa_throw`, `_Unwind_Resume`, `setjmp`
   or `longjmp`, the caller and what happened next are reported. It gets its own wave.

## 1. Static diff and the import batch

475 library:NID pairs. Covered 154 -> 198 (batch 1) -> 201 (batch 2). Missing: 253 AGC and 21
others. All 26 new rows of `ps5_nid_names.tsv` pass the NID hash test.

| Functions | Behaviour | Provenance (reference-matched) | Test (`os/tests`) |
|---|---|---|---|
| `pthread_detach`, `cond_init`, `cond_signal`, `cond_destroy`, `condattr_init`, `condattr_destroy`, `equal`, `yield`, `exit`, `create` (10) | the registered `sce` function; its error becomes the errno itself. `pthread_create` passes no name | shadPS4Plus `threads/pthread.cpp`, `condvar.cpp` | `ps5_posix_thread_queries` (`pthread_exit` is only registered, not called) |
| `sem_init`, `sem_wait`, `sem_post`, `sem_destroy` (4) | counted semaphores known by address, mirrored into the 16-byte `sem_t`; -1 and errno | rps5e `sync/sema.rs:440-600,614-680` | same |
| `open`, `close`, `fstat`, `ftruncate`, `unlink` (5) | the registered `sceKernel*` function in its POSIX form | as `ps5_posix_files.rs` | `ps5_posix_file_queries`, `ps5_save_form_queries` |
| `sceKernelSyncOnAddressWait32`, `Wait64` (2) | the existing wait, with 4 or 8 bytes compared and aligned | rps5e `sync_on_address.rs:120-124,186-227` | `ps5_sync_on_address_queries` |
| `sceKernelMapNamedDirectMemory`, `MapNamedFlexibleMemoryInternal` (2) | the direct form checks the name (seventh argument) first, then maps; the flexible form is the existing call | rps5e `memory.rs:2535-2548,2748-2757,3488` | `ps5_stack_argument_queries` |
| libSceNpUniversalDataSystem (11) | contexts, events and properties as checked objects; a post is checked and kept nowhere; `_UnlockTrophy` fails by name | rps5e `np_uds.rs` (lines in `data_system.rs`) | `ps5_data_system_queries` |
| libSceSaveData_native: `Initialize3`, `Delete`, `Terminate`, `Mount3`, `Umount2` (5) | the PS4 library's session and mounts; an unmount that backs up fails by name | rps5e `savedata.rs:690-712,756-775,1430` | `ps5_save_form_queries` (`Delete` is not called under this name) |
| libSceSaveDataDialog.native (5) | the PS4 library's calls (`Open` still stops by name) | the same functions | same |
| `sceVideoOutSetBufferAttribute2` (1) | fills the 80-byte attribute | rps5e `videoout/exports.rs:1149-1188` | `ps5_stack_argument_queries` |
| `sceKernelGetModuleInfoForUnwind` and the libSceSysmodule name (2) | the 304-byte unwind record of the module that holds an address | rps5e `modules.rs:37-39,665-676,702-747` | `ps5_unwind_info_queries` |

The new tests would have failed on the base: the functions were not registered there. They were
not run against it.

Left out (21; each fails by name if it is called):

| Function | Why |
|---|---|
| `sceKernelMprotect` | **W-MEM5**: neither `Args` nor the runner can protect memory. Expected first stop (section 3) |
| `sceKernelMlock` | W-MEM5 |
| `sceVideoOutRegisterBuffers2` | needs the 64-bit PS5 format words in `gpu`'s surface type (slice A2 below). Expected to stop the start-up after AGC's own calls |
| `scePadSetVibrationMode` | needs the pad port's state, which is private to the `pad` module |
| `flock` | needs per-file locks in the shared file table |
| `sceSaveDataSaveIconByPath` | needs the mounts, which are private to `save_data` |
| `sceSaveDataPrepare`, `Create`/`DeleteTransactionResource` (3) | no commit model; the reference answers a prepare with 0 and does nothing |
| `scePthreadRwlockTimedrdlock`, `Timedwrlock` | need the locks in `startup_rwlock` (shared) |
| `__elf_phdr_match_addr` | compares a module handle, which `sceKernelGetModuleInfoFromAddr` does not write |
| `sceKernelInternalMemoryGetModuleSegmentInfo` | the module table does not say which module is the main one |
| `sceKernelUtimes`, `Chmod` | the writable mounts keep no times or modes |
| `signal`, `getrusage` | no signal delivery or resource accounting; no reference was checked for them |
| `__pthread_cxa_finalize`, `sceKernelDebugWriteCppExceptionInfo` | the references return 0 and do nothing (BRINGUP5.md batch 1) |
| `sceLibcInternalBacktraceForGame`, `HeapErrorReportForGame` | libc diagnostics; not looked into |

## 2. Build

Build 1 (tool at `71ea603`, `--jobs 10`, Below Normal): **exit 1 after 12 s.** Load and
translate ran and no unit was compiled, so there is no compile time, unit count, output size or
unlifted-target count yet. The title has 38,457 strong functions and 3,003,667 instructions (a
twelfth of GTA VI's 34.6 M). Only two forms are refused, at 21 sites: `vpsubusb` (1, RIP
`0x1ef011`) and `vpsubusw` (20, first RIP `0xa52f76`). `simd_remaining.rs` had the unsigned
saturating add and not the subtract. The fix is W-LIFT4's, at the lead's decision; the
translator was not edited here and the refusal was not worked around.

**Build 2** (tool at `e1b0e54`, `--jobs 8`, Below Normal, 2026-12-01 09:57:56 to 10:29:38):
**exit 0 after 1,902 s (31 min 42 s).** The source drive was there at every check.

| Stage | ms |
|---|---|
| load | 9,000 |
| translate | 3,518 |
| generate | 5,407 |
| **compile** | **1,881,651** |
| link | 1,457 |
| total | 1,901,405 |

38,457 functions, 3,003,667 instructions, 159 chunks, 160 objects, 0 cache hits, 160 misses,
**0 unlifted jump targets** (0 sites, and 0 of decoded data). `lift-image.exe` is 340,240,896
bytes (sha256 `f6857734...5f0447`). Over 186 samples, 10 s apart: the machine's load was 10
to 78% (62% on average), and free memory at least 87 GB. In one sample a compiler (whose, is
not recorded) was not Below Normal. A second `psxrs-build` was running in 183 of them, with up
to 16 compilers in all seen when the log was read. This wave's own tests (cargo `-j 6`) ran
beside it at times. **One compiler ran from 10:08:56 until the last
unit was done, about 20 minutes, and for more than the last three it ran alone.** Which unit
it was is not known (objects are named by hash). Not investigated.

Launched with the scheduled task `psxrs-tetris-build2`, deleted after both its processes had
exited. Build 1's launch, for comparison: a plain WMI query did not answer within 10 s, so the build was started with a Task
Scheduler task (`schtasks /Create`, `/Run`; task `psxrs-tetris-build1`), which is not a child
of any agent process, and only its status file was read. The task was deleted after both of
its processes had exited.

## 3. Run

**Run 1** (10:29:52, `play` in the window, import trace, 60 s limit, GPU 1): 10 traced calls,
all on thread 1, then a stop. `sceKernelMprotect` and AGC were not reached, nor was either
known fault above. The window was not captured (the capture script did not compile). Its
title was "Tetris® Forever - psxrs". The player was gone 0.3 s after it was told to close.
The script never saw the guest process, so neither its thread count nor its exit was measured.

| # | Call | Caller | Result |
|---|---|---|---|
| 1-3 | `rNhWz+lvOMU`, `pB-yGZ2nQ9o`, `WhCc1w3EhSI` | libc `0x142300110`, `11c`, `128` | 0 |
| 4 | `959qrazPIrg` | libc `0x142305ff6` | pointer |
| 5 | `p5EcQeEeJAE` | libc `0x142306203` | 0 |
| 6 | `959qrazPIrg` | libc `0x14230a7bf` | pointer |
| 7 | `NWtTN10cJzE` (libSceLibcInternalExt) | libc `0x14230a81d` | 0 |
| 8 | `pO96TwzOm5E`, `sceKernelGetDirectMemorySize` | eboot `0x1402651ab` | `0x320000000` |
| 9 | **`rTXw65xmLIA`, `sceKernelAllocateDirectMemory`(0, `0x320000000`, `0x80000000`, `0x200000`, type `0xb`)** | eboot `0x1402651cc` | **`0x80020016`** |
| 10 | `OMDRKKAZ8I4`, `sceKernelDebugRaiseException`(`0xa0020013`) | libc `0x14230013d` | stop |

**The cause, inferred:** `startup_memory.rs` refuses memory types above 10, the only argument
check these values fail. That is the PS4's limit (shadPS4Plus), and
`direct_memory_queries.rs` requires it. The PS5 references do not check the type (rps5e
`memory.rs:2374-2380,2650-2666`, AnyPS5 `DirectMemory/Export.cpp:314-326`). The fix has to be
per console, and is in files this wave does not own, so it was put to the lead.

Read ahead in the generated code (`0x1402651a0`, the eboot's heap start; names from the
manifest's import slots): `sceKernelMapDirectMemory` follows (2 GiB, protection 3, alignment
2 MiB) and is implemented. Then the title's own libc (`-hn1tcVHq5Q`, lifted) is given the
mapped address and size, and a zero result from it is a failure. No other system function is
called in this one. What comes after it has not been read.

**Expected before the run, not reached yet: `sceKernelMprotect`, just before the first AGC
call.** (M1 now implements it.) The
game's graphics start (`0xb0b60`) first maps its direct memory, then calls the AGC start-up
(`0xa7c730`), which protects two ranges before it calls `sceAgcInit`:

| Range | Holds | Protection asked for | Effect |
|---|---|---|---|
| `0x13ec000..0x13f0c40` | shader objects (the first starts with the `1234` magic) | `0x12`: CPU write, GPU read | adds GPU read |
| `0x13f4000..0x13fa9b0` | shader code (it starts with gfx10 instructions) | `0x11`: CPU read, GPU read | adds GPU read **and takes CPU write away** |

Both ranges are in an eboot segment that is loaded read-write, so answering 0 to the second
call without protecting anything would be a silent stub. A failure of either call skips
`sceAgcInit`. Smallest W-MEM5 slice for this title: a protect call in `Args`, a request for it
in the lift runner (both belong to the render wave) and in the native runtime, then
`sceKernelMprotect` over them. Earlier start-up code may stop the run first; only the run can
show that.

## 4. What its graphics need

### The AGC calls

How this was read: the eboot's import stubs, its direct calls, conditional jumps and address
references, and its unwind table for function starts. Calls through pointers are not followed.
All 253 AGC imports are referenced, mostly from small SDK wrappers (`0xa7c730` up). **The game's
own code reaches 42 of them by direct calls; that is a lower bound.** Grouped by what they do:

| Group | All | Reached: names |
|---|---|---|
| Start and defaults | `Init`, register defaults, default state, Trinity mode | `Init_0090`, `GetRegisterDefaults2`, `GetRegisterDefaults2Internal`, `GetIsTrinityMode` |
| Shaders and linkage | create, fuse halves, primitive state, interpolants | `CreateShader`, `CreatePrimState`, `CreateInterpolantMapping_10000` |
| Register writers | direct, range and table (indirect) writes, and patches | `DcbSet{Cx,Sh,Uc}RegistersIndirect`, their `Patch{SetAddress,AddRegisters}` (6), `CbSetShRegisterRangeDirect` and its `GetSize` |
| Draw and dispatch | draws (auto, indexed, indirect, multi), dispatches, index state | `DcbDrawIndexAuto`, `DcbDrawIndexOffset`, `DcbSetIndexBuffer`, `DcbSetIndexSize_0600`, `DcbSetNumInstances` |
| Memory, waits and cache | acquire/release, write, wait, copy, DMA, atomics, semaphores | `DcbAcquireMem`, `CbReleaseMem`, `DcbEventWrite`, `DcbWaitRegMem`, `DcbWriteData`, `CbNop`, `GetDataPacketPayloadAddress_0090`, `QueueEndOfPipeActionPatchAddress`, `WaitRegMemPatchAddress`, `WriteDataPatchSetAddressOrOffset` |
| Queue, flip and submit | reset, flip, rendering wait, context state, suspend, submits | `DcbResetQueue`, `DcbContextStateOp_0100`, `DcbWaitUntilSafeForRendering`, `DcbSetFlip`, `SuspendPoint`, `DriverSubmitDcb`, `DriverAgrSubmitDcb` |
| Resource registration | owners, resources, names | `DriverRegisterOwner`, `DriverRegisterResource` |
| Not reached directly | async compute (`Acb*`), predication, occlusion queries, jumps and branches, GDS, markers, workload streams, capture, validation, most `*GetSize` and patch calls | none |

**Order.** Inside each function this is code order; it was not traced. `0xb0b60`, `0xb1eb0`
and `0xb20f0` have no direct caller, so "start", "frame start" and "frame end" are read from
what they call.

1. Start (`0xb0b60`): map direct memory, `Mprotect` twice, `Init`, `GetRegisterDefaults2`,
   `...Internal`, `GetIsTrinityMode`; the toolkit (`0xa95870`: `CreateShader`,
   `DriverRegisterOwner`, `DriverRegisterResource`); then `sceVideoOutOpen`,
   `SetBufferAttribute2`, `RegisterBuffers2`, `SetFlipRate`. The frame index wraps at 3.
2. Shader load (`0xb3400`, `0xb38e0`): `CreateShader`.
3. Frame start (`0xb1eb0`): `DcbResetQueue`, `DcbWaitUntilSafeForRendering`, then the first
   graphics state.
4. Draws (`0xb2230`): register tables, primitive state and interpolants, user data, index
   buffer, `DcbDrawIndexOffset`. A fixed set in `0xb2e30` draws through the toolkit
   (`DcbDrawIndexAuto`).
5. Frame end (`0xb20f0`): `DcbSetFlip`, cache and release packets, `DriverSubmitDcb` (or the
   `Agr` form, in the same wrapper), `SuspendPoint`.

### What the existing code can take

Packet numbers are from rps5e `ps5hle/agc/pm4/mod.rs:60-140` and `builders.rs`.

| Need | Existing code | Verdict |
|---|---|---|
| Direct register writes, `WRITE_DATA`, `WAIT_REG_MEM`, `EVENT_WRITE`, `DMA_DATA`, `DRAW_INDEX_AUTO`, `DRAW_INDEX_OFFSET_2`, index and instance state | the executor runs these opcodes | Shared by opcode; each gfx10 body still has to be checked field by field |
| `ACQUIRE_MEM` (0x58) | a no-op, because packets run in order | Shared |
| `CLEAR_STATE` (0x12, from `ResetQueue`) | loads the gfx7 defaults (`context_defaults.tsv`) | **New data:** gfx10 defaults |
| `SET_{SH,UCONFIG,CONTEXT}_REG_INDIRECT` (0x63, 0x64, 0x9f): tables of register and value pairs | no decoding | **New**, and every draw uses them |
| `RELEASE_MEM` (0x49) | only the gfx7 end-of-pipe packets | **New** packet, existing fence code |
| **Flip, wait for flip, context state: subtypes of `NOP`** | **the executor skips every `NOP`** | **New, and a trap: a flip would be dropped with no error.** gfx10 must decode the subtypes, and refuse an unknown one by name |
| Register meanings (colour target, viewport, stages) | gfx7 map and `draw_state` | **New** map per generation; the draw model can stay |
| T#, V# and S# descriptors | gfx7 layouts | **New**: gfx10 has its own layouts and unified formats |
| Submit, events, end-of-pipe | `GraphicsHost::submit` (command and constant buffer pairs) | Shared, with no constant buffer |
| VideoOut port, flips, vblank, present | `os` VideoOut and the `gpu` host | Shared, but for `RegisterBuffers2` |
| Display buffers | `Surface.pixel_format` is 32 bits and two formats are known; a tiled buffer that was rendered to is presented from its image | **New:** 64-bit format words. This title's format and tiling are not known yet |
| Textures | no gfx10 detiler (W-TILE is PS4 modes) | **New**; not needed for a clear |

### The shaders

- **An `.ags` file is an ELF64 for AMDGPU** (machine 224, no program headers):
  - `.shader_text`: gfx10 code, then a debug block that starts with `sl00`. Not all of the
    section is code.
  - `.shader_header`: 40 bytes that start with `barefoot`, then the **AGC shader object**
    (magic `1234`, version `0x18`) that `sceAgcCreateShader` takes, with its context and shader
    register tables, its input and output semantics and its stage at `+0x5a`. Layout
    reference-matched: rps5e `agc/shader.rs:8-27`. The stage byte agrees with all 22 names: 15
    compute (`_c`), 5 pixel (`_p`), 2 vertex (`_vv`).
  - `.metadata` and `.cfg`: compiler version, resource names, flow graph. Not needed to run it.
- **The game's own shaders are in `assets/shaders/`:** 22 RIFF `SHDR` files with one chunk per
  platform (GL, DX11, Xbox, `psgl`, `gnm ` for PS4, **`agc `**). Each `agc ` chunk holds two
  such ELFs, one vertex and one pixel. The GL chunks are source text and the PS4 chunks are
  gfx7, **so every effect has a readable source and a PS4 build to check a gfx10 translation
  against.**
- **More are inside the eboot:** 62 `barefoot` headers, matching the AGC Toolkit's shader names
  (clears, copies, DCC/HTILE). They are not disassembled or counted below.
- **66 programs, 4,466 instructions, 106 mnemonics**, disassembled by `llvm-objdump`
  (`gfx1013`, the closest target LLVM has; whether it is exactly the console's is not shown).
  Four dwords (two SDWA instructions, in `crt_bloom_bezel`'s pixel program) did not decode.

| | Mnemonics | Uses |
|---|---|---|
| In our gfx7 opcode table, by name | 93 of 106 | 4,193 (93.9%) |
| With a translation rule into the IR | 83 | **3,803 (85.2%)** |
| In the table without a rule (`s_bfe_u32` 284, `buffer_load_format_*` 69, `s_sendmsg` 24, `image_store` 9, three others) | 10 | 390 |
| Not in the table (`s_bfe_u64`, `s_lshl4_add_u32`, `s_inst_prefetch`, `s_lshr_b64`, `v_lshl_add_u32`, the `_nc_` adds, ...) | 13 | 273 |

This compares operations by **name**. It does not say that programs compile: our gfx10 decoder
accepts three opcodes, and gfx10 renumbers opcodes and changes encodings (SMEM, MIMG, the null
register). A shared name can also behave differently (`v_cmpx_*` writes only EXEC on gfx10). A
rule can still refuse a use. A rule was first looked for by opcode name in
`shader/src/translate`; the scalar loads, image, buffer, compare and branch opcodes were then
checked against the `has_translation` functions. The translator itself was not run on these
programs.

Three things about these programs shape W-RDNA:

1. **All 24 vertex programs are NGG:** they allocate with `s_sendmsg(GS_ALLOC_REQ)`, set EXEC
   with `s_lshr_b64` and export primitives (`exp prim`). A Vulkan vertex shader needs that
   prologue recognised and removed (it can be, if primitives are passed through unchanged).
2. **The 22 game vertex programs fetch their own vertices.** They read attribute words and a
   V#, rebuild the V#'s format with scalar code (`s_bfe_u64`, `s_lshl4_add_u32`), then use
   `buffer_load_format_*`. The format is known only at draw time, so this scalar code has to be
   evaluated per draw. This is most of the missing work.
3. **Pixel programs are close.** `sprite`'s is 27 instructions, all with a rule (except
   `s_inst_prefetch`, a hint): interpolation, one `image_sample`, multiplies and a compressed
   export. The programs looked at use 64-bit EXEC; not every program was checked for wave32.

### First milestone and the slices to it

**Milestone: psxrs's window shows a frame the title submitted and flipped itself.** A clear
would do; it needs no texture or detiler. Whether the title's first frame is a clear, and which
programs it uses, is not known until it runs. The smallest candidates are the toolkit's
`vex_clear_vv` (24 instructions, no vertex fetch) and `pix_clear_p` (8). In order:

| Slice | Scope | Done when |
|---|---|---|
| M1 (W-MEM5) | protect memory through both backends; `sceKernelMprotect` | a test sees a write refused after the second call's protection; the title reaches `sceAgcInit` |
| A1 (W-AGC) | `Init`, register defaults, Trinity mode, owner and resource registration, `CreateShader` (relocates the shader object) | tests over a synthetic shader object; the title gets to `sceVideoOutOpen` |
| A2 (W-AGC, VideoOut) | `RegisterBuffers2`, 64-bit format words, the title's tiling mode | its buffers are registered |
| A3 (W-AGC) | the rest of the 42: writers, patches, primitive state and interpolants, submit, suspend point | each builder's packets are tested word by word; the title submits |
| A4 (W-AGC, executor) | gfx10 state per generation: indirect register tables, defaults, `RELEASE_MEM`, **`NOP` flip, wait and context subtypes** | synthetic buffers: flips happen, and an unknown subtype stops by name. **A title that only flips shows its (blank) frames here** |
| R1 (W-RDNA) | gfx10 decoding for all 66 programs, every length and operand checked against `llvm-objdump`; SDWA included | 66 of 66 decode to their end, and the list equals LLVM's |
| R2 (W-RDNA) | translate a pass-through NGG prologue, then `vex_clear_vv` and `pix_clear_p` | `spirv-val` clean, and drawn on GPU 1 with the expected colour |
| A5 (W-AGC, renderer) | gfx10 colour target, viewport and user-data registers; buffer descriptors | **the milestone, if the first frame is a clear** |
| R3 + A6 | per-draw vertex fetch (point 2), gfx10 T#/S#, indexed draws | `sprite` draws: the first real picture. Compare it with the same effect's GL source |
| T1 | a gfx10 detiler, if the title's textures or display buffers are tiled | textures checked against the title's own image files |

M1, A1 to A4 and R1 don't need a picture, and R1 can start now, beside M1 and A1. Run the title
once it has built, before A3: it shows which of the 42 (or others, reached through pointers)
come first.
