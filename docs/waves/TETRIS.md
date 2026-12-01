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

## W-AGC: A1 to A3 (2026-12-01, 10:42 to 11:25)

**Where the title stops now: not known past its loading.** No run has used the directory fix
below: the five runs after it (9-13) all ended in the known crash. The furthest runs, 7 and 8,
stopped on that bug while loading. **Its three display buffers are registered** (run 4 on).
**It has not submitted a command buffer, and has called none of A3's functions.**

| Slice | Commit | Status |
|---|---|---|
| A1 | `625132a` | Done. Run 3: every call works, and 62 of 62 `CreateShader` calls answer 0 |
| A2 | `ee4cfb0` | Done. Run 4: `RegisterBuffers2` answers 0. A flip of these buffers stops by name |
| A3 | `87944e6` | With A1, 41 of the 42. A3's are tested word by word, **and the title has not called any of them yet**. `SuspendPoint` stays unimplemented: it waits for submitted work, and submits do not run. `CbNopGetSize` is extra |
| Refused paths | `47a7ddd` | `_open` and the other POSIX file calls show the bytes of a path they refuse |
| Directory reads | `8674705` | Records never cross a 512-byte block (shared files, approved by the lead) |

Main was merged in `3e1873e` (it has the cheap guest write, `1884b45`). The title was not built
or relinked.

### The runs

All use build 2's package, on GPU 1, Below Normal, one copy at a time. The source was there
before and after each. "Crash" is the known one: the runner aligns a new thread's `Cpu` to 16
bytes and the code needs 32 (found by the lead, being fixed in W-LIFT6). It is host instruction
`0x1809A75B5`, target `ffffffffffffffff`, on the audio thread, about a second in.

| Run | Host tool | End |
|---|---|---|
| 3 | `625132a` | stopped by name at `sceVideoOutRegisterBuffers2`, after 1,160 calls |
| 4 | `ee4cfb0` | 60 s limit while loading; 25,477 calls |
| 5 | `ee4cfb0`, the same file as run 4 | crash |
| 6 | `87944e6` | crash |
| 7 | `87944e6` | stopped at the bad path after 101 s; 38,513 calls (full trace) |
| 8 | `87944e6` and the path error | stopped at the bad path after 83 s (light log) |
| 9-13 | `3e1873e` (light log) | crash, all five |

**Crashes: 7 of the 12 runs from run 2 on; all 5 with the merged tool, and 2 of the 7 before
it.** Whether the merged tool makes the crash more likely is not known. Run 7 and run 8 were
counted with the reruns the lead allowed (6), as was reported to the lead at the time; counting
only runs started again after a crash, fewer were used.

**The stop in runs 7 and 8.** `sceKernelOpen` (through `_open`) was given
`/app0//assets/museum/manuals/`, then sixteen `0xAF` bytes and `f0 78 58 78 58 08`. The title
reads directory records in place in a 4096-byte buffer (`0x1400aa130`). `manuals` (249 files)
is the only one of the 33 directories it read that needs more than one read. Our records
crossed the buffer's end: rebuilt from the real names, the first read ends 8 bytes into the
record at 4088, so that name starts at the first byte past the buffer. The real folder was then
read with the real code and the title's buffer, outside the title (scratch tests, not
committed). The old code runs on to byte 4128; the fixed code reads 4096, 4096 and 1024 bytes,
and all 249 names are right. **The title itself has not run with the fix.** `lseek` on a
directory is still not served and stops by name (`startup_file_io.rs`, not changed).

**Loading speed** (before the cheap guest write):

| | Run 7, full trace | Run 8, light log |
|---|---|---|
| `manuals` opened | not timed | 63.1 s |
| The stop | 101.3 s | 83.4 s |
| Imports every 10 s | not measured | 4,073 to 5,774 |
| File reads | 1,860, 114 MB | not measured |
| Host tool CPU | 67 s at 77 s | 81.9 s |

So the host tool used about one core all the time, and loading was limited by it. The cause was
not looked into. Run 8's comparison with the cheap guest write was **not made**: no run with it
got that far. No run seemed to wait on audio, but that was not measured.

### The call order seen

1. Run 3, all on thread 1, at the addresses that section 4 gives: the direct memory, the two
   `Mprotect` calls, **`Init_0090`(`0x141925db0`, 13), `GetRegisterDefaults2`(13),
   `...Internal`(13), `GetIsTrinityMode`(`0x141925db8`)**, 62 `CreateShader` calls in the
   toolkit (`0x140a958a4` to `0x140a960ae`; objects `0x1413ec000` on, code `0x1413f4000` on),
   `DriverRegisterOwner`. The owner is refused, and the toolkit then skips every
   `DriverRegisterResource` (`0x140a9610c` tests the result and goes to `0x140a96c49`).
2. `sceVideoOutOpen`, `SetBufferAttribute2`, `RegisterBuffers2` (`0x1400b10f3`), `SetFlipRate`
   (run 4). Files are then loaded, directory by directory, under `assets/museum`.
3. **Run 7 made 67 AGC calls in all, the ones in 1.** So no game shader was created, and no
   frame was started, before the stop. The order after that is still from the code (section 4).

### The display buffers

From the calls in runs 3 and 4: set 0, slots 0 to 2, category 0, no option:

| Fact | Value | What the references call it, and how sure it is |
|---|---|---|
| Format | `0x8000000000000000` | Both name the byte order B, G, R, A: rps5e `FMT2_B8G8R8A8_SRGB` (`ps5gpu/src/format.rs:23`), AnyPS5 `PixelFormatB8G8R8A8` (`DisplayBuffer.cpp:29`). AnyPS5 also maps the PS4's `0x80000000` to it, which is shadPS4Plus's `A8R8G8B8` sRGB. **sRGB is in rps5e's name and the PS4's, not AnyPS5's.** Not seen in a picture |
| Tiling mode | 0 | rps5e: `SW_64KB_R_X`, gfx10 mode 27 (`ps5gpu/src/tiling.rs:38`). It says its tiling equations match a console library's, not that display mode 0 is mode 27. AnyPS5 gives it no name, but has 64 KiB blocks, 128 pixels wide, and its own equation. **The two equations were not compared, so the name is rps5e's alone** |
| Size | 1920 x 1080 | from the title's call |
| Row length | 1920 texels | not in the attribute (its pitch is 0). rps5e uses the width, which is also 15 blocks |
| Buffers | 3, in 64 KiB units | Run 4 accepted the addresses, so they are 64 KiB aligned (AnyPS5 requires that). They are not in the trace |
| Compression (DCC) | none | the control word, the clear colour and the metadata addresses are 0 |

**The shared files changed for A2**, all additively: `video_out_port.rs` (`Ps5Display`, and
`Attribute::ps5`, in the host's record of a group), `video_out_buffers.rs` (the PS4 call leaves
it empty), `video_out.rs` and `video_out_flip.rs` (one call each). The record is never copied
to the guest, and goes with its group. `GraphicsHost::present` would read a tiled buffer with
the PS4's tiling, so a flip of a PS5 group stops by name until A4 and A5 can show one.

### Decisions where the references differ

| What | rps5e | AnyPS5 | Used |
|---|---|---|---|
| Version 13's defaults (`data/agc_defaults_13.tsv`) | a table | an older table, changed in code | The same in both: all 18 tables were compared word by word. Other versions stop by name |
| The driver's table at `0xfe0040000` | one function entry set, with a program | all eight set, with another program | **Not mapped.** It would be made up. That address's low half is in the eboot three times, never at an aligned address, and not in the shader files (every match was checked). A shader that computes the address would stop with it |
| `GetIsTrinityMode` | false | false | false: psxrs is a base console, whatever `param.json` says |
| Owner and resource registration | handles, and 0 | `0x8a6c9018` | `0x8a6c9018`, with nothing written. obSCEne measured that code on a PS5 for a related call (through AnyPS5), not for these two |
| `CreateShader` | error codes; a second create is refused | stops; a second create moves the program | rps5e's codes. Code that is not 256-byte aligned, or past 48 bits, stops by name |
| Wait before rendering | builder 7 words, its own driver call 4 | 4 | 4 words |
| Release | a `NOP` subtype (`0x18`) | `RELEASE_MEM` (`0x49`) | `0x49`; the other words are the same |
| `CbNop` data | left as it is | cleared | left as it is |
| A buffer with no room, or no callback | answers 0 | stops | 0. With room from the callback, the positions are read again |
| `AcquireMem` that flushes depth or covers all memory by its flags | changes cache bits | does not | stops by name |
| Half-float pixel inputs | one set of bits | another | stops by name |
| Other arguments one masks and the other refuses | | | stop by name |

The object layout is in `os` as its own constants: `os` may not depend on `shader`.
`crates/build/tests/agc_object_layout.rs` gives R1's synthetic objects to both and compares
them.

### What A4 needs for the first frame

**No submit has been seen, so this list is from the code and the builders, not from a run.**
`DriverSubmitDcb` and `DriverAgrSubmitDcb` read every packet's header and stop by name with the
list: each packet's offset, opcode, length, `NOP` subtype and words, and the register tables
it refers to. They never run a packet or answer success. Jumps are listed, not followed. The
list ends, and says so, at a packet that does not fit. With `PSXRS_AGC_DUMP=<folder>` the
buffer, its tables and the list are saved there. **No dump exists yet.** The first one replaces
this list:

1. The buffer is gfx10 and must not go to the gfx7 executor, which skips every `NOP`. Subtypes
   `0x06` (wait before rendering, 4 words), `0x17` (flip, 6 words) and `0x1a` (context state,
   in the first packet of its group; the group's other `NOP`s are filler) must be run, or
   refused by name if unknown.
2. `SET_{CONTEXT,SH,UCONFIG}_REG_INDIRECT` (`0x9f`, `0x63`, `0x64`; 5 words: header, address
   low and high, `0x80000000`, count): tables of register and value pairs, read when the
   packet runs, not at the submit.
3. `CLEAR_STATE` (`0x12`) with gfx10 defaults. Version 13's public tables are the start-up
   data, but nothing shows they are what `CLEAR_STATE` loads.
4. `RELEASE_MEM` (`0x49`, 8 words): its fence write and its interrupt.
5. `WAIT_REG_MEM` (`0x3c`) and its 64-bit form (`0x93`), each between two writes of user-config
   register `0x342` (header low byte 4). Those notes are for the driver and set no state.
6. `SET_SH_REG` runs, index state (`0x26`, `0x2f`, `0x7a`) and draws (`0x2d`, `0x35`).
7. The flip itself: showing a PS5 buffer. `check_flip` (`ps5_hle/display_buffers.rs`) stops it
   until then.
8. `SuspendPoint`.

### Next, when the runner's alignment is fixed

1. Relink or rebuild the title, when the lead says to. **This also changes the package, so
   run 8's times can't be compared with it exactly.**
2. Run it with the light log and `PSXRS_AGC_DUMP`. Record whether it gets past `manuals`, its
   loading time and host CPU, and the first call of each A3 function.
3. Give A4 the first submit's dump.

## Known faults to check each run against (from the lead, 2026-12-01)

Neither is debugged or worked around in this wave.

1. **Found, being fixed in W-LIFT5: a lifted function that runs straight into the next one
   returns to its caller instead of continuing.** The 09:58 build has four such places:
   `0x33d1e0`, `0x3439b0`, `0x34a140` and `0x34fd20` (add `0x140000000` at run time). All are
   loop tops in an emulated CPU, entered at `0x33d1a0` from `0x36fd69`; which of the
   collection's games use it is not known. A strange return or a bad `rsp` near them is
   recorded as probably this.
   **Do not build or relink the title until the lead says the correction is on main.** The
   first fix (`ec6286e`, merged here in `b26368a`) also treats a function that ends in `ud2`
   as one that can continue. W-LIFT5 reports no wrong execution from that, but it changes
   150 of this title's 159 chunks and raises the unlifted count in code from 0 to 12,118,
   which would hide real ones. Build 2 was made before it and is not affected. Rebuilding the
   host tool is allowed. After a later title rebuild, a host stack overflow in that
   interpreter is reported, not worked around: where the dispatch is not a tail jump, each
   lap of a loop that crosses functions uses more host stack.
   **Update (lead, 2026-12-01, during W-AGC):** the correction is on main (`61e1d53`), so title
   builds are allowed again. W-AGC still does not build the title: a fix for how lifted
   functions jump to each other comes next and changes most chunks. A stop that needs a
   rebuild goes to the lead first. Build 2 was made before the fall-through fix, so it still
   returns early at the four places. After a rebuild the emulated-CPU loops may use more host
   stack: W-LIFT5 measured 224 bytes a round in a similar floating-point case, not in this
   title.
2. **`longjmp` returns to its C caller instead of the `setjmp` site: confirmed by W-LIFT5 in a
   compiled case, not seen in this title.** The C++ unwinder's jump to a handler probably does
   the same. If a run reaches `__cxa_throw`, `_Unwind_Resume`, `setjmp` or `longjmp`, the
   caller and what happened next are reported, and nothing is worked around.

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
| `sceKernelMprotect` | **Done since, in M1** (it needed a protect operation in `Args` and the runner) |
| `sceKernelMlock` | W-MEM5 |
| `sceVideoOutRegisterBuffers2` | **Done since, in A2.** It needed the 64-bit PS5 format words in `gpu`'s surface type (slice A2 below). Expected to stop the start-up after AGC's own calls |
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

**The cause (inferred from run 1, confirmed by run 2):** `startup_memory.rs` refused memory types above 10, the only argument
check these values fail. That is the PS4's limit (shadPS4Plus), and
`direct_memory_queries.rs` requires it. The PS5 references do not check the type (rps5e
`memory.rs:2374-2380,2650-2666`, AnyPS5 `DirectMemory/Export.cpp:314-326`). The fix had to be
per console, in files this wave does not own; the lead approved it. Others on the same path
were checked. The main-memory form shares the allocator, and the map calls the title imports
take no type. `sceKernelDirectMemoryQuery` reports the allocation's type unchanged (tested
for `0xb`, `0xc` and `0xffffffff`). `sceKernelMapDirectMemory2`'s type belongs to the mapping
(rps5e), and only `sceKernelVirtualQuery`, which is not implemented, would report it; only
its comment changed. `sceKernelSetVirtualRangeName` and `sceKernelMtypeprotect` are not
implemented, and the title imports neither.

Read ahead in the generated code (`0x1402651a0`, the eboot's heap start; names from the
manifest's import slots): `sceKernelMapDirectMemory` follows (2 GiB, protection 3, alignment
2 MiB) and is implemented. Then the title's own libc (`-hn1tcVHq5Q`, lifted) is given the
mapped address and size, and a zero result from it is a failure. No other system function is
called in this one. What comes after it has not been read.

**Run 2** (10:38:39, the same package, host tool rebuilt at `c78621b`): **the title calls
`sceAgcInit` and stops there**, less than a second after it started. 982 traced calls; three
guest threads made them: main 963, thread 2 13, thread 3 6. (Two `pthread_create` calls, both
from `0x140080e73`. The host threads were not measured: the run ended too soon.)

1. **The memory type was the cause of run 1's stop.** The same call with the same arguments
   (type `0xb`) answers 0, and the 2 GiB heap is mapped. The fix is `c78621b`: a run whose
   memory budget comes from `param.json` accepts any type. The PS4 limit and its test are
   unchanged. The graphics allocation (type `0xc`, `0x60000000` bytes) needs it too.
2. libc's start-up, then from `0x1400d0b3a` (call 802 on): the user, dialog and save
   services, a system module, the pad, audio (thread 2 writes audio output from `0x1400703bc`)
   and thread 3, which waits on a condition variable (`0x1400d8b3e`).
3. Graphics start, as read from the files (section 4): allocate and
   `sceKernelMapNamedDirectMemory` (protection `0x32`, calls 972-973), then
   **`sceKernelMprotect` `0x1413ec000`+`0x4c40` to `0x12` (caller `0x140a7c771`, 0) and
   `0x1413f4000`+`0x69b0` to `0x11` (caller `0x140a7c79b`, 0)**.
4. **The stop: `sceAgcInit_0090` (`23LRUSvYu1M`), caller `0x140a7c7b2`, thread 1, arguments
   `0x141925db0`, `0xd`.** It is the only AGC call, and is not implemented. The run's stop
   then ended thread 3's wait; thread 2's audio output had completed normally.

966 calls answered 0. The other 16: `sceAgcInit_0090`, thread 3's wait, and 14 that return a
value (five process-parameter pointers, three thread ids, three audio sizes, two memory
sizes, one audio handle). **So no call before `sceAgcInit` failed.** The trace has no exception, unwind or host-fault line, and no
dynamic dispatch was refused. (`setjmp` and `longjmp` inside the title's own libc would not
show in it.) **The window shows only the player's own panel** (cover, title, "Stopped at
sceAgcInit_0090"): no game frame. The capture is in `target\tetris-run\run2` and is not
committed. The player and the guest had both gone when the script looked, and the source
was there before and after.

**What was expected before the runs, and happened: `sceKernelMprotect`, just before the first
AGC call.** The
game's graphics start (`0xb0b60`) first maps its direct memory, then calls the AGC start-up
(`0xa7c730`), which protects two ranges before it calls `sceAgcInit`:

| Range | Holds | Protection asked for | Effect |
|---|---|---|---|
| `0x13ec000..0x13f0c40` | shader objects (the first starts with the `1234` magic) | `0x12`: CPU write, GPU read | adds GPU read |
| `0x13f4000..0x13fa9b0` | shader code (it starts with gfx10 instructions) | `0x11`: CPU read, GPU read | adds GPU read **and takes CPU write away** |

Both ranges are in an eboot segment that is loaded read-write, so answering 0 to the second
call without protecting anything would be a silent stub. A failure of either call skips
`sceAgcInit`. M1 protects the pages for real, and both calls succeed in run 2.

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

**Order.** **Run 2 traced step 1 up to `sceAgcInit_0090`, the first AGC call, and it matches:**
the direct allocation and named mapping, then the two `Mprotect` calls and `Init`. The
allocation and the mapping are in `0xb0710` (return addresses `0x1400b07a0` and `0x1400b07cd`).
In the generated code, `0xb0b60` calls `0xb0710`, then the AGC start-up (`0xa7c730`), then the
toolkit (`0xa95870`), and is the only direct caller of the first two. The trace does not
record `0xb0b60` itself. **Update (W-AGC): runs 3 and 4 traced all of step 1 in this order,
except that no resource is registered, because the owner is refused.** Steps 2 to 5 are still
code order inside each function, not traced. `0xb0b60`, `0xb1eb0`
and `0xb20f0` have no direct caller, so "start", "frame start" and "frame end" are read from
what they call.

1. Start (`0xb0b60`): map direct memory (in `0xb0710`), `Mprotect` twice, `Init`, `GetRegisterDefaults2`,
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
| Display buffers | `Surface.pixel_format` is 32 bits and two formats are known; a tiled buffer that was rendered to is presented from its image | **Registered (A2); showing them is new.** This title's are in "The display buffers" above |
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
| M1 (W-MEM5) | protect memory through both backends; `sceKernelMprotect` | **done (`e1b0e54`):** the tests see the write refused, and run 2 reaches `sceAgcInit` |
| A1 (W-AGC) | `Init_0090`, register defaults, Trinity mode, owner and resource registration, `CreateShader` (relocates the shader object) | **done (`625132a`):** tests over a synthetic shader object; run 3 gets past `sceVideoOutOpen` |
| A2 (W-AGC, VideoOut) | `RegisterBuffers2`, 64-bit format words, the title's tiling mode | **done (`ee4cfb0`):** run 4 registers its buffers |
| A3 (W-AGC) | the rest of the 42: writers, patches, primitive state and interpolants, submit, suspend point | **partly done (`87944e6`):** each builder's packets are tested word by word. **Not done: the title has not submitted, and `SuspendPoint` waits for A4** |
| **A4, next** (W-AGC, executor) | gfx10 state per generation: indirect register tables, defaults, `RELEASE_MEM`, **`NOP` flip, wait and context subtypes** | synthetic buffers: flips happen, and an unknown subtype stops by name. **A title that only flips shows its (blank) frames here** |
| R1 (W-RDNA) | gfx10 decoding for all 66 programs, every length and operand checked against `llvm-objdump`; SDWA included | 66 of 66 decode to their end, and the list equals LLVM's |
| R2 (W-RDNA) | translate a pass-through NGG prologue, then `vex_clear_vv` and `pix_clear_p` | `spirv-val` clean, and drawn on GPU 1 with the expected colour |
| A5 (W-AGC, renderer) | gfx10 colour target, viewport and user-data registers; buffer descriptors | **the milestone, if the first frame is a clear** |
| R3 + A6 | per-draw vertex fetch (point 2), gfx10 T#/S#, indexed draws | `sprite` draws: the first real picture. Compare it with the same effect's GL source |
| T1 | a gfx10 detiler, if the title's textures or display buffers are tiled | textures checked against the title's own image files |

A1 to A4 and R1 don't need a picture. A1 to A3 changed only the host side. **Update (W-AGC):**
A4 is next, but its list should come from the first submit's dump, which needs a run that gets
past loading. The order of the slices is unchanged.
