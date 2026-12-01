# W-BRINGUP - DUMPS per-title bring-up with the fix loop

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup`, worktree
`D:\Projects\psxrs-bringup`, base `c89ddd5`.

Sources, per the owner's direction: every PS4 game present in `P:\Games\PS4\DUMPS` at run time.
The set is enumerated from the folder contents each session; no title list is hardcoded here, in
code, or in any command, and no title has special status. A title folder may hold several readable
source roots (folder dumps, fake packages, patch packages); each root is censused and recorded, and
the root whose `param.sfo` reports the greatest version is the title's run source, chosen from the
bytes at run time. The inFAMOUS folder under `P:\Games\PS4\RECOMPS` is historical evidence only and
is never run by this wave. Runtime evidence lands under `target/` (ignored) and as command
transcripts in `docs/waves/evidence/`.

## Goal

Bring every DUMPS title up on the shared HLE using the fix loop. A title's bring-up is complete for
this wave when its real-run boundary is the GPU side (the VideoOut family or named graphics
imports) or a named structural failure this wave is actively fixing - never a silently recorded
missing function. G12 (lift TLS/dlopen cycle at caller `0x1402189c8`) is expected to reappear and
is diagnosed and fixed here.

## Method (binding, docs/04 section 4 verification tiers)

1. Enumerate DUMPS at run time. Census each readable source root (read-only, fast) and statically
   diff its NID-level import inventory against the `os` registry's implemented set. The diff is the
   worklist; most of it needs no real run.
2. Implement missing HLE backend-neutral in `crates/os`, one concern per file, each function with
   focused unit tests using mock `Args` (seconds). Amended no-stub policy (docs/00 section 2):
   caller-visible work with the best available values, tagged `console-sourced` or
   `reference-matched` with reference path/line in this doc. Facts are checked against the
   shadPS4Plus, PS4Recomp, AnyPS5(-ps4) and rps5e clones under `D:\Projects` and reimplemented in
   our Rust; no reference code is copied.
3. Only when a title's static diff is exhausted for its reached surface, run it for real (one heavy
   run at a time) to discover dynamic boundaries: demand roots, TLS/dlopen cycles (G12), loader
   gaps, retail/SELF variants. Fix what the run exposes in-wave.
4. Full gate (fmt --check, workspace clippy -D warnings, cargo test --workspace, release build,
   real runs) at commit and wave boundaries only.
5. NID facts go in `crates/os/data/ps4_nid_names.tsv`, verified byte-equal against the pinned rps5e
   merged exports at `D:\Projects\rps5e\crates\ps5nid\data\merged_exports.tsv`.

## Expected files

- `crates/os/src/registry.rs`: implemented-set enumeration for the static diff.
- `crates/loader/src/services/` and `crates/loader/src/model/`: NID-level missing import inventory
  (no disassembly, seconds-fast).
- `crates/build/src/cli/bringup.rs`: the `psxrs-build bringup <source>` verb - census summary plus
  the implemented-vs-missing diff with names.
- `crates/os/src/startup_*.rs`: one concern per file for each newly implemented HLE group, with
  `crates/os/tests/` query tests using mock `Args`.
- `crates/build/src/lift/` and `crates/os/src/startup_tls.rs`: the G12 diagnosis and fix.
- `crates/os/data/ps4_nid_names.tsv`: new NID name rows, byte-equal verified.
- `docs/waves/evidence/bringup-*.txt`: command transcripts and counts.
- `docs/waves/BRINGUP.md`: this doc, with the per-title status table below filled from run-time
  results.

## Verification

1. Unit tests cover every implemented function's caller-visible behavior with mock `Args`,
   including malformed arguments (seconds-fast; `cargo test`).
2. The static diff for every enumerated source root is recorded below with implemented vs missing
   counts, before and after the wave's HLE work.
3. Every title's real run either stops in the VideoOut/graphics family by its own named trap, or
   stops at a named structural failure with an in-wave fix or exact evidenced diagnosis (G12).
4. Runs end by themselves; zero owned processes remain; only owned PIDs are closed.
5. Full gate at commit boundaries: `cargo fmt --all -- --check`, workspace clippy with warnings
   denied, `cargo test --workspace`, `cargo build --workspace --release`.

## Limits

No PM4 execution, Vulkan, present, window, shader, GPU, audio output, pad delivery, movie, save,
or gameplay claim: the GPU side is the boundary, not a deliverable. Reference projects supply
facts only (docs/02 section 2.8). If a run stops at a sourced but unimplemented operation before
the GPU side, the exact next call is recorded by name and becomes the next worklist item; it is
never silently recorded.

## Per-title status

Rows are added from run-time enumeration results only (census counts, static diff before/after,
real-run boundary, commands, package stats); the row set is evidence, not a source list.

| Title id | Census (executables/imports/unresolved) | Static diff before -> after | Real-run boundary | Evidence |
|---|---|---|---|---|
| CUSA29604 | 12 / 1,274 / 922 | 474 missing -> 422 after session 6's batches -> 411 | lift: **GPU boundary**: `sceVideoOutOpen` after 1,240 imports (session 7; before it: a 32-byte `ymm` store that wrote 16 bytes, then NpTrophy) | `docs/waves/evidence/bringup-session7-20261130.txt` |
| CUSA03694 (Gravity Rush 2) | patch over base: 5 / 1,343 / 944 | 654 / 770 missing -> 596 / 720 -> 582 (one source) | lift: **GPU boundary**: `sceVideoOutOpen` after 7,878 imports (session 7: built from the patch package over its base, 251 chunks; `/app0` read from the two packages in place) | `docs/waves/evidence/bringup-session7-20261130.txt` |
| CUSA11712 | - | built this session (61 chunks), first time | lift: **GPU boundary**: `sceVideoOutOpen` after 439 imports (session 5) | `docs/waves/evidence/bringup-session5-20261130.txt` |
| CUSA08373 | 3 / 702 / 590 (449 missing at the base) | built this session (68 chunks) after `PT_SCE_RELRO` and five instructions | lift: **GPU boundary**: `sceVideoOutOpen` after 449 imports (session 5) | `docs/waves/evidence/bringup-session5-20261130.txt` |
| CUSA03235 | 10 / - / 736 | 521 missing (baseline) -> 518 at milestone 1 -> 21 more implemented in session 2 -> 9 more and 177 `libSceLibcInternal` slots bound to the bundled libc in session 3 | lift: **GPU boundary**: `sceVideoOutOpen` (`libSceVideoOut:Up36PTk687E`) after 3,234 imports (session 5; before it: the direct-memory EINVAL and a switch on a `jbe` taken edge) | `docs/waves/evidence/bringup-session5-20261130.txt` |

## Session 7 (2026-11-30, base `6601d8f`): Neptunia to VideoOut, packages as `/app0`

| Stop | Cause | Fix |
|---|---|---|
| Neptunia: guest write to `0x3a4133018` in eboot `f_14017ae10` (461 imports) | **lifter bug, not memory.** The instruction trace (`PSXRS_LIFT_INSTRUCTION_TRACE=14017ae10`) showed the callee `f_1400d15a0` (`vector<bool>` insert) returning `0xc208eb5c0` where 0 was due; it reads a 32-byte iterator the caller passes on the stack with `vmovups ymm0,[rbp-0x50]; vmovups [rsp],ymm0`. The store was emitted as `lx_vec_move(c,-1,(r4),0,0,16,0)`: 16 bytes. `simd_operand.rs::vector_bytes` took the width from operand 0's register, which a store (memory destination) does not have, so **every `ymm` store (`vmovups/vmovaps/vmovupd/vmovdqa/vmovdqu/vmovntps/vmovntdq [mem],ymm`) wrote only its low half**, in every lifted title. The flexible-memory map two calls earlier was innocent | a store takes its width from its source register (`translator/tests/vector_store_widths.rs`: nine forms, failed before at `vmovups [rsp],ymm0`; executed in `executed_lowerings.rs`). Neptunia rebuilt: 174 of 189 objects recompiled |
| Neptunia: `sceNpTrophyCreateHandle` (`libSceNpTrophy:q7U6tEAQf7c`) unimplemented, at 1,215 imports | missing HLE | `startup_np_trophy*.rs`: handles (4) and contexts (8, one per user and service label) as slot ids; `RegisterContext` reads the directory of `/app0/sce_sys/trophy/trophyNN.trp` through the VFS (`package::formats::trp`; Neptunia's real file: 50 entries) and counts the consecutive `TROPnnn.PNG`; `GetTrophyUnlockState`, `UnlockTrophy` (the set lives for the run), game/group/trophy icon copies. `GetGameInfo`/`GetGroupInfo`/`GetTrophyInfo`/`ShowTrophyList`/`CaptureScreenshot` stay unimplemented by name (they need the package's encrypted `TROPCONF.ESFM`) (`os/tests/np_trophy_queries.rs`, `package/tests/trp_tests.rs`) |
| **Neptunia now:** `sceVideoOutOpen` (`libSceVideoOut:Up36PTk687E`), unimplemented | the GPU side | **boundary reached** (1,240 imports) |
| Gravity Rush 2 could not be built: the patch package holds only `eboot.bin` | a patch is not the game alone | `package::services::overlay::layers`: a package whose `param.sfo` CATEGORY starts `gp` finds its application in the same folder by bytes (a `\x7FCNT` file with the same title id and a `gd` category; the greatest version of several) and is refused by name without one (`Reason::MissingBase`); `open_executables` merges the layers by path, the patch winning (`formats/overlay.rs`, `package/tests/overlay_tests.rs`; on the real pair: the patch's eboot over the base's four modules) |
| Gravity Rush 2: `/app0` was served from folders only | the file table held `std::fs::File` | `os::Mount` (what a path is, open for positioned reads) with `HostMount`, `PackageMount` (a `Pkg4` read in place: `Pkg4Reader` decodes one 64 KiB PFS block at a time and keeps the last, `formats/block_range.rs`; `sce_sys/param.sfo`, `playgo-chunk.dat`, `icon0.png` from the entry table) and `LayeredMount` (patch first). A descriptor is a `FileSource` plus its own offset; PlayGo reads its table through the same mount. `lift-run` serves a package source's layers (`lift_run/app0.rs`). Tests: `package/tests/block_range_tests.rs` (6), `os/tests/mount_queries.rs` (4, the guest file calls over two layers), real pair opt-in (`PSXRS_DUMP_PS4_PATCH`: ranged reads of the 100 MB eboot equal the whole read) |
| Gravity Rush 2 build: `unsupported lift instructions: records=2 sites=99` (`rdtscp` 1, `vmaskmovdqu` 98, eboot, strong; 44,550 functions / 4,958,920 instructions) | not lowered | `simd_mask.rs`: `maskmovdqu` (legacy and VEX) stores at `[rdi+k]` each byte whose mask byte has its top bit set; `lower_misc.rs`: `rdtscp` = the host's counter and processor id (`translator/tests/masked_byte_store.rs`; executed in `executed_lowerings.rs`) |
| Gravity Rush 2 build: `chunk_00008.c: call to undeclared function '__rdtscp'` | the runtime header's includes do not declare it | `__builtin_ia32_rdtscp`; `rdtscp` now runs in the executed fixture, which compiles it |
| Gravity Rush 2: builds (251 chunks, 458 MB image), runs 7,826 imports into the game's `main`; `sceKernelSetGPO(0xff)` (`ca7v6Cxulzs`) unimplemented | missing HLE | `startup_process.rs`: `sceKernelSetGPO` / `sceKernelGetGPI` answer 0: the pins exist on development kits only (`signal_queries.rs`) |
| Gravity Rush 2: `sceAppContentAppParamGetInt(1, out)` (`99b82IKXpH4`) unimplemented, at 7,855 imports (after reading `args.txt`, 107 bytes, out of the package) | missing HLE | `startup_app_param.rs`: id 0 = the full-application SKU flag, ids 1-4 = `USER_DEFINED_PARAM_n` from `/app0/sce_sys/param.sfo` through the VFS (`package::formats::sfo::integer`, the `0x0404` four-byte entries), else the parameter error (`os/tests/app_param_queries.rs`, `package/tests/sfo_tests.rs`) |
| Gravity Rush 2: `sceNpSetContentRestriction` (`A2CQ3kgSopQ`) unimplemented | missing HLE | `startup_np.rs`: the 24-byte structure checked field by field (size, default age, count, table) (`os/tests/np_manager_queries.rs`) |
| Gravity Rush 2: `sceSaveDataInitialize3` (`TywrFKCoLGY`) unimplemented | missing HLE | `startup_save_data.rs`: Initialize, Initialize2 and Initialize3 are one operation (`dialog_queries.rs`); mounts stay with the saves slice |
| **Gravity Rush 2 now:** `sceVideoOutOpen` (`libSceVideoOut:Up36PTk687E`), unimplemented | the GPU side | **boundary reached** (7,878 imports) |

Also landed:

- **`scePthreadCondTimedwait`** (`BmMjYxmew1w`, imported by all five titles): the wait split out
  into `startup_cond_wait.rs` with a deadline; ETIMEDOUT after the microseconds, the mutex held
  again (`os/tests/cond_timedwait_queries.rs`).
- **Trophy packages of a package source**: `PackageMount` serves
  `sce_sys/trophy/trophyNN.trp` from entry ids `0x1400 + NN`.
- **Thread-key destructors run when a thread finishes** (G14 item). The lift runner, on the
  finishing thread and after the `_sceKernelSetThreadDtors` hook, asks the runtime's own
  `thread_specific_next` (a request shaped like an import's, under index `0xffffffff`) until it
  answers 0, and calls each `(destructor, value)` pair it gets: value cleared first, deleted
  keys and null values skipped, four passes at most (shadPS4Plus `pthread_spec.cpp:12,44-91`;
  order after the hook as AnyPS5-ps4 `Thread.cpp:556-577`). `os/tests/thread_specific_queries.rs`,
  `lift/tests/runner.rs`, `lift_run/tests/lift_protocol.rs`. The native backend has no
  thread-finish request yet (G14).
- **Executed fixture for the text-only lowerings** (G14 item):
  `translator/tests/executed_lowerings.rs` under `PSXRS_LIFT_PROBE` compiles the emitted C and
  checks `addsubpd`, `paddsw/psubsw/paddsb/psubsb` at their saturation limits, `sfence`,
  `crc32` (8- and 64-bit, against a CRC-32C written in the test), the 32-byte store and
  `maskmovdqu`.
- **The boundary titles rebuilt** on the cross-jump loader change, the store fix and the new
  runner: Estival 3,234, Peach Beach Splash 449, Burst Re:Newal 439 imports, each stopping at
  `sceVideoOutOpen` as before.

Static diff after this session (263 registry entries: 244 + 11 trophy + the runtime call + 7
from the Gravity Rush 2 loop and the timed wait): Estival 409, Peach Beach Splash 386, Burst
Re:Newal 423, Neptunia 408, Gravity Rush 2 582 missing (base and patch are one source now, 5
executables); 903 unique `(library, NID)` lines across the five sources.

## Closing (end of session 7, 2026-11-30)

**Every DUMPS title reaches the GPU boundary on the lift backend**: each stops by name at
`sceVideoOutOpen` (`libSceVideoOut:Up36PTk687E`), unimplemented, the first call of the VideoOut
family, which is W-X6's.

| Title | Source run | Build (functions / instructions / chunks) | Imports before the boundary | Result |
|---|---|---|---|---|
| Senran Kagura Estival Versus (CUSA03235) | folder | 28,259 / 1,705,260 / 78 | 3,234 | `sceVideoOutOpen` |
| Senran Kagura Peach Beach Splash (CUSA08373) | folder | 27,511 / 1,512,624 / 68 | 449 | `sceVideoOutOpen` |
| Senran Kagura Burst Re:Newal (CUSA11712) | folder | 23,658 / 1,248,678 / 61 | 439 | `sceVideoOutOpen` |
| Neptunia x Senran Kagura: Ninja Wars (CUSA29604) | folder | 39,208 / 2,420,117 / 188 | 1,240 | `sceVideoOutOpen` |
| Gravity Rush 2 (CUSA03694) | patch package 01.11 over base package 01.00 | 44,550 / 4,958,920 / 251 | 7,878 | `sceVideoOutOpen` |
| inFAMOUS Second Son (CUSA00223; RECOMPS, historical evidence) | folder | 45,203 / 2,401,570 / 102 | 2,989 | `sceVideoOutOpen` |

All six were built or rebuilt this session on the final loader, translator and runner and run to
the boundary (evidence: `docs/waves/evidence/bringup-session7-20261130.txt`). No title stops at a
structural failure. Nothing past the boundary is claimed: no VideoOut, PM4, shader, audio, pad,
save or gameplay behavior was exercised (see Limits).

What the wave leaves open, by owner:

- **W-X6:** the VideoOut family and GnmDriver (the boundary itself).
- **W-X8:** SaveData mounts and dialogs, Pad, AudioOut/Audio3d/Ngs2, AvPlayer.
- **Named gaps in `os` (unimplemented by name, none reached before the boundary):** the
  writable mount (`/data`, `/temp`: mkdir, rename, unlink, rmdir, truncate, fsync, pwrite);
  `munmap` and direct-memory release; `sceKernelGetdirentries`; `signal`/`sigreturn`; the
  module-unwind queries; libSceFiber and libSceUlt; `sceKernelLoadStartModule` (Gravity Rush 2
  imports it and ships `sysdata/libSceSecure.prx` outside `sce_module`); the NpTrophy calls that
  need the encrypted trophy configuration; the Net/Http/Ssl/Np* families; Font, Json2, the
  image codecs. The static diff lists every one: 903 unique lines across the five sources.
- **G14 side findings still open:** the native backend has no thread-finish request, module
  table, process parameters or flexible memory; condition, condattr, rwlock and thread-attribute
  handles are host addresses; the lift runner's READ/WRITE requests do not range-check; a
  stale `DONE` source; `lx_trace_dispatch` faults on unmapped memory; class-5 halts do not name
  the instruction; trophy unlocks do not persist across runs. New this session: `param.sfo`'s
  string reader accepts the integer format code (`0x0404`) for its string keys (W-PKG4's
  reader and its test fixture; harmless for the keys it reads); a folder dump in the dump-tool
  layout keeps `sce_sys` outside `app0`, so `/app0/sce_sys/param.sfo` is not served for it;
  `PackageMount` reads a whole metadata entry to report its size; a `\x7FFIH` package source
  still has no `/app0`; Burst Re:Newal and Peach Beach Splash have update packages beside
  their folder dumps that this wave did not layer over the folders.

Session-7 commits on `wave-bringup`: `f035b4e`, `1320d19`, `0041b94`, `3a8740f`, a merge of
`main` (W-X10, W-X7 census) and the closing commit; gate green at the last (fmt check, workspace
clippy `-D warnings`, `cargo test --workspace`).

## Session 6 (2026-11-30, base `5d760fd`): the static worklist in batches

The owner changed the method mid-session: stop leaving small functions unimplemented until a run
reaches them; take the static import diff across every DUMPS source as the worklist, implement the
small, well-defined functions in batches without running games, then rerun the titles.

**The diff verb under-counted nothing but over-counted run-time families.** `psxrs-build bringup`
registered only `register_startup`, so the per-run families (files, PlayGo, modules, process
parameters, flexible memory) showed as missing (`sceKernelLseek` among them). It now registers
them with placeholders (their handlers read run-time inputs only when called).

Static diff, unique (library, NID) pairs missing across the six sources (Gravity Rush 2's base and
patch counted as one title; the patch alone lists 171 libc NIDs its base's bundled libc provides):

| Point | Registry entries | Missing per source (Estival / PBS / Burst / Neptunia / GR2 base / GR2 patch) | Unique missing |
|---|---|---|---|
| before batch 1 | 168 | 468 / 427 / 465 / 474 / 654 / 770 | 1,301 |
| after batch 2 | 244 | 421 / 394 / 431 / 422 / 596 / 720 | 1,236 |

| Batch | Implemented (by title count) | Commit |
|---|---|---|
| Neptunia | `gettimeofday` (both libraries) with the host zone, `sceKernelGettimeofday`, `sceKernelGettimezone`, `nanosleep`/`usleep` (both), `sceKernelNanosleep`, `sceKernelUsleep` | `63cba4f` |
| 1 | thread-specific keys (4 sce + 4 POSIX names, both libraries); attribute getters (detachstate, stacksize, schedparam), setschedpolicy, setaffinity; live-thread get/set priority and affinity, `scePthreadGetthreadid`; `pthread_attr_destroy`/`setstacksize` aliases; process time, process counter and frequency, `sceKernelReadTsc`, `sceKernelSleep`, `getpid`, `sceKernelIsAddressSanitizerEnabled`, `_exit` and `__stack_chk_fail` (stop the run by name); libSceRtc current/network tick, clock local time, GetTick/SetTick with date-time checks, TickAdd seconds/minutes/hours/days, tick resolution; `sceSysmoduleIsLoaded`; SystemService GetStatus/ReceiveEvent/HideSplashScreen; UserService GetEvent/Terminate; AppContent Initialize/GetAddcontInfoList | `8cf787c` |
| 2 | event flags (create/set/clear/wait/poll/cancel/delete), semaphores (create/wait/poll/signal/delete), event queues with user events (create/delete/wait, add/edge/trigger/delete, id/filter/udata readers); one shared handle table (ids, never host addresses) and one blocking step that honours the guest timeout and the lifecycle stop | `3a02077` |

Deferred, with reasons (named gaps, not stubs):

- needs design (owner's exclusions): GnmDriver (125), VideoOut (11), AudioOut/Audio3d/Ngs2,
  AvPlayer, Net/Http/Ssl/Rudp/NpToolkit/Np* (some 400 NIDs), SaveData/SaveDataDialog, Pad,
  Camera/Hand/HandTracker/Depth, Font/FontFt, Jpeg/Png decoders, Json2, VideoRecording,
  ScreenShot, the dialogs.
- needs a writable mount first: `sceKernelMkdir`, `...Rename`, `...Unlink`, `...Rmdir`,
  `...Ftruncate`, `...Truncate`, `...Fsync`, `...Pwrite` (5 titles each): `/data` and `/temp`
  are refused by name today; a host-backed writable mount is its own slice.
- needs runtime work: `sceKernelMunmap`/`munmap` (no backend unmap in `Args`),
  `sceKernelReleaseDirectMemory`, `scePthreadAttrSetstack` (the runner allocates its own
  stacks), `scePthreadCondTimedwait`, `sceKernelGetdirentries` (directory reads over the VFS),
  `sceKernelMlock`, `signal`/`sigreturn`, `__elf_phdr_match_addr`,
  `sceKernelGetModuleInfoForUnwind`, `sceKernelInternalMemoryGetModuleSegmentInfo`,
  `sceKernelPrintBacktraceWithModuleInfo`, `__pthread_cxa_finalize`, `getrusage`, libSceUlt
  and libSceFiber (guest context switching).
- references disagree or are wrong: `sceKernelConvertUtcToLocaltime` /
  `...LocaltimeToUtc` (shadPS4 mixes seconds and minutes in `west_sec`; needs console
  evidence), libScePosix socket names.
- (closed in session 7) thread-key destructors are called when a lift thread finishes; the
  native backend still has no thread-finish request.

## Session 5 (2026-11-30, base `4e45bae`; the lead's brief calls it session 4): Estival to VideoOut

| Stop | Cause | Fix |
|---|---|---|
| Estival: `sceKernelAllocateDirectMemory(0, 0x120000000, 0x6c000, 0, ...)` EINVAL | our checks refused alignment 0 (shadPS4: 16 KiB), any alignment that is not a power of two, and a search end above the direct-memory size (both references clamp it); a full range answered ENOMEM where both answer EAGAIN | `startup_memory.rs::allocate`: shadPS4's checks in its order (negative bounds, length or non-zero alignment not a 16 KiB multiple, type > 10, null output: EINVAL), alignment 0 = 16 KiB, rounding by remainder, end clamped, a too-small or full range EAGAIN (`0x80020023`); the free-fit walk now also sees allocations that start before `start` (`os/tests/direct_memory_queries.rs`, 4 tests, all failed before) |
| Estival: "host write to `0x18438e361`, inside `lift-image.exe`" | **not an escape.** The exception line's `address=` was `ExceptionAddress`, the faulting *host instruction* (in `f_1403b2390`, `lift-image.exe` image base `0x180000000`); its `guest=0` was the target: guest address 0, inside the reservation but never committed. The lifted store (`mov [rdx+r12],rax`, r12 = 0, value `0xffffffff`) passed `lx_range` correctly; the game wrote through the null its failed allocation left. No store left guest memory | the allocation fix removes it; the exception line now prints `instruction=`, `target=` and `guest=`/`outside-guest=` so a real escape is named (`lift/tests/runner.rs`) |
| Estival: dispatch to `0x14046023b` from `0x140460239` (kind 3, not a function start) | a relative jump table (`cmp rcx,0xf; jbe in_range; <out-of-range path>; in_range: ... lea; movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx`) recognized by neither side: (1) the loader carried the path history only along a conditional branch's fall-through, and here the in-range path is the `jbe`'s taken edge; (2) the loader's bound reader did not accept a 64-bit `cmp r64, imm8` (`Immediate8to64`); (3) the translator searched six instructions back in address order, and the `cmp` is thirteen back across the out-of-range path | (1) `loader/analysis/cfg.rs`: both edges carry the history; (2) `table_bounds.rs` reads the sign-extended 64-bit immediates, with an overflow-safe count; (3) `translator/src/table_path.rs`: the bound is searched along the path (back through fall-throughs, across to the branch that targets a block whose predecessor cannot fall through), 16 instructions like the loader (`loader/tests/table_history_tests.rs` 2 new, `translator/tests/jump_table_paths.rs` 2 new; the positive ones failed on `4e45bae`, proved in a scratch copy) |
| **Estival now:** `sceVideoOutOpen` (`libSceVideoOut:Up36PTk687E`), unimplemented | the GPU side | **boundary reached** (3,234 imports) |
| inFAMOUS: `scePlayGoInitialize` unimplemented | no PlayGo | `package::formats::playgo` (`playgo-chunk.dat`: header, chunk/mchunk tables, labels, sizes; every table checked against the file; the four DUMPS folder titles' files parse) and `os::register_playgo` over `/app0` (`startup_playgo*.rs`: one handle, every chunk LocalFast, progress = the chunks' mchunk sizes, language mask from the system language, settable speed with the 30 s Suspended return; a title without the file "does not use PlayGo"; a malformed file stops the run by name). inFAMOUS: Initialize, Open, GetLocus, SetLanguageMask, Set/GetToDoList, 71 GetProgress, all 0 |
| inFAMOUS then idled at 1,385 imports, 0.6 CPU-s: the G12 picture again (main's last import `scePthreadCondInit` at `0x14002cc8f`, threads 2-3 in `scePthreadCondWait`) | **a runner teardown bug, not a guest wait:** main had *halted*, but `stop_threads()` waited `INFINITE` on the guest threads before `DONE` was printed, and those threads were parked in host waits that only `lift-run`'s lifecycle stop (sent after `DONE`) releases; a thread that issued a request after `DONE` waited forever. Then `lift-run` reported the released `scePthreadCondWait` as the stop | `runner.rs`: `DONE` before the join; `runner_transport_c.rs`: threads not finished when main stops are ended with the process (the guest's `exit` ends every thread); `lift_protocol.rs::is_fault`: a lifecycle-stop release is never the stop (`lift/tests/runner.rs`, `lift_run/tests/lift_protocol.rs`). This is very likely what the session-1/2 G12 "idle" was: a hidden halt |
| inFAMOUS: the hidden halt, a kind-4 dispatch to `0x14001ce15` from `0x14001cdba` (libSceFios2's printf) | switch `cmp r10d,7; ja; movsx; mov ecx,r10d; mov r10d,2; lea; movsxd rcx,[rax+rcx*4]; add; jmp rcx`: the loader refused a copied selector whose source is written *after* the copy, though the copy holds the bounded value (the translator already applied the right rule: no write between the `cmp` and the copy) | `table_bounds.rs::copied_bound`: the source must not be written between the `cmp` and the copy, on either side (unit test failed on `4e45bae`) |
| inFAMOUS idled again at 1,616 imports (reaching SystemService, Net, NpManager, CommonDialog), 0.44 CPU-s, main with **no import in flight**, six threads in `scePthreadCondWait` | **a transport deadlock:** `transact()` used slot `pending[id % 256]` and waited while it was taken; a parked condition wait holds its slot until answered, so main's request blocked before it was even sent once its id collided with a parked one (six parked of 256: certain within a few hundred requests) | `runner_transport_c.rs`: a request claims any free slot under `slot_lock`, the reader finds the slot by id (`lift/tests/runner.rs`). inFAMOUS then ran on to 1,630 imports |
| inFAMOUS: main halted on a kind-3 dispatch to `0x14000fba2` from `0x14000f60b` | switch `cmp bx,0x25; ja; movzx ecx,bx; lea; movsxd; add; jmp rcx`: neither side took a zero-extending `movzx` as a selector copy, and the loader had no 16-bit immediate forms. A copy must also be compared at least as wide as it reads (`cmp si,N; mov ecx,esi` bounds nothing; neither side checked) | loader and translator accept `movzx` from a register as a copy and require the compare to cover the bits the copy reads; loader reads `Immediate8to16`/`Immediate16` (tests on both sides; the translator one failed on `4e45bae`) |
| the run then exited `0xc0000005` after `DONE` | `main` released the guest reservation while service threads could still answer requests against it | the release is dropped; process exit frees it |
| inFAMOUS: `libSceDiscMap:lbQKqsERhtE` (`sceDiscMapIsRequestOnHDD`) unimplemented, at 1,658 imports | missing HLE | `startup_disc_map.rs`: `IsRequestOnHDD` and `ioKMruft1ek` answer NO_BITMAP_INFO (`0x81100004`) and write nothing, as both references do; the DiscMap calls they disagree on stay unimplemented by name (`os/tests/disc_map_queries.rs`) |
| inFAMOUS: `libScePosix:dQHWEsJtoE4` (`pthread_mutexattr_init`), at 2,709 imports | the POSIX names of libkernel calls were not exported | `startup_posix.rs`: 14 `libScePosix` NIDs (pthread mutex/mutexattr/attr/create/join/self, `clock_gettime`) run the registered `sce` function: pthread forms return the errno, `pthread_self` its value, `clock_gettime` -1 with the thread's errno set (`Registry::function`; `os/tests/posix_queries.rs`) |
| **inFAMOUS now:** `sceVideoOutOpen`, unimplemented | the GPU side | **boundary reached** (2,988 imports) |
| Peach Beach Splash (CUSA08373) build: `eboot.bin at 0x898010, relocation target: outside mapped PT_LOAD ranges` | the eboot has a `PT_SCE_RELRO` segment (read-only-after-relocation data, which the console maps like `PT_LOAD`); the relinker laid out, and the loader read, `PT_LOAD` only | `loader::constants::PT_SCE_RELRO`, `Segment::loaded()`; relinker layout, the loader's virtual reads and the virtual image take both kinds (`relinker/tests/relro_segments.rs`, both failed on `4e45bae` with this exact error) |
| Peach Beach Splash build: `unsupported lift instructions: records=4 sites=40` (`vaddsubpd` 1, `vpaddsw` 23, `vpsubsw` 13 in the eboot; `sfence` 3 in libc), all in strong functions | not lowered | `lx_vec_addsub` takes the lane width (`addsubpd`); `lx_vec_adds`: signed saturating byte/word add and subtract (`paddsb/w`, `psubsb/w`, legacy and VEX); `sfence` is the same ordering barrier as `lfence`/`mfence` (`translator/tests/saturating_lanes.rs`, emitted-text; no default test executes the C) |
| Peach Beach Splash: `libSceLibcInternalExt:NWtTN10cJzE` (`sceLibcHeapGetTraceInfo`) after 7 imports | missing HLE | `startup_heap_trace.rs`: getSegmentInfo 0 and pointers to a zero mask and a zero 64-entry mstate table in one guest page mapped on first use (all three references agree; `os/tests/heap_trace_queries.rs`) |
| Peach Beach Splash: dispatch to `0x14154c6e9` (mid libc memcpy) from `0x14154c0e9`, kind 3 (the `DONE` line's source was a stale earlier dispatch; `PSXRS_LIFT_DISPATCH_TRACE` showed the real one) | libc memcpy's switch `cmp rdx,0x11; jae; lea rcx,[table]; movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx` jumps through the *base* register; both sides recognized only `add loaded, base; jmp loaded` | both orders recognized on both sides (`translator/tests/jump_table_paths.rs`, `loader/tests/table_history_tests.rs`; both failed on `4e45bae`) |
| the same switch still left its arms undecoded | **an off-by-one on both sides:** `cmp reg,N` was always counted N+1 entries, right for "at most" (`ja`/`jbe`) but one too many for "below" (`jae`/`jb`, memcpy's `cmp rdx,0x11; jae`); the loader then read an entry past the table, found it was not code, and dropped the whole table; the translator kept a bogus extra case | the count comes from the first conditional branch after the compare: "below" proves N, otherwise N+1 (`table_bounds.rs` unit test, `jump_table_paths.rs`). Every title's "below" tables were affected |
| Peach Beach Splash: class-5 halt (guest access outside guest memory) at `0x415d91a8415d9168` after 158 imports, still in libc init | **lifter bug:** libc builds a pointer pair with `vmovq xmm0,rcx; vmovq xmm1,rax; vpunpcklqdq xmm0,xmm1,xmm0`; the result was the two pointers' low *dwords* interleaved. `simd_permute.rs::element_width` tested `"dq"` before `"qdq"` and `'d'` before `"pd"`, so `punpck[lh]qdq` and `unpck[lh]pd` interleaved 4-byte lanes. Every lifted title was affected wherever they occur | exact suffixes, longest first (`translator/tests/unpack_widths.rs`, nine forms; failed on `4e45bae` at `punpcklqdq`) |
| Peach Beach Splash: `sceKernelIsNeoMode` (`WslcK1FQcGI`) unimplemented, at 426 imports | missing HLE | 0: the runtime models a base PS4, as both references do by default (`signal_queries.rs`) |
| **Peach Beach Splash now:** `sceVideoOutOpen`, unimplemented | the GPU side | **boundary reached** (449 imports) |
| Burst Re:Newal (CUSA11712): builds first time (61 chunks); first import `_sceKernelSetThreadDtors` (`rNhWz+lvOMU`) unimplemented | missing HLE, and no way to run guest code at thread finish | `startup_thread_exit.rs`: the callback registers once (null or twice fails by name) as a new `GuestCall::ThreadExitHook`; `lift-run` sends `DTORS`; the runner records it and calls it on each guest thread after its entry returns, keeping the entry's result (the lift runner's only thread-finish path); the native backend refuses it by name (`os/tests/thread_exit_queries.rs`, `lift/tests/runner.rs`) |
| Burst Re:Newal: `_sceKernelSetThreadAtexitCount` (`pB-yGZ2nQ9o`), then `sceKernelGetSanitizerMallocReplaceExternal` (`py6L8jiVAN8`) | missing HLE | the atexit count/report hooks (`WhCc1w3EhSI` too) register once and are called by nothing, as in AnyPS5; the sanitizer replacement queries (malloc and new) return null: no sanitizer (this libc branches the same way on null and on a table of nulls) |
| **Burst Re:Newal now:** `sceVideoOutOpen`, unimplemented | the GPU side | **boundary reached** (439 imports) |
| Neptunia x Senran Kagura (CUSA29604) build: `unsupported lift instructions: records=1 sites=2; sce_module/libSceJobManager.prx RIP 0xea9 unsupported_crc32` (strong functions 39,208 / 2,420,117 instructions) | SSE4.2 `crc32` not lowered | `lower_misc.rs::crc32`: CRC-32C (reflected 0x82F63B78) over the source's bytes into the destination's low 32 bits, zero-extended (`translator/tests/crc32.rs`, emitted-text) |
| Neptunia x Senran Kagura: builds (188 chunks); `pthread_mutex_lock` (`7H0iTOciTLo`) under **libkernel** unimplemented, at 63 imports; then `pthread_cond_broadcast` | the POSIX aliases were registered under `libScePosix` only; the console exports each POSIX NID from both libraries | `startup_posix.rs` registers every alias under both, plus `pthread_cond_broadcast/wait`, `pthread_rwlock_unlock/rdlock/wrlock` (`posix_queries.rs`) |
| Neptunia: `_write(2, ..., 59)` (`FxVZqBAA7ks`) unimplemented | missing HLE | `startup_console_write.rs`: `sceKernelWrite`, `_write`, `write` on fds 1-2 copy to the host's stderr and return the count; other descriptors EBADF (`posix_queries.rs`) |
| Neptunia then printed `__cxa_guard_release failed to broadcast condition variable` and trapped (`int 0x44`) | `pthread_cond_broadcast` on a **statically initialized** condition (handle 0) answered EINVAL: conditions were only ever created by `scePthreadCondInit` | `startup_cond.rs::condition`: a handle of 0 becomes a condition on first wait/signal/broadcast, under the objects lock (shadPS4 `CHECK_AND_INIT_COND`; `posix_queries.rs`) |
| **Neptunia now:** `gettimeofday` (`n88vx3C5nW8`), unimplemented, at 314 imports | missing HLE (needs the host timezone for `tz`; shadPS4Plus `kernel/time.cpp:394-430`) | next session |

Estival's lift after the table fixes: proven jump-table targets 6,188 -> 10,143, instructions
1,625,043 -> 1,700,287 (proven-only 46,662 -> 121,906), demand unchanged (17,272 / 125,749),
78 chunks, clean compile 388 s at Below Normal on 16 cores.

## Session 4 (2026-11-30, after merge `cfdeb7b`): the file surface

| Stop | Cause | Fix |
|---|---|---|
| inFAMOUS: `sceKernelOpen("/app0/playgo.pgm")` unimplemented | no file calls | `startup_files.rs` (open/close, descriptor table from 3, `/app0` read-only: EROFS/ENOENT/EISDIR/ENOTDIR/EEXIST as shadPS4 orders them; devices and writable mounts fail by name) and `startup_file_io.rs` (read, pread keeping the position, lseek, fstat, stat in the 120-byte layout); the lift manifest records its `source` and `lift-run` serves `/app0` from the probed folder (plain root or a dump's `app0`; package sources not served yet) |
| inFAMOUS: `sceSysmoduleLoadModule(0x83)` outside the sourced subset | X5 accepted only `0xa4` | `data/ps4_sysmodules.tsv`: the 152 module ids of shadPS4Plus `sysmodule.h:15-169`, verified byte-equal against the header; unknown ids still fail by name |
| Estival: `sceUserServiceGetUserColor`, `sceUserServiceGetUserName` unimplemented | missing HLE | `startup_user_service.rs` (AnyPS5-ps4 semantics) |

inFAMOUS now reads `playgo.pgm` (128,318 bytes through open/lseek/read) and stops at
`scePlayGoInitialize` (`ts6GlZOKRrE`), unimplemented: PlayGo needs a `sce_sys/playgo-chunk.dat`
reader (chunk count, sizes, language mask; shadPS4Plus `playgo/playgo.cpp`,
`core/file_format/playgo_chunk.*`). Estival stops as in the status row.

## Session 3 (2026-11-30): milestone 5, Estival past `0xa0020008`

**Diagnosis of `0xa0020008`.** The import trace now prints the first three integer arguments
and two stack words. The unwind walk was a C++ throw, not an unwinder failure: libc's
`_Unwind_RaiseException` (`0x536b0`) walked `0x536fa`, `__cxa_throw` (`0x605d3`), libc
`0x60545`/`0x5ec01`/`0x5febd` up to the game frame `0x1403c48ed`, the return of
`operator new(0x648)`. `operator new` (`0x5fe80`) got null from `malloc` and threw `bad_alloc`;
nothing caught it, so `_Unwind_RaiseException` returned `_URC_END_OF_STACK` (5) and libc's
handler (`0x60750`) printed, backtraced (`0x53170`, the second walk) and terminated (`0x603c0`
raises `0xa0020008`). `malloc` failed because **libc's heap was never initialized**: libc's
init routine (its preinit array calls `_malloc_init`) never ran.

**Root cause: no bundled module's initializer ever ran, on either backend.** Every PS4 module in
every DUMPS title (and inFAMOUS) has `DT_INIT = 0`: the init routine is the module's first byte.
`relinker::startup_manifest::dynamic_address` dropped tags whose value is 0, so `initializers`
was always empty. FreeBSD rtld sets `obj->init = relocbase + d_ptr` whenever the tag exists and
shadPS4's `Module::Start` calls `init_virtual_addr + base` unconditionally.

| Stop | Cause | Fix |
|---|---|---|
| `0xa0020008` after the unwind walk | `DT_INIT = 0` read as absent; libc's heap uninitialized, `operator new` threw | `dynamic_address` keeps a present tag at 0; initializers libc first then by path (`relinker/tests/module_initializers.rs`) |
| (latent) finalizers | `StartupFacts.finalizers` held the *initializer* addresses reversed; native teardown would re-run every init | finalizers are each module's `DT_FINI` in initializer order (native calls them reversed) |
| libc init tail-called garbage | lift `run_at` passed leftover rdi/rsi/rdx; libc's init routine jumps to a non-zero rdx | lift runner clears rdi/rsi/rdx per initializer, as native passes zeros (`lift/tests/runner.rs`) |
| `sceKernelGetProcParam` unimplemented | `_malloc_init` reads the libc parameters | `startup_process_param.rs` over the manifest's `PT_SCE_PROC_PARAM` address |
| `_sceKernelRtldSetApplicationHeapAPI` unimplemented | `_malloc_init` registers its allocator table | `startup_heap_api.rs`: ten pointers copied, malloc/free required, no replacement |
| class-5 halt in libc init (`or [m+0x20],0x100`) | mutex handles were host `Box` addresses; libc sets `PMUTEX_FLAG_PRIVATE` in the kernel mutex's `m_flags` | `guest_objects.rs`: mutex objects are 0x80-byte zeroed slots in guest pages mapped through the backend, `m_flags` = type at +0x20; state keyed by guest address, slots reused after destroy |
| `scePthreadAttrGet` unimplemented | libc counts CPUs: AttrGet(self) then `scePthreadAttrGetaffinity`, popcount | `startup_thread_records.rs`: running threads' attributes (recorded at create, dropped at exit/join; the caller without a record is main, with defaults); affinity all ones while unset |
| `libSceLibcInternal:__cxa_atexit` unimplemented (a PRX's init) | 177 import slots in the PRXs name the system library; 69 of its 70 NIDs are exported by the bundled libc under `libc` | `relinker::constants::LIBRARY_ALIASES` + `ExportManifest::provides`: such imports bind to the bundled libc (one heap, one exit list); both binders use `provides` (`relinker/tests/library_aliases.rs`) |
| `sceKernelMapNamedFlexibleMemory` unimplemented | libc's heap grows with flexible memory | `startup_flexible.rs`: named/unnamed map and available size within the flexible budget (process flexible size less 64 MiB); `lift_run/process_memory.rs` passes the size |
| `sceSystemServiceGetDisplaySafeAreaInfo` unimplemented | game code after main | 132 bytes zeroed, `ratio` 1.0 |

Diagnostic aids kept: the `DONE` line in the lift-run error when the guest halts without a
fault; arguments and stack words in `PSXRS_X5_IMPORT_TRACE` lines.

**Lifter bug found through inFAMOUS: `SETcc`/`CMOVcc` wrote only when true.** With its libc
init now running, inFAMOUS aborted (`sceKernelDebugRaiseException 0xa002000b`, libc `abort`
called from libc's init entry `0x140209f00` because `_malloc_init` returned non-zero). Instruction
traces (`PSXRS_LIFT_INSTRUCTION_TRACE` of `0x140200610`, `0x140201fb0`, `0x682dd0`) showed the
mspace created (`0x220000020`) but the game's replacement init `0x682f00`
(`cmp [mspace],0; sete al; movzx eax,al`) returning `0xb0`, the stale low byte of rax: the
lowering was `if(cond){al=1;}`. `SETcc` always writes 0 or 1, and a 32-bit `CMOVcc` zero-extends
its register even when false. `translator/src/condition.rs` now writes the selected value
unconditionally (`translator/tests/conditional_writes.rs`: emitted-text check by default, an
executed fixture under `PSXRS_LIFT_PROBE`; on the old lowering rax kept `0x88` and rbx its upper
half). Every lifted title was affected wherever a false `SETcc`/`CMOVcc` mattered.

**inFAMOUS (historical evidence) after session 3:** X4 boundary still reached
(`main-after-runtime-init:0x63b9c0:callsite=0x93908a`, zero leaks, repeat runs equal) with 845
calls instead of 663 (libc and libSceFios2 initializers now run first); clean rebuild 91 of 99
units. **G12:** with `PSXRS_X5_CONTINUE=1` the idle after 889 calls no longer occurs; the run
makes 858 calls (all libkernel) and stops at `sceKernelOpen("/app0/playgo.pgm")` from
libSceFios2 (`0x14002bdd5`), unimplemented by name. The idle state of sessions 1-2 was reached
with no module initializer having run (libSceFios2's included) and with the `SETcc` bug; it is
not reproduced. G12 is closeable as "not reproduced on the corrected runtime" by the lead; the
file surface is the next worklist item.

## Session 2 (takeover, 2026-11-30)

The previous session's uncommitted work was committed unchanged as a checkpoint (`6e6e13e`) and
`main` merged in (`1af8024`: W-BP's capped compile and G13's demand bounding; the one conflict, the
usage text, keeps both lines). Gate fixes: a constant assertion and two test files' `expect` allowances.

Milestone 1, Estival lift (all builds through W-BP's scheduler at Below Normal inside the scratch
job-object harness):

1. **G13 proven on the real build.** With this wave's relocation-target seeding, the lift now emits
   216.8 MB of C in 73 chunks (largest 3.18 MB) instead of 983 MB in 712, and 125,749 demand
   instructions, equal to the unique demand addresses. Clean build 200 s, peak 4.9 GB, 24 compilers at
   Below Normal, probe 0.75 ms late on average. The same seeding previously never finished (two runs
   stopped after 20 and 31 minutes).
2. **Structural fix: jump tables were never recognized in production.** The run stopped at a dispatch
   to `0x14200fd99` from the indirect jump at `0x14200fa92` (libc `movsxd`/`add`/`jmp` switch). Two
   causes: production functions were decoded from instruction extents with an empty image, so no table
   could be read; and the bounding `cmp` sat five instructions before the `jmp`, outside the 4-wide
   window. Now each module's virtual image (`loader::formats::virtual_image`) is attached to its
   functions, the bound is searched six instructions back from the table load and refused if the
   selector is written in between, duplicate targets give one case, and a value outside the table
   dispatches rather than falling through. Tests: `translator/tests/jump_tables.rs` (5).
3. **Boundary then:** the run reached `scePthreadCondattrInit` (`libkernel:m5-2bsNfv7s`),
   unimplemented by name.

Milestone 2, the fix loop on Estival (each stop fixed in source, with tests; HLE-only fixes rerun
without rebuilding the game, since the HLE is served by `psxrs-build lift-run`):

| Stop | Cause | Fix |
|---|---|---|
| `scePthreadCondattrInit` unimplemented | missing HLE | `startup_condattr.rs`: init/destroy/setclock |
| `scePthreadMutexLock` returned EINVAL in libc, then a jump into libc `0x53d44` | PS4 libc locks statically initialized mutexes (handle 0 or 1) | `startup_mutex.rs`: static initializers, trylock, destroy, EDEADLK for error-checking relock |
| `lx_unsupported` class 4 at libc `0x53d44` (`mov [rdi+0xe8],cs` in getcontext) | segment reads were traps | `mov r/m, cs/ss/ds/es` stores the host selector (native-backend parity); loads and FS/GS stay traps |
| `sigfillset` unimplemented | missing HLE | `startup_signals.rs`: signal sets and per-thread masks |
| `getpagesize` unimplemented | missing HLE | `startup_process.rs`: page size and yields |
| `mmap` unimplemented | missing HLE | `startup_mmap.rs`: anonymous mmap through the backend map |
| dispatch to `0x14205470a` from `0x1420546db` | switch bounded by a `cmp` on the register its selector was copied from (`mov ecx,esi; cmp esi,16`) | translator and loader bound searches follow the copy (`translator/src/tables.rs`, `loader/src/analysis/table_bounds.rs`); strong instructions 1,613,420 -> 1,619,786 |
| two `mmap` calls returned the same address | the lift runtime mapped every hint-less request at `0x220000000` | `runner_transport_c.rs`: a free pointer over the map area, aligned, past hinted maps |
| host access violation, guest address `0x40`, in libc `0x55880` | **host imports never popped their return address**: `lx_host_import` returned the value but left rsp 8 bytes low, so every import call leaked a stack slot. Instruction traces of libc `0x54360` and `0x53f50` showed rsp 0x50 low after five import calls; `0x53f50` (`add rsp,0x20; pop; pop; pop; ret`) then returned to a wrong address. rbp-framed code hid it, which is how the X4/X5 traces passed | `runner_transport_c.rs`: the import pops the return address and sets rip to it, as the guest's `ret` would |
| `Unimplemented libkernel:f7KBOafysXo` (`sceKernelGetModuleInfoFromAddr`) | libc asks for the module containing an address | `loader::formats::eh_ranges` (unwind header and records), relinker `EhManifest`, `os::ModuleRecord`/`register_modules`, lift-run registers the manifest's modules |
| dispatch to `0x142057272` from `0x1420571e7` (kind 4) | switch whose `cmp`/`lea`/load sit 14 instructions before `jmp r15`; the loader kept only 8 instructions of block history | `loader::constants::JUMP_TABLE_HISTORY` = 16; strong instructions 1,619,786 -> 1,625,043 |
| `_is_signal_return` | missing HLE (libc unwinder) | returns 0: no guest signal trampoline exists (AnyPS5-ps4 `Signals.cpp:663`, PS4Recomp `ps4_kernel_sys.c:269`) |
| `msync` | missing HLE (libc unwinder probes whether an address is mapped) | page-rounded range, EINVAL/ENOMEM, MS_INVALIDATE fails by name (AnyPS5-ps4 `PosixMemory.cpp:327-342`); new `Args::is_mapped` and a runner `QUERY` request over `VirtualQuery` |
| **now:** `guest-fatal libkernel:zE-wXIZjLoM:sceKernelDebugRaiseExceptionOnReleaseMode: guest raised error 0xa0020008` (libc caller `0x1420603d0`) | the guest itself aborts after an unwind walk (getcontext, module info, `_is_signal_return`, `msync`); both raise functions now stop the run naming the guest's code (shadPS4Plus `exception.cpp:151-175`) | under diagnosis: which throw or check reached libc's fatal path, and whether the unwinder failed on a lifted frame |

Regression fixture for the import return (milestone 4): `lx_import_return` lives in the runtime header
and the runner calls it; `translator/tests/import_return_generated_c.rs` (opt-in `PSXRS_LIFT_PROBE`)
lifts `push rbx; sub rsp,0x20; call import x3; add rsp,0x20; pop rbx; ret` and serves the import
through `lx_import_return`: rsp, rip, rbx and rax come back right. Without the pop the same program
ends with rsp `0xf0`, rip `0`, rbx `0`.

G12 on inFAMOUS (milestone 4, not closed): the busy cycle is gone - 70 `__tls_get_addr` calls at
`0x1402189c8`, then main moves on (109 more imports, thread creation). But within 60 s main issues no
further import, CPU is idle, threads 2-3 sit in `scePthreadCondWait`, and no libSceSystemService or
libSceNet call is reached, short of the X5 parity point (seven imports past
`sceSystemServiceParamGetString`). The X5 parity was recorded with the leaking stack, so the next step
is to locate main's wait (instruction trace of its last caller, `0x14002cc8f`).

Regression checks after the import-return fix (milestone 3):

- inFAMOUS (`P:\Games\PS4\RECOMPS`, historical evidence) still runs to the X4 boundary unchanged:
  663 calls, `boundary:main-after-runtime-init:0x63b9c0:callsite=0x93908a`, zero leaks. Strong totals
  45,194 / 2,334,215 and the census (61,651 / 2,525,652) are unchanged by the jump-table work.
- With `PSXRS_X5_CONTINUE=1` inFAMOUS now makes 889 imports and goes idle (0.9 CPU-s in 60 s) with
  threads 2 and 3 in `scePthreadCondWait`; the busy `__tls_get_addr` loop recorded as G12 is no longer
  seen. G12 is re-examined once Estival needs it; the observation is recorded, not a close.
- The relocation-target seeding made inFAMOUS's demand functions decode data as code (`sgdt`, `sysret`,
  `femms`, ...), which failed the build. Demand functions no longer fail the build on an instruction
  they cannot lift: it lowers to the named runtime trap and stops a run only if reached
  (`build/src/lift/translate.rs`). Strong functions still fail the build.
- Opt-in real-dump tests rerun: `PSXRS_L2_CENSUS` census gate (its source paths updated to the
  folders' current locations: Estival folder, inFAMOUS under RECOMPS) passes, GTA 5,240,155 implemented
  and 2,708 named crypto gaps as recorded at W-L2; loader tests with `PSXRS_DUMP_PS4_FOLDER` (inFAMOUS)
  pass. No count moved, so no recorded count changed.

## G12 status

Open at wave start: lift main loops a libc TLS/dlopen cycle (sixteen `__tls_get_addr` at caller
`0x1402189c8` returning the same block, under mutex lock/unlock cycles) while native passes the
region. Suspected DTV-presence handling for dynamic modules. Diagnosis and fix recorded below
when a run reproduces it.

Session 2 measurements (inFAMOUS `P:\Games\PS4\RECOMPS\...\CUSA00223`, lift, `PSXRS_X5_CONTINUE=1
PSXRS_X5_IMPORT_TRACE=1`, capped):

- current `wave-bringup`: 889 imports, then idle for the rest of a 300 s bound (0.9 CPU-s total,
  three processes alive); 70 `__tls_get_addr` at `0x1402189c8` within those 889 (no busy loop);
  last main imports `scePthreadCreate` (`0x14002d706`) and `scePthreadCondInit` (`0x14002cc8f`);
  threads 2-3 in `scePthreadCondWait` (`0x14002cd14`); libraries reached: libkernel 879,
  libSceLibcInternal 9, libSceSysmodule 1 - no libSceSystemService or libSceNet call.
- the same package built and run with the **pre-fix runner** (import return without the pop; a
  scratch binary, source reverted, never committed): identical, 889 imports, same libraries, same
  idle. **The stack fix did not cause the stop.**
- X5's own record matches this state: "Lift run ... timed out after five minutes at the evidenced
  two-waiter/three-thread boundary", and later "a bounded real run emitted the expected next
  `scePthreadCreate` at caller `0x14002d706` ... Main completed one following `scePthreadCondInit` ...
  The run did not reach `sceSystemServiceParamGetString` before the four-minute bound"
  (docs/waves/X5.md). The "seven imports past `sceSystemServiceParamGetString`" parity line in X5.md
  is from a different run; which commit and conditions produced it is the open question.

## Handover (end of session 6, 2026-11-30)

State of `wave-bringup`: commits `63cba4f` (time), `8cf787c` (batch 1), `3a02077` (batch 2),
`cd711ef` (cross-function jumps) and this handover; gate green at each (403 tests at the last).
Session-6 tables and deferred list: "Session 6" above. The wave is **not closed**: Neptunia and
Gravity Rush 2 have not reached the GPU boundary, so no closing section is written yet.

Run results this session: Neptunia 314 -> 351 (time HLE) -> 461 imports (cross-jump split);
Estival 3,234, inFAMOUS 2,990, Peach Beach Splash 449, Burst Re:Newal 439 still stop at
`sceVideoOutOpen` with the new HLE (their builds predate the split; rebuild each once to confirm
the loader change, expected cache-mostly).

Next, in order:

1. **Neptunia's fault in `f_14017ae10`.** A guest store to `0x3a4133018` (inside the reservation,
   never committed) at rip `0x14017af48`. Rebuild with `PSXRS_LIFT_INSTRUCTION_TRACE=14017ae10`
   (one chunk) and read the base register's origin; the shape matches Estival's session-5 null
   allocation (a call that answered success without committing what the guest then writes, or
   an allocation answered by an unimplemented-but-tolerated path). Suspects in order: the
   `sceKernelMapNamedFlexibleMemory(0x3001ffce0, 0x10000, 3)` two calls earlier (check the address
   it wrote back and whether the store lands past it), then a direct-memory map the game computed.
2. **Gravity Rush 2** (CUSA03694; `A0100-V0101` base 17.1 GB, `A0111-V0100` patch 1.6 GB). Two
   pieces, both in `package`, then `lift-run`:
   (a) executable overlay: `package::services::executables::open` takes one source; add an
   overlay that, given a patch package (its `param.sfo` category marks a patch and its version
   is the greater), finds the base beside it by bytes (same title id, application category) and
   merges executables by path, patch winning (the patch carries only `eboot.bin`; `sce_module`
   comes from the base). `build` then takes the patch path.
   (b) `/app0` from packages: `lift_run/app0.rs` serves folders only; the file table holds
   `std::fs::File` (`startup_files.rs`, `startup_file_io.rs`). Make the table entry an enum of
   host file or package file, add a ranged read to `Pkg4` over its 64 KiB PFS blocks
   (`pkg_read.rs` already reads block by block; never read a whole multi-GB file), and resolve
   each path in the patch first, then the base.
3. The deferred list above, by title count: the writable mount (`/data`, `/temp`: eight
   5-title file calls), `munmap` (needs an `Args` unmap), `scePthreadCondTimedwait`,
   `sceKernelGetdirentries`; then whatever the reruns name.
4. New lowerings (`addsubpd`, saturating add/sub, `sfence`, `crc32`): no default test can
   execute them, because executing the emitted C needs the llvm-mingw clang, which the
   default run does not invoke (seconds-fast rule); add them to the opt-in `PSXRS_LIFT_PROBE`
   fixtures next to `conditional_writes.rs`.

Side findings (for G14): thread-key destructors are not called at thread finish (no HLE call
at thread finish on the lift runner); semaphore waiters take tokens as they wake, not strictly
FIFO; `sceKernelConvertUtcToLocaltime` is deferred because shadPS4's `west_sec` mixes units;
PowerShell paths with `[CUSA…]` need `-LiteralPath` (a plain `Get-ChildItem` lists nothing).

## Handover (end of session 5, 2026-11-30)

State of `wave-bringup`: committed through the session-5 checkpoints (`d793333`, `91649f8`,
`a2c7f09` and this handover's commit); gate green at each (fmt, workspace clippy -D warnings,
`cargo test --workspace` 387 passed at the last). Base was `4e45bae`.

**GPU boundary reached (`sceVideoOutOpen`) by four titles**: Estival (3,234 imports), inFAMOUS
(2,988; historical evidence), Peach Beach Splash (449), Burst Re:Newal (439). Estival and inFAMOUS
were rebuilt from clean on the final translator and re-run; Peach Beach Splash and Burst Re:Newal
were built on it. The session-4 brief's item 1 ("Estival's escape") was not an escape: see the
session-5 table.

Next, in order:

1. Neptunia x Senran Kagura (CUSA29604): built (188 chunks), runs 314 imports and stops at
   `gettimeofday` (`n88vx3C5nW8`, libkernel; also exported from libScePosix). Implement it over the
   host clock with `tz` (minutes west, DST flag) from the host timezone (shadPS4Plus
   `kernel/time.cpp:394-430`), then continue the fix loop. `nanosleep` (`yS8U2TGCe1A`) is imported
   next to it and has no `sce` counterpart registered yet.
2. Gravity Rush 2: two packages (`A0100-V0101` base, `A0111-V0100` patch). Needs (a) `/app0`
   served from a package: the file table holds `std::fs::File` today (`startup_files.rs`,
   `startup_file_io.rs`); `package::services::Pkg4::read` returns whole files, so add a ranged
   read over the 64 KiB PFS blocks (`pkg_read.rs` already reads block by block) and make the file
   table's entry an enum of host file or package file; (b) the patch-over-base overlay (the run
   source is the root with the greatest `param.sfo` version; the patch alone is not the game).
3. The X5 slice's remaining line (docs/01 §2: "to `sceVideoOutOpen` and the first flip"): the
   VideoOut family is the next lead decision (it belongs to the GPU waves, X6).

Side findings this session (new rows for G14 or the issue list):

- `DONE`'s `source`/`kind` can be stale: a dispatch that halts deeper than the last recorded
  one (Peach Beach Splash's memcpy switch) leaves the earlier source; `PSXRS_LIFT_DISPATCH_TRACE`
  shows the real one. And `lx_trace_dispatch` itself faults when `gpr[6]`/`gpr[3]+0x40` point at
  uncommitted guest memory (it reads them with `lx_load`, whose range check passes).
- A class-5 halt (guest access outside guest memory) records the address but not the
  instruction; finding it took a disassembly search. Recording the host return address in
  `lx_range` (symbolized to `f_<start>`) would name the guest function.
- `gettimeofday` (`n88vx3C5nW8`, libScePosix and libkernel) is imported by inFAMOUS but not called
  before the boundary; it needs the host timezone for `tz`. The DiscMap calls the references
  disagree on (`fJgP+wqifno`, `fl1eoDnwQ4s`) stay unimplemented by name.
- The lift build's progress shows the transport, runner and dispatcher paths are untested by
  execution in `cargo test` (text assertions only); `PSXRS_LIFT_PROBE` fixtures exist for the
  translator but not for the runner C.

Session-4 side findings (G14, still open): the lift runner's `WRITE`/`READ` requests do not
bound-check the guest address; user name "Player" vs "PS4User". Session-3 ones (G14): (1)
`sceSystemServiceParamGetInt` answers only ids 1 and 400; (2) the native backend registers
neither the module table nor process parameters nor flexible memory; (3) condition, condattr,
rwlock and thread-attribute handles are host addresses; (4) flexible memory is never released;
(5) a detached thread that returns keeps its attribute record.

Diagnosis toolkit (scratch scripts, nothing committed): wrap a module image range as an ELF for
`llvm-objdump` (segments from `modules/NNNN.image`: count at +24, then per segment address, size,
file size, ..., range count at +28, data, 16-byte ranges); search all loaded module bytes for a
value (the same reader); disassemble a whole module's text and grep its RIP-relative references;
`PSXRS_LIFT_DISPATCH_TRACE=<hex>` prints registers at a dispatch to that address (and the true
source); `PSXRS_LIFT_INSTRUCTION_TRACE=<hex>` at build time traces the function starting there;
an idle run is diagnosed by sampling `lift-image` CPU and listing `lift import start` lines with
no completion.

How to work (the commands are):

- build: `psxrs-build build <source> --backend lift --outdir target\bringup-lift-<title>` (it lowers
  itself to Below Normal and confines its compilers; wrap it in a memory-capped job if running beside
  other work);
- run: `set PSXRS_X5_CONTINUE=1 & set PSXRS_X5_IMPORT_TRACE=1 & psxrs-build lift-run
  target\bringup-lift-<title>` with a time bound; the last `lift import` line names the stop;
- HLE-only fixes need no game rebuild: rebuild `psxrs-build` and rerun (`lift-run` serves the HLE);
  translator, loader or runtime-header changes need a rebuild (cache keeps unaffected chunks);
- a runner-only change (`build/src/lift/runner*_c.rs`) needs a rebuild that relinks (about 20 s);
- names of NIDs: `D:\Projects\rps5e\crates\ps5nid\data\merged_exports.tsv`; references:
  shadPS4Plus, AnyPS5-ps4, PS4Recomp under `D:\Projects`.

Other open items: absolute 8-byte jump tables (file bytes are pre-relocation; none has stopped a
title yet), the Web lane's version of the segment-selector reader (`lx_segment_selector` uses x86
inline assembly).

## Provenance for new functions

Every newly implemented behavior carries `console-sourced` or `reference-matched` with the
reference path/line in the table added by the implementing commit.

| Function(s) | NID(s) | Tag | Reference |
|---|---|---|---|
| `scePthreadCondattrInit/Destroy/Setclock` | `m5-2bsNfv7s`, `waPcxYiR3WA`, `c-bxj027czs` | reference-matched | shadPS4Plus `src/core/libraries/kernel/threads/condvar.cpp:19-22,282-318` |
| `scePthreadMutexLock/Trylock/Unlock/Destroy` static initializers (0, 1, 2), EDEADLK/EBUSY | `9UK1vLZQft4`, `upoVrzMHFeE`, `tn3VlD0hG60`, `2Of0f+3mhhE` | reference-matched | shadPS4Plus `threads/mutex.cpp:17-35,82-116,248-306` |
| `sigemptyset/fillset/addset/delset/ismember`, `sigprocmask`, `_sigprocmask`, `pthread_sigmask` | `+F7C-hdk7+E`, `VkTAsrZDcJ0`, `JUimFtKe0Kc`, `Nd-u09VFSCA`, `JnNl8Xr-z4Y`, `aPcyptbOiZs`, `6xVpy0Fdq+I`, `JZKw5+Wrnaw` | reference-matched | PS4Recomp `pkg/runtime/kernel/threading/ps4_signals.c:138-149,568-603,662-690`, `ps4_threading.h:69` |
| `getpagesize`, `sched_yield`, `scePthreadYield` | `k+AXqu2-eBc`, `6XG4B33N09g`, `T72hz6ffq08` | reference-matched | shadPS4Plus `kernel.cpp:222-224,283`, `threads/pthread.cpp:330-337,683-688` |
| `mmap` (anonymous; file-backed refused by name) | `BPE9s9vQQXo` | reference-matched | shadPS4Plus `memory.cpp:642-680,814` |
| `sceKernelGetModuleInfoFromAddr` | `f7KBOafysXo` | reference-matched | shadPS4Plus `kernel/process.cpp:125-144`, `core/module.h:14-52`, `core/module.cpp:130-140,377-380,462-480`, `core/linker.cpp:204-212` |
| `_is_signal_return` | `crb5j7mkk1c` | reference-matched | AnyPS5-ps4 `libkernel/System/src/Signals.cpp:663-666`, PS4Recomp `ps4_kernel_sys.c:269-272` |
| `msync` | `tZY4+SZNFhA` | reference-matched | AnyPS5-ps4 `libkernel/DirectMemory/PosixMemory.cpp:327-342` |
| `sceKernelDebugRaiseException`, `...OnReleaseMode` | `OMDRKKAZ8I4`, `zE-wXIZjLoM` | reference-matched | shadPS4Plus `kernel/threads/exception.cpp:151-175` |
| `mov r/m, cs/ss/ds/es` | (instruction) | native parity | the host process's selector, the value the native backend reads executing the same instruction |
| module initializers at `DT_INIT = 0` | (loader) | reference-matched | FreeBSD rtld `digest_dynamic` (`obj->init = relocbase + d_ptr`), shadPS4Plus `src/core/module.cpp:96-100` |
| `sceKernelGetProcParam` | `959qrazPIrg` | reference-matched | shadPS4Plus `kernel/process.cpp:34-37`, AnyPS5-ps4 `System/src/Process.cpp:442-444` |
| `_sceKernelRtldSetApplicationHeapAPI` | `p5EcQeEeJAE` | reference-matched | AnyPS5-ps4 `System/src/Rtld.cpp:29,87-97,131-133`; shadPS4Plus `core/linker.h:56-70` |
| mutex objects in guest memory (`m_flags` at +0x20) | `cmo1RIYva9o`, static initializers | reference-matched | shadPS4Plus `threads/pthread.h:27-58` (field order); libc's own `or [m+0x20],0x100` |
| `scePthreadAttrGet`, `scePthreadAttrGetaffinity` (unset = all ones) | `x1X76arYMxU`, `8+s5BzZjxSg` | reference-matched | AnyPS5-ps4 `Pthread/src/Attr.cpp:89-111`; shadPS4Plus `threads/pthread_attr.cpp:213-246`; PS4Recomp `ps4_pthread_attr.c:42-50` |
| `libSceLibcInternal` -> bundled `libc` binding | (177 slots) | reference-matched | PS4Recomp `pkg/emitter/asm_emitter.go:936` |
| `sceKernelMapNamedFlexibleMemory`, `sceKernelMapFlexibleMemory`, `sceKernelAvailableFlexibleMemorySize` | `mL8NDH86iQI`, `IWIBBdTHit4`, `aNz11fnnzi4` | reference-matched | shadPS4Plus `kernel/memory.cpp:260-291`, `memory.h:15`, `core/memory.cpp:52,357-364,475` |
| `sceSystemServiceGetDisplaySafeAreaInfo` | `1n37q1Bvc5Y` | reference-matched | shadPS4Plus `systemservice.cpp:1724-1732`; AnyPS5-ps4 `libSceSystemService/Export.cpp:256-263`; PS4Recomp `ps4_system_service.c:119-126` |
| `SETcc` / `CMOVcc` unconditional destination write | (instruction) | architectural | Intel SDM Vol. 2 SETcc, CMOVcc |
| `sceKernelOpen`, `sceKernelClose` | `1G3lF1Gg1k8`, `UK2Tl2DWUns` | reference-matched | shadPS4Plus `kernel/file_system.cpp:75-248,251-284`, `file_system.h:53-66`, `kernel.cpp:93-95` |
| `sceKernelRead`, `sceKernelPread`, `sceKernelLseek`, `sceKernelFstat`, `sceKernelStat` | `Cg4srZ6TKbU`, `+r3rMFwItV4`, `oib76F-12fk`, `kBwCPsYX-m4`, `eV9wAD2riIA` | reference-matched | shadPS4Plus `kernel/file_system.cpp:415-524,611-745,885-903`, `file_system.h:22-42` |
| `sceSysmoduleLoadModule`/`UnloadModule` module table | `g8cM39EUZ6o`, `eR2bZFAAU0Q` | reference-matched | shadPS4Plus `system/sysmodule.h:15-169` (`data/ps4_sysmodules.tsv`) |
| `sceUserServiceGetUserColor`, `sceUserServiceGetUserName` | `lUoqwTQu4Go`, `1xxcMiGu2fo` | reference-matched | AnyPS5-ps4 `libSceUserService/Export.cpp:128-141,213-219`, `UserService.hpp:23-26`; shadPS4Plus `userservice.cpp:1044-1053` |
| `sceKernelAllocateDirectMemory` argument checks, alignment 0, end clamp, EAGAIN | `rTXw65xmLIA` | reference-matched | shadPS4Plus `kernel/memory.cpp:26-71`, `core/memory.cpp:188-225`, `common/alignment.h:12-16`, `orbis_error.h:44`; AnyPS5-ps4 `DirectMemory/Export.cpp:208-214`, `MemoryPool.cpp:25-45,60-85` |
| jump-table bound on either branch edge, 64-bit `cmp` immediates | (analysis) | architectural | Intel SDM Vol. 2 `CMP` (imm8/imm32 sign-extended to 64 bits), `Jcc` |
| `sceDiscMapIsRequestOnHDD`, `ioKMruft1ek` (NO_BITMAP_INFO) | `lbQKqsERhtE`, `ioKMruft1ek` | reference-matched | shadPS4Plus `libraries/disc_map/disc_map.cpp`, `disc_map_codes.h:6`; AnyPS5-ps4 `libSceDiscMap/Export.cpp` |
| `libScePosix` pthread/clock aliases (errno forms) | `7H0iTOciTLo`, `2Z+PpY6CaJg`, `K-jXhbt2gn4`, `ttHNfU+qDBU`, `ltCfaGr2JGE`, `dQHWEsJtoE4`, `HF7lK46xzjY`, `mDmgMOGVUqg`, `wtkt-teR1so`, `E+tyo3lp5Lw`, `Jmi+9w9u0E4`, `h9CcP3J0oVM`, `EotR8a3ASf4`, `lLMT9vJAck0` | reference-matched | shadPS4Plus `kernel/threads/mutex.cpp:427-446`, `time.cpp:117-121,288-291,540-541` (one function per NID for both libraries; `ErrnoToSceKernelError`); names in rps5e `merged_exports.tsv` |
| `sceLibcHeapGetTraceInfo` | `NWtTN10cJzE` | reference-matched | shadPS4Plus `kernel/kernel.cpp:146-161,285-286`; PS4Recomp `ps4_kernel_sys.c:626-650`; AnyPS5-ps4 `libSceLibcInternal/Export.cpp:116-118` |
| `sceKernelIsNeoMode` (base PS4) | `WslcK1FQcGI` | reference-matched | shadPS4Plus `kernel/process.cpp:19-22`, `common/config.cpp:133`; PS4Recomp `ps4_kernel_sys.c:31-42` |
| `_sceKernelSetThreadDtors` (called on thread finish), `_sceKernelSetThreadAtexitCount`, `_sceKernelSetThreadAtexitReport` | `rNhWz+lvOMU`, `pB-yGZ2nQ9o`, `WhCc1w3EhSI` | reference-matched | AnyPS5-ps4 `System/src/Rtld.cpp:115-125,143-153`, `Pthread/src/Thread.cpp:56-59,556-589`; shadPS4Plus `threads/pthread.cpp:27-32`; PS4Recomp `ps4_kernel_sys.c:231-244` |
| `sceKernelGetSanitizerMallocReplaceExternal`, `...NewReplaceExternal` (null) | `py6L8jiVAN8`, `bnZxYgAFeA0` | reference-matched | PS4Recomp `ps4_kernel_sys.c:274-282`; AnyPS5-ps4 `System/src/Sanitizer.cpp:13-21` |
| `sceKernelWrite`, `_write`, `write` (fds 1-2 to host stderr, else EBADF) | `4wSze92BhLI`, `FxVZqBAA7ks`, `FN4gaPmuFV8` | reference-matched | shadPS4Plus `kernel/file_system.cpp:287-322` |
| static condition initializer (handle 0) created on first use | `WKAXJ4XBPQ4`, `kDh-NfxgMtE`, `JGgj7Uvrl+A` (+ POSIX aliases) | reference-matched | shadPS4Plus `kernel/threads/condvar.cpp` (`CHECK_AND_INIT_COND`, `init_static`) |
| POSIX aliases under both `libkernel` and `libScePosix`; cond/rwlock names | `mkx2fVhNMsg`, `Op8TBGY5KHg`, `EgmLo6EWgso`, `iGjsr1WAtI0`, `sIlRvQqsN2Y` | reference-matched | shadPS4Plus `kernel/threads/*.cpp` (each POSIX NID registered for both libraries) |
| `PT_SCE_RELRO` mapped like `PT_LOAD` | (loader) | reference-matched | shadPS4Plus `core/loader/elf.h:278`, `core/module.cpp:33,148-149` |
| `addsubpd`, `paddsb/w`, `psubsb/w`, `sfence`, `crc32`; unpack lane widths; switch count from the branch condition | (instructions) | architectural | Intel SDM Vol. 2 (ADDSUBPD, PADDSB/PADDSW, PSUBSB/PSUBSW, SFENCE, CRC32, PUNPCKLQDQ, UNPCKLPD, Jcc) |
| `gettimeofday`, `sceKernelGettimeofday`, `sceKernelGettimezone` (host time; host zone as the Windows CRT `_tzset` derives it from `GetTimeZoneInformation`) | `n88vx3C5nW8`, `ejekcaNQNq0`, `kOcnerypnQA` | reference-matched | shadPS4Plus `kernel/time.cpp:394-453,544-545,562-563`, `time.h:20-28`; UCRT `tzset_from_system_nolock` |
| `nanosleep`, `usleep`, `sceKernelNanosleep`, `sceKernelUsleep`, `sceKernelSleep` | `yS8U2TGCe1A`, `QcteRwbsnV0`, `QvsZxomvUHs`, `1jfXLRVzisc`, `-ZR+hG7aDHw` | reference-matched | shadPS4Plus `kernel/time.cpp:54-115,534-559` |
| thread-specific keys (256, seqno), sce and POSIX names | `geDaqgH9lTg`, `PrdHuuDekhY`, `+BzXYkqYeLE`, `eoht7mQOCmo`, `mqULNdimTn0`, `6BpEZuDT7YI`, `WrOLvHU0yQM`, `0-KXaS70xy4` | reference-matched | shadPS4Plus `kernel/threads/pthread_spec.cpp:11-162` |
| attribute getters, setschedpolicy, setaffinity; live priority/affinity; thread id | `JaRMy+QcpeU`, `-fA+7ZlGDQs`, `FXPWHNk8Of0`, `4+h9EzwKF4I`, `3qxgM4ezETA`, `1tKyG7RlMJo`, `W0Hpm2X0uPE`, `rcrVFJsQWRY`, `bt3CTBKmGyI`, `EI-5-jlq2dE` | reference-matched | shadPS4Plus `threads/pthread_attr.cpp:20-27,48-133,248-349`, `threads/pthread.cpp:310-312,471-498,582-691` |
| process time/counter/frequency, ReadTsc, getpid, sanitizer query, `_exit`, `__stack_chk_fail` | `4J2sUJmuHZQ`, `fgxnMeTNUtY`, `BNowx2l588E`, `-2IRUCO--PM`, `HoLVWNanBBc`, `jh+8XiK4LeE`, `6Z83sYWFlA8`, `Ou3iL1abvng` | reference-matched | shadPS4Plus `kernel/time.cpp:37-52`, `memory.cpp:383-386`, `threads/pthread.cpp:339-341`, `kernel.cpp:79-81`, `process.cpp:220` |
| libSceRtc ticks, date-time conversions, additions, resolution | `18B2NS1y9UU`, `zO9UL3qIINQ`, `ZPD1YOKI+Kw`, `8w-H19ip48I`, `ueega6v3GUw`, `07O525HgICs`, `mn-tf4QiFzk`, `MDc5cd8HfCA`, `NR1J0N7L2xY`, `jMNwqYr4R-k` | reference-matched | shadPS4Plus `rtc/rtc.cpp:16-60,429-523,600-639,933-1133`, `rtc.h:27-43`, `rtc_error.h` |
| `sceSysmoduleIsLoaded` (from recorded loads) | `fMP5NHUOaMk` | reference-matched | shadPS4Plus `system/sysmodule.cpp:69-76`, `system_error.h:6-7` |
| SystemService GetStatus/ReceiveEvent/HideSplashScreen; UserService GetEvent/Terminate | `rPo6tV8D9bM`, `656LMQSrg6U`, `Vo5V8KAwCmk`, `yH17Q6NWtVg`, `bwFjS+bX9mA` | reference-matched | AnyPS5-ps4 `SceTypes.hpp:2073-2079`, `tests/GuestSystemService.cpp:157-178`, `libSceUserService/Export.cpp:72-90,179-184`; shadPS4Plus `systemservice.cpp:1774-1805`, `userservice.cpp:108-121` |
| AppContent Initialize, GetAddcontInfoList (no add-ons) | `R9lA82OraNs`, `xnd8BJzAxmk` | reference-matched | AnyPS5-ps4 `libSceAppContent/Export.cpp:16-18,98-104,151-163`; shadPS4Plus `app_content.cpp:225-294` |
| event flags | `BpFoboUJoZU`, `IOnSvHzqu6A`, `7uhBFWRAS60`, `8mql9OcQnd4`, `PZku4ZrXJqg`, `JTvBflhYazQ`, `9lvj5DjHZiA` | reference-matched | shadPS4Plus `kernel/threads/event_flag.cpp:13-330` |
| semaphores | `188x57JYp0g`, `4czppHBiriw`, `R1Jvn8bSCW8`, `Zxa0VhQVTsk`, `12wOHk8ywb0` | reference-matched | shadPS4Plus `kernel/threads/semaphore.cpp:22-90,192-260` |
| event queues, user events, event readers | `D0OdFMjp46I`, `jpFjmgAC5AE`, `fzyMKs9kim0`, `4R6-OvI2cEA`, `WDszmSbWuDk`, `F6e0kwo4cnk`, `LJDwdSNTnDg`, `mJ7aghmgvfc`, `23CPPI1tyBY`, `vz+pg2zdopI` | reference-matched | shadPS4Plus `kernel/equeue.cpp:100-187,245-504`, `equeue.h` |
| a direct jump into another function's body splits it | (analysis) | architectural | a lifted function is entered only at its start; Intel SDM Vol. 2 `JMP`, `Jcc` |
| a vector store's width is its source register's; `maskmovdqu`; `rdtscp` | (instructions) | architectural | Intel SDM Vol. 2 (VMOVUPS/VMOVAPS/VMOVDQA/VMOVDQU/VMOVNTPS/VMOVNTDQ store forms, MASKMOVDQU, RDTSCP); `rdtscp`'s values are the host's, as the native backend reads them |
| `sceNpTrophyCreateHandle/DestroyHandle/AbortHandle/CreateContext/DestroyContext` | `q7U6tEAQf7c`, `GNcF4oidY0Y`, `aTnHs7W-9Uk`, `XbkjbobZlCY`, `E1Wrwd07Lr8` | reference-matched | shadPS4Plus `libraries/np/np_trophy.cpp:21-36,97-100,152-234`, `np_trophy.h:28-34`, `np_trophy_error.h`; AnyPS5-ps4 `libSceNpTrophy/Export.cpp:107-116,135-163` |
| `sceNpTrophyRegisterContext/GetTrophyUnlockState/UnlockTrophy/GetGameIcon/GetGroupIcon/GetTrophyIcon` | `TJCAxto9SEU`, `LHuSmO3SLd8`, `28xmRUFao68`, `HLwz1fRIycA`, `w4uMPmErD4I`, `eBL+l6HG9xk` | reference-matched | AnyPS5-ps4 `libSceNpTrophy/Export.cpp:33,38-40,107-131,165-248` (unlock state kept for the run only: no writable mount yet) |
| `scePthreadCondTimedwait` | `BmMjYxmew1w` | reference-matched | shadPS4Plus `kernel/threads/condvar.cpp:173-178,367-368` |
| `sceKernelSetGPO`, `sceKernelGetGPI` (retail: 0) | `ca7v6Cxulzs`, `4oXYe9Xmk0Q` | reference-matched | shadPS4Plus `kernel/kernel.cpp:226-236`; PS4Recomp `ps4_kernel_sys.c:92-96,179-183` |
| `sceAppContentAppParamGetInt` | `99b82IKXpH4` | reference-matched | shadPS4Plus `app_content/app_content.cpp:128-155`, `app_content.h:20-21`, `core/file_format/psf.h:38-40`; AnyPS5-ps4 `libSceAppContent/Export.cpp:23,106-119` |
| `sceNpSetContentRestriction` | `A2CQ3kgSopQ` | reference-matched | AnyPS5-ps4 `libSceNpManager/Export.cpp:12,17,875-889` |
| `sceSaveDataInitialize2`, `sceSaveDataInitialize3` | `l1NmDeDpNGU`, `TywrFKCoLGY` | reference-matched | shadPS4Plus `save_data/savedata.cpp:1187-1203,1808-1810` |
| trophy entries of a package (`0x1400 + NN`) | (format) | reference-matched | shadPS4Plus `core/file_format/pkg_type.cpp:210-309` |
| trophy package directory | (format) | reference-matched | AnyPS5-ps4 `libSceNpTrophy/Export.cpp:34-36,71-86`; checked on Neptunia's `trophy00.trp` (opt-in `PSXRS_DUMP_PS4_TRP`) |
| thread-specific destructors at thread finish | (runtime call `thread_specific_next`) | reference-matched | shadPS4Plus `kernel/threads/pthread_spec.cpp:12,44-91`; AnyPS5-ps4 `Pthread/src/Thread.cpp:556-577` |
| patch over application (`param.sfo` CATEGORY `gp`/`gd`), entry flag `0x80000000` = encrypted | (format) | reference-matched | shadPS4Plus `qt_gui/pkg_viewer.cpp:141`; pkg-to-anyps5 `src/fih.rs:15,74-75`; read from Gravity Rush 2's two packages |
| `playgo-chunk.dat` reader | (format) | reference-matched | shadPS4Plus `core/file_format/playgo_chunk.h:11-90`, `playgo_chunk.cpp:16-63`; checked on the four DUMPS folder titles' files (opt-in `PSXRS_DUMP_PS4_PLAYGO`) |
| `scePlayGoInitialize/Terminate/Open/Close/GetChunkId/GetLocus/GetProgress/GetEta/GetToDoList/SetToDoList/Prefetch/GetInstallSpeed/SetInstallSpeed/GetLanguageMask/SetLanguageMask` | `ts6GlZOKRrE`, `MPe0EeBGM-E`, `M1Gma1ocrGE`, `Uco1I0dlDi8`, `73fF1MFU8hA`, `uWIYLFkkwqk`, `-RJWNMK3fC8`, `v6EZ-YWRdMs`, `Nn7zKwnA5q0`, `gUPGiOQ1tmQ`, `-Q1-u1a7p0g`, `rvBSfTimejE`, `4AAcTU9R3XM`, `3OMbYZBaa50`, `LosLlHOpNqQ` | reference-matched | shadPS4Plus `libraries/playgo/playgo.cpp:28-405`, `playgo_types.h:13-63`; names byte-equal in rps5e `merged_exports.tsv:1455-1469` |
