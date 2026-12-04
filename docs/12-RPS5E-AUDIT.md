# 12 — rps5e audit: what to change in psxrs for 60 fps and for GTA VI

Audit of the reference project rps5e (`D:\Projects\rps5e`, github keklick1337/rps5e, at
`22e26be` "Grand Theft Auto VI reaches its world") against psxrs main at `34cc6e1`, 2026-12-04.
Read only: nothing was built or run, and no game or GPU work was done. §7 adds KytyPS5, at the
coordinator's request. Cites `R/…` point into the
rps5e clone, and bare paths point into psxrs. rps5e is **GPL-2.0-only** (`R/LICENSE`, GPL v2 June
1991; `R/Cargo.toml:21` `license = "GPL-2.0-only"`; `R/AGENTS.md` §1 says every file carries an SPDX
header). psxrs is MIT, so this document records behaviour and facts only. Nothing in it is code
to transcribe (docs/02 §2.8).

Tags: **[V]** read in source, **[M]** a measured number from either project's own records,
**[I]** inferred and not shown. Effort: S ≤ half a day, M 1–2 days, L 3–5 days, for one agent.

## 1. Summary

rps5e runs guest x86-64 natively in one process. An import costs about 40–75 ns
(`R/AGENTS.md:73`), and the GPU command stream runs on its own host thread, so a guest's submit
only enqueues and returns (`R/crates/ps5hle/src/agc/pm4/queue.rs:5-17`,
`R/crates/ps5hle/src/agc/driver.rs:131-139`). It tracks CPU writes with page protection and a
fault handler (push model), so a cache check reads a dirty mark rather than making a system call
(`R/crates/ps5gpu/src/memory/mod.rs:5-21`). Its HLE and the GPU read guest memory through
pointers into one shared backing.

psxrs differs in three places that dominate our measured frames:
1. **Submits are synchronous** on the game's thread (`crates/os/src/gnm_submit.rs:1-8`). In
   Neptunia, 28 of 44 ms per frame are inside `sceGnmSubmitCommandBuffers`.
2. **Every watched use pays a cross-process `NtGetWriteWatch`** (1.89 µs; 5.4 ms per Neptunia
   frame).
3. **Every guest read is a `ReadProcessMemory`** (`crates/build/src/services/platform/guest_process.rs:1-6`).

The largest gain we can argue from our own numbers is to move the command stream onto a host GPU
thread, with one frame in flight. That takes Neptunia's game thread from about 44 ms to about
16 ms, so the frame becomes bound by the GPU thread's about 28 ms instead (≈35 fps before any
other cut). It also gives Tetris the slack to absorb its heavier fifth frame: its real per-frame
work is about 13.4 ms, under 16.67 ms. The next two gains are push-model write tracking and a
shared guest-memory section, which cut that GPU thread's reads phase. Shared memory is also the
memory model GTA VI needs: AMPR file reads and 13.8 GiB of title memory.

On shaders, rps5e gives semantics for the G42 opcodes, but it has no PS4/GCN path at all. Its
HLE covers what GTA VI needed to reach its world, and it reached it with two binary game patches
that our rules forbid.

## 2. Ranked findings

Ranked by value toward the goals: Neptunia and Tetris at 60 fps first, then GTA VI. "Bound" is
an upper bound argued from our measured split (docs/05 allocation row, HARNESS-LANE.md "S1",
X9-PREPARE.md "Granted runs", X9-PRESENT.md "S8c"). It is not a promised gain.

| # | Finding | psxrs now | Bound on our goals | Effort | GPU run |
|---|---|---|---|---|---|
| F1 | **Asynchronous command processing**: submit enqueues and returns; a host GPU thread runs the PM4; the guest blocks only at a frame boundary with 1 frame in flight | synchronous inside the import | Neptunia: thread 1 −~28 ms → frame ≈ max(16, 28) ms ≈ 35 fps alone. Tetris: p95 18.0 → ≤16.7 ms (work 13.4 ms per frame plus queued slack) | L | yes: device suite + A/B both titles |
| F2 | **Push-model write tracking**: protect clean pages, mark dirty in a fault handler, answer a look from a shared bitmap | per-use cross-process `NtGetWriteWatch`, 1.89 µs | Neptunia looks 5.36 → ≈0.3 ms (≤5 ms); Tetris texture looks likewise. The new cost is first-write faults (to be measured, P1) | L (+S bench) | yes: device suite, watch-check A/B |
| F3 | **Guest memory as a shared section** mapped in the player: reads become copies (or borrows), and the host can do atomic operations | private `VirtualAlloc` + `ReadProcessMemory` | Neptunia buffer 1.73 + descriptors 0.96 + texture bytes ≈1.3 ms + program/index compares → ≤ ~4 ms. Required for GTA VI AMPR. Enables F6 and later direct GPU reads (rps5e +27% GTA V) | L | yes: both titles A/B |
| F4 | **Split the interpreter from the recorder** (two host threads, bounded FIFO) | one thread does reads and recording | after F1: the command thread's ≈28 ms split into ≈ reads/prep and record/batch halves; rps5e +10–20% | M–L | yes |
| F5 | **Per-draw specialization memo + push descriptors**: a prepared stage is reused while only addresses change, and descriptors are pushed rather than pooled | vertex stage rebuilt per draw (165 µs/draw Tetris); per-draw arena sets | Tetris vertex stage ≤4.29 ms; Neptunia set-ups 1.6 + pool takes 0.8 ms | M | yes: Tetris A/B |
| F6 | **One source of truth per mutex**, with the blocking path in the runner (`WaitOnAddress`), and condition variables beside it | two truths (image word / host `MutexObject`) with a hand-back protocol | removes S7a's hand-back protocol, the prime G44 suspect, and the remaining contended host calls on Neptunia | M | one long Neptunia run |
| F7 | **Yield and short sleeps answered in the image** (`yield_now`; sleeps <50 µs only yield) | every `scePthreadYield` is a round trip | thread 104: 46,400 imports/frame off the transport. CPU relief, not thread 1's path; fps effect unknown | S | no (folds into the next A/B) |
| F8 | **G42 shader semantics**: `s_brev_b32`, `v_mad_u64_u32` clamp, `v_cvt_flr_i32_f32` NaN, V#-format untyped loads | 21 Neptunia programs refused | stop risk on longer play (C4), not fps | M | device op tests |
| F9 | **Shader work at create time + persistent per-title module list** | modules at first draw | stutter; GTA VI's 30 s hang watchdog without a game patch | M | one run |
| F10 | **GTA VI HLE set** (AMM/AMPR record sizes, 13,824 MiB memory model, PRT, `sceAgcAcquireMemSetEngine`, compute queues, PSML, Ajm) | W-MEM5/W-AMPR closed "not needed"; 461 pairs missing at last count | gates GTA VI past its first stops | L per library group | yes, after the titles |
| F11 | **Present off the critical path**: GPU-side timeline wait, newest-due frame, render thread | S8b parked; flips 2.8 ms on Tetris's submit thread | ≤2.8 ms on Tetris (folds into F1) | M | yes |
| F12 | **Short spin on GPU completion before blocking** | fence wait | ≤ wake latency per wait (Neptunia batch 3.8 ms holds the waits); rps5e +5.2% | S | yes: A/B |

## 3. Findings in detail

### F1 — Asynchronous command processing (GPU thread)

| | |
|---|---|
| rps5e | One host thread `gpu-cmd` serves 1 graphics and 56 compute queues round-robin. A head whose wait is unmet is put back as blocked and retried (`R/crates/ps5hle/src/agc/pm4/queue.rs:5-11, 383-466`). `sceAgcDriverSubmitDcb` only enqueues and returns OK (`R/crates/ps5hle/src/agc/driver.rs:131-139`, `queue.rs:251-261`). The guest blocks only at `sceAgcSuspendPoint` while more than one frame boundary is queued ahead of the GPU thread (`queue.rs:12-17, 281-332`; `PS5_AGC_SUSPEND_POINTS_IN_FLIGHT=0` makes it synchronous). `WAIT_REG_MEM` suspends the queue on the GPU thread, not the guest (`R/.../pm4/interp.rs:1735-1780`). Interrupts are delivered from a completion thread (`interp.rs:1306-1356`, `R/crates/ps5gpu/src/scheduler.rs:5-18`) [V] |
| psxrs | `sceGnmSubmitCommandBuffers` "executes them before the call returns" (`crates/os/src/gnm_submit.rs:1-8`). PS5: `crates/os/src/ps5_agc/submit.rs:89` → `crates/gpu/src/services/gfx10.rs`. Path: `crates/gpu/src/services/host.rs:155` → `submission.rs:95` `run_buffers`. No doc in docs/09, docs/11 or the wave docs considers a command thread (searched) [V] |
| Gap | Run a submitted buffer on a host GPU thread, in submission order per queue. Copy the buffer descriptors (address, size) at submit. Do not copy the command words: the console GPU reads them later too. Labels, EOP writes and interrupts are delivered from that thread as P05 already orders them. Back-pressure is at the frame boundary (PS4: submit-and-flip / `sceGnmSubmitDone`; PS5: `SuspendPoint`), one frame in flight. A `WAIT_REG_MEM` blocks the command thread, never the guest |
| Effect | **Neptunia** (2026-12-04): thread 1 ≈44 ms = submit ≈28 + game ≈10 + transport ≈3 + flip/other. Moving submit off thread 1 leaves it ≈16 ms; the frame becomes bound by the command thread's ≈28 ms, so ≈35 fps from ≈22, before F2–F5. **Tetris**: thread 4 is 98.9% `SubmitDcb` (X9-PRESENT S8c). Its work is building 5.1 + device 5.5 + flips 2.8 = 13.4 ms; the 2.54 ms safe-buffer wait is pacing, not work. With one frame queued, the heavier fifth frame (+1.4 ms) is absorbed by about 3 ms of slack, so p95 18.0 → ≤16.7 ms [I, from those numbers] |
| Correctness | Console-faithful: the console GPU also reads memory after the submit returns, and titles order their CPU reuse through labels and events. Our per-use reads and watch checks are unchanged; they just run on another thread. The risks are the guest-visible points: EOP labels, interrupts, flip status, `sceGnmSubmitDone`. They must keep packet order, which P05's deferred EOP model already does |
| Effort | L. Validation needs a GPU: device suite (300 scenes byte-equal), then a Neptunia and a Tetris A/B |
| Files | `crates/os/src/gnm_submit.rs`, `gnm_events.rs`; `crates/os/src/ps5_agc/submit.rs`; `crates/gpu/src/services/{host,submission,completion,gfx10}.rs`, `executor/*`; new `gpu/src/services/command_thread.rs` |

### F2 — Push-model write tracking

| | |
|---|---|
| rps5e | Clean pages in a GPU cache are made read-only, and pages the GPU owns are made inaccessible. A CPU write faults into `handle_fault`, which marks the page CPU-dirty, and the next use uploads again (`R/crates/ps5gpu/src/memory/mod.rs:5-21, 1365-1378`, `memory/guard.rs:5-24`, `memory/region.rs:5-26`). 4 KiB pages in 4 MiB blocks (`mod.rs:39-46`). The emulator's own small writes premark the page instead of faulting (`mod.rs:335-361`; GTA V faults 1550 → 320 per frame, +2.5%, `R/CHANGELOG.md:99`) [M]. Windows: `VirtualProtect` + a vectored handler, with no `GetWriteWatch` (`guard.rs:200-201`, `R/crates/ps5cpu/src/win.rs:61`). One protect run costs about 7 µs on Linux (`guard.rs:170-172`) [M] |
| psxrs | The runner reserves guest memory with `MEM_WRITE_WATCH` (`crates/build/src/lift/runner_image_c.rs:3`). A look is a destructive cross-process `NtGetWriteWatch` under the tracker mutex (`crates/build/src/services/platform/guest_process.rs:32-42`, `cli/lift_run/lift_protocol/write_watch.rs:1-9`). Cost 1.89 µs per look across processes, against 0.44 µs in-process (BATCH.md "S7c-1") [M]. Neptunia B2: 3,087 looks, 5.36 ms per frame (X9-PREPARE.md "Granted runs") [M]. `watch_many` made it slower (ledger, 2026-12-04) |
| Gap | Keep the per-use semantics that READS/docs/09 §6.2 require (the answer is current at the use). Get them from a dirty bitmap in shared memory: the runner's existing vectored handler (`runner_transport_c.rs`, `runner_c/fault.rs`) sets the bit and unprotects. The player re-arms with `VirtualProtectEx` only for pages it just re-read. Host writes into watched pages (HLE outputs, EOP labels) premark before writing |
| Effect | Neptunia looks ≤5.36 ms → ≈0.3 ms (a look becomes a bitmap read of tens of ns). The new costs are first-write faults on watched pages and re-arm calls. **Unmeasured on Windows**: P1 measures both before design. Where a page is rewritten every frame, the fault costs more than the look saved; such ranges stay unwatched (read fresh), as rps5e's hot-page experience shows (`region.rs:28-43`, stale data when it cut corners) |
| Correctness | Exact at the use: the fault is taken before the store lands, so any write that happened before the look is marked. This is the same "per-use look" contract READS accepted. It is not the rejected cross-draw generation |
| Effort | S (P1 bench) + L. GPU: device suite + Neptunia A/B with `PSXRS_WATCH_CHECK` disagreements = 0 |
| Files | `crates/build/src/lift/{runner_image_c.rs,runner_c/fault.rs}`, `cli/lift_run/lift_protocol/{write_watch,write_watch_many,guest_access,protect}.rs`, `services/platform/{guest_process,watched}.rs`, `services/platform/slots/mapping.rs` (bitmap) |

### F3 — Guest memory as a shared section

| | |
|---|---|
| rps5e | One memfd is physical memory, and every guest mapping is a shared view of it, so aliases are possible (`R/crates/ps5hle/src/memory.rs:5-24`; 13,824 MiB + 4 MiB tail, `:36-44`; 16 KiB guest page, `:35`). The GPU side reads through a second "backing alias" mapping that ignores the guest-view protection (`R/crates/ps5gpu/src/memory/mod.rs:14-19`). With `RPS5E_BDA=1` the alias is imported into Vulkan with `VK_EXT_external_memory_host` in 256 MiB chunks, and read-only stages read guest memory directly (`R/crates/ps5gpu/src/buffers/guest.rs:5-47`). GTA V went from 37 to 47–48 fps (`R/CHANGELOG.md:98`) [M]. On Windows a 13.5 GiB pagefile-backed section is charged up front (docs/02 §2.9) |
| psxrs | Guest memory is private to the runner. Every GPU, HLE and vblank read is a `ReadProcessMemory` (`guest_process.rs:1-6`), and writes are `NtWriteVirtualMemory`. Neptunia B2 per frame: buffer reads 1,140 (1.73 ms), descriptor reads ≈1,000 (0.96 ms), texture bytes ≈1.3 ms (X9-PREPARE.md) [M]. W-AMPR's row already names "a shared-memory guest view" for GTA VI (BRINGUP5.md "Proposed follow-up waves"; ledger W-AMPR) |
| Gap | Back the guest window with a pagefile section (`SEC_RESERVE`, committed as the guest maps) that the runner maps at the guest base and the player maps once. Player reads become bounds-checked copies from the view. Protection stays on the runner's view; the player's view is the backing alias. `MEM_WRITE_WATCH` does not exist for section views, so this needs F2 first |
| Effect | Removes the system-call cost from about 4 ms of Neptunia reads and from every HLE argument and output access in the transport (part of the 3 ms). Enables host atomic RMW on guest words (F6). Later, direct GPU reads of guest memory (rps5e's BDA). Whether NVIDIA on Windows imports a section view with `VK_EXT_external_memory_host` is [I], not checked |
| Correctness | docs/09 §3.4's rule stays: no unchecked Rust slices over concurrently written guest memory. Use volatile/bytewise copies with range checks. `MAP`/`UNMAP`/`PROTECT` keep the layout counters |
| Effort | L, after F2. GPU: both titles A/B |
| Files | `crates/build/src/lift/{runner_image_c.rs,runner_transport_c/mappings.rs}`, `services/platform/guest_process.rs`, `cli/lift_run/lift_protocol/{guest_access,protect}.rs`; `crates/os` unchanged behind `Args` |

### F4 — Interpreter and recorder on separate threads

rps5e: with `RPS5E_GPU_RECORD_THREAD` (default `auto`), draws go through a 128-entry FIFO to a
`gpu-record` thread while the interpreter prepares the next stages
(`R/crates/ps5gpu/src/backend.rs:4988-5056, 5259-5279`). Silent Hill went from 8 to 10 fps and GTA V
(BDA) from 42 to 47 fps (`R/CHANGELOG.md:97`). Two-thread recording gave +10–20% (`:213`) [M].

psxrs: one thread does reads, preparation, recording and batches. **Gap:** after F1, split the
command thread at `DrawRequest` (the existing PS4/PS5 shared boundary, docs/09 §3.3).

**Effect:** after F1–F3, Neptunia's command thread is about 20 ms per frame [I]. Splitting it
into roughly reads/prep and record/batch halves puts each under 16.7 ms. **Effort:** M–L.
**GPU:** device suite + Neptunia A/B. **Files:** `crates/gpu/src/services/renderer/mod.rs`,
`platform/render/{batch,record,flight}.rs`, F1's `command_thread.rs`.

### F5 — Per-draw specialization memo and push descriptors

| | |
|---|---|
| rps5e | Programs are cached by address and revalidated against their bytes. Specialized tables and the binding layout are cached per specialization, and "the materialisation cache hands out the same specialization while only addresses change" (`R/crates/ps5gpu/src/pipeline/frontend.rs:5-15`). Prepared stages are memoized (`frontend.rs:300-304`). A draw recipe (modules, views, formats, layout, VkPipeline) is keyed by the identity of the prepared stages plus raster words (`R/.../pipeline/provider.rs:1439-1470`). Descriptors are pushed (`VK_KHR_push_descriptor` required) with one 128-byte push-constant block (`R/crates/ps5gpu/src/device.rs:252-256`, `provider.rs:5533-5544`) [V] |
| psxrs | Tetris vertex stage 4.29 ms = 165 µs per draw (X9-PRESENT.md "S8c result") [M]. Lane 1's first cut keeps the set-0 relink on the module (`125b4d6` in `psxrs-x9-present`). Neptunia device set-ups 1.58 ms, pool takes 0.82 ms, programs 2.34 ms (X9-PREPARE.md) [M]. Descriptor arenas per slot (`crates/gpu/src/services/platform/render/descriptor_arena.rs`); no push descriptors (searched) |
| Gap | Key a prepared vertex/pixel stage on (module identity, fetch shape: formats, strides, channel selects, and every non-address word the module depends on). Feed addresses separately (push constants or a per-draw small buffer), so a draw that changes only addresses reuses the stage, layout and pipeline by pointer. Push descriptors replace per-draw set allocation |
| Effect | Tetris ≤4.29 ms (the cut needed for the heavier fifth frame, ≈1.5–2 ms, X9-PRESENT). Neptunia ≤~2.4 ms of set-ups/pool takes |
| Effort | M. Coordinate with lane 1's vertex-stage split (its timers show which part is largest first). GPU: Tetris A/B |
| Files | `crates/gpu/src/services/renderer/gfx10/{stage,fetch,modules}.rs`, `renderer/{stages,modules,module_key}.rs`, `platform/render/{sets,layouts,descriptor_*}.rs` |

### F6 — One truth per mutex (G44)

| | |
|---|---|
| rps5e | The mutex's truth is a single word, `owner << 1 \| CONTENDED`, kept in a host object found by the guest handle through a lock-free slot table (`R/crates/ps5hle/src/pthread/sync.rs:5-14, 159-172`). Lock is one CAS; unlock is a swap that wakes only if CONTENDED is set (`:480-543, 665-693`). Unlock returns **EPERM** when the word is 0 or the owner differs (`:666-671`); the slow path says the same (`:695-698`). Destroyed: EINVAL. Static initializer: created lazily, then EPERM. A condition wait by a non-owner: EPERM (`:1189-1190`). Malloc is the game's native libc.prx allocator, whose locks reach these HLE calls (`R/crates/ps5core/src/linker.rs:12-20, 45-53`) [V] |
| psxrs | S7a: an image-managed word (bit 63 clear) **or** the host's `MutexObject` (bit 63 set), handed back when idle (`crates/os/src/startup_mutex/image.rs:1-20`, `crates/build/src/lift/runner_transport_c/mutexes.rs:39-58`). The error codes match rps5e's (`startup_mutex.rs:172-195`, `mutexes.rs:40`). G44: one `int 0x44` after a refused malloc unlock in about 70 min of image-answering combat (ledger G44) |
| Gap | Keep one truth, the guest word, as rps5e keeps one truth. Do the blocking path in the runner process itself: set a contended bit, then `WaitOnAddress`/`WakeByAddressSingle` on the word, which is in the runner's own memory. Do condition variables the same way (a sequence word per condition). The host keeps init/destroy/attributes. This removes adoption, RETRY and the idle hand-back, which are the only parts where two truths can disagree |
| Effect | Removes the prime G44 suspect by construction rather than by observation. Remaining contended mutex calls leave the transport. Nothing found in source shows the current protocol is wrong (this audit re-read both sides); the gain is that no hand-back race needs to be proven absent |
| Effort | M. CPU: the existing `round_trip::mutexes` probe (contended increments, EPERM/BUSY/ETIMEDOUT) in both modes. GPU: one long Neptunia combat run |
| Files | `crates/build/src/lift/runner_transport_c/mutexes.rs`, `crates/os/src/startup_mutex.rs`, `startup_mutex/image.rs`, `crates/os/src/startup_sync.rs` (condition waits) |

Two console facts from rps5e for the same rows. Trylock by the owner of an *adaptive* mutex
returns EINVAL ("measured on a PS5", `R/.../pthread/sync.rs:615-639`); psxrs answers BUSY
(`startup_mutex.rs:143-150`). And `settype(3)` behaves as errorcheck (`sync.rs:785`). Both are
`reference-matched` candidates.

### F7 — Yield and short sleeps in the image

rps5e: `scePthreadYield`, `pthread_yield` and `sched_yield` call the host yield directly
(`R/crates/ps5hle/src/pthread/mod.rs:828-831`). `sceKernelUsleep` under 50 µs only yields,
because "a host timed sleep costs tens of microseconds of timer slack"
(`R/crates/ps5hle/src/kernel.rs:255-278`) [V].

psxrs: each yield is a transport round trip (`crates/os/src/startup_process.rs:99-112`), and so is
each short sleep (`crates/os/src/startup_sleep.rs:80-83`). Neptunia's thread 104 makes 46,400
yields per frame (HARNESS-LANE.md S1) [M].

**Gap:** answer yield in the runner, as S7a/S8a did (`SwitchToThread`). Answer usleep below a
threshold as a yield, keeping the console's error checks; this is reference-matched.

**Effect:** about 46k round trips per frame leave the transport, so a host worker and a slot
worker go idle. Thread 1 is not on this path, so there is no fps claim. It lowers load, which our
A/B rule now cares about.

**Effort:** S; CPU probe only. **Files:** new `crates/build/src/lift/runner_transport_c/yield.rs`,
`runner_transport_c.rs`, `crates/os/src/startup_sleep.rs`.

### F8 — G42 shader semantics (Neptunia's 21 refused programs)

rps5e is RDNA-only (`R/crates/ps5shader/src/lib.rs:5`): it has no gfx7 decoder. The facts below
carry because these opcodes mean the same thing on GCN [I, per docs/02 §2.9 point 2].

| Op (G42 count) | rps5e behaviour (fact) | psxrs |
|---|---|---|
| `s_brev_b32` (3) | bit reverse of the 32-bit source (`R/.../translate/scalar.rs:422`) | no gfx7 rule |
| `v_mad_u64_u32` (1) | full 64-bit `a*b + c` with carry-out to the SGPR; with clamp, both halves saturate to `0xFFFFFFFF` (`R/.../translate/vector.rs:740`); signed form at `extra.rs:683` | no rule |
| `v_cvt_flr_i32_f32` (1) | floor, then a saturating convert; NaN gives `0x7FFFFFFF` for a positive sign and `0x80000000` for a negative sign (`R/.../translate/float.rs:1812, 1354`) | gfx10 rule exists (`crates/shader/src/translate/gfx10/vector.rs:91`); not reachable from gfx7 |
| untyped `buffer_load_format_*` (9) | the format comes from the V#: compiled in from the bound descriptor's format and dst_sel at specialization, and an invalid format (0) reads raw dwords (`R/crates/ps5gpu/src/shader/memory.rs:2825-2869`). Otherwise a run-time switch over the descriptor's format field (`:3217`) | refused (`crates/shader/src/translate/typed.rs:28-34`); gfx10 specializes per draw (`buffer_shapes`) |
| imgui `image_sample` (1) | resource planning follows descriptor values through SGPR chains and bindless tables (`R/CHANGELOG.md:39`) | descriptor not in consecutive user-data words |
| compute `image_store`, `v_readfirstlane_b32` (W-BUFFERS) | supported; `readfirstlane` takes the lowest set bit of EXEC_LO then EXEC_HI+32, and empty EXEC reads lane 0 (`R/.../translate/vector.rs:1092, 1177`) | gfx10 only |

**Effect:** none on fps. It closes a stop risk on longer play (C4) and readies PS4 compute.
**Effort:** M. **GPU:** device op tests under validation. **Files:**
`crates/shader/src/translate/{scalar,vector,typed,buffers,descriptors}.rs`.

### F9 — Shader work at create time and a per-title list

rps5e: "Shaders are compiled when the game hands them over, never first at a draw"
(`R/AGENTS.md` §3). `sceAgcCreateShader` decodes and plans on a worker and moves the title's
prewarm entries to the front (`R/crates/ps5gpu/src/pipeline/created.rs:5-35`, `R/CHANGELOG.md:101-102`).
A per-title module list and a SPIR-V cache are kept on disk (`pipeline/prewarm.rs:5-29`) [V].

psxrs: the program cache is per run; modules are made at the first draw (docs/09 §3.2).

**Gap:** prepare at `sceAgcCreateShader` (PS5) or at program registration (PS4). Persist the
module and pipeline-key list per title.

**Effect:** none on the steady state. GTA VI stops itself when one frame holds more than 30 s
(`R/CHANGELOG.md:12`); rps5e patches the game for that. We cannot (§6), so we must not hold a
frame. **Effort:** M. **Files:** `crates/gpu/src/services/{programs,renderer/modules}.rs`,
`crates/os/src/ps5_agc/shader.rs`.

### F10 — GTA VI library set (after the two titles)

What rps5e needed for GTA VI to reach its world (`R/CHANGELOG.md:8-43`, Unreleased) [V]:

| Need | rps5e fact | psxrs state |
|---|---|---|
| AMM/AMPR | `MapAsPrt`, `AllocatePaForPrt`, `UnmapToPrt`; record sizes 16 B (`AllocatePaForPrt`/`ModifyProtect`/`ModifyMtypeProtect`) and 12 B (`MapAsPrt`) (`:11, :41-42`); async engine workers, APR 7 priorities, AMM 3 (`R/crates/ps5hle/src/ampr/engine.rs:5-18`); tree-ordered range maps, since 50,000 commands took 22.5 s with linear scans (`:19`) | W-AMPR closed "not needed" (ledger) |
| memory | 13,824 MiB + 4 MiB, 16 KiB pages, flexible 1 GiB default, PRT pages unmapped read zero (`R/.../memory.rs:35-47, 99-102`) | W-MEM5 closed; runner window 16 GiB with 3.5 GiB of mapping room (BRINGUP5.md) |
| AGC | `sceAgcAcquireMemSetEngine` (`:13`); about 308 AGC exports (`R/crates/ps5hle/src/agc/mod.rs:343-361`) | 171 AGC imports missing for Tetris's package (docs/11 §2) |
| compute | 56 compute queues round-robin with blocked heads (F1's thread) | PS5 compute refused; PS4 `sceGnmMapComputeQueue`/`DingDong` missing |
| shaders | run-time strides for V#s built in registers, record-less V# variant, `buffer_store_format` through a run-time V#, BVH programs (`:29-35, :39`) | F8 |
| other | PSML (`R/crates/ps5hle/src/psml.rs`), Ajm/AudioOut2 (`audio/`), NP offline answers | W-PSML/W-AUDIO5/W-NP5 proposed |

Reopen W-MEM5 and W-AMPR with these facts when GTA VI starts. F3 is their memory model. Effort
is L per group; each needs a GTA VI run at the end.

### F11 — Present off the critical path

rps5e: the rendered image is snapshotted on the GPU. The flip completes for the guest at its
`not_before`, and a render thread shows the newest due frame and drops older ones
(`R/crates/ps5gpu/src/lib.rs:16-30, 381-421`). The swapchain submit waits on the back-end's
timeline value through a GPU-side semaphore (`R/crates/ps5gpu/src/vulkan.rs:1379-1406`). Mailbox
by default [V].

psxrs: Tetris flips (present + target-shown wait) take 2.81 ms on the submit thread. S8b (no CPU
wait for the last batch) only moved the wait to batch retirement and was parked (docs/05
allocation row).

**Gap:** with F1, present from the command thread's completion. Wait GPU-side on a timeline
semaphore, not a CPU fence. The flip-status rule stays S7b's (`crates/os/src/video_out_flip/pacing.rs`),
which already matches rps5e's (`R/crates/ps5hle/src/videoout/clock.rs:84-145`).

**Effect:** ≤2.8 ms off Tetris's chain. **Effort:** M. **Files:**
`crates/gpu/src/services/platform/present/*`, `resources/commands.rs`.

### F12 — Spin briefly on GPU completion

rps5e polls the timeline for up to 20 ms before blocking (`R/crates/ps5gpu/src/scheduler.rs:236-250`;
+5.2% flips in GTA V, `R/CHANGELOG.md:104`) [M]. psxrs blocks in the fence wait for batch, EOP
and target-shown waits.

**Gap:** a bounded `vkGetFenceStatus` spin (tens of µs, measured) before the blocking wait.
**Effect:** bounded by Windows wake-up latency per wait (a few waits per frame). It is small but
cheap to A/B. **Effort:** S. **Files:** `crates/gpu/src/services/platform/resources/commands.rs`,
`render/retirement.rs`.

## 4. Proposed execution plan

Each item is sized for one agent and keeps docs/11's lanes. Items in the same row of "parallel
with" share no files. GPU runs are listed per item; the machine runs one GPU workload at a time
(AGENTS.md machine rules), in a quiet window (ledger rule, 2026-12-04).

| Order | Item | Lane | Size | Depends on | Parallel with (no shared files) | GPU runs |
|---|---|---|---|---|---|---|
| 1 | **P1** Windows tracking bench: VEH fault + re-protect cost, `VirtualProtectEx` per run of pages, in-process vs cross-process looks, on this machine (extend `crates/build/src/services/platform/tests/watch_sweep.rs`) | 2 | S | — | P2, P5, P6 | none |
| 2 | **P2** F1 command thread, PS4 first (Neptunia), then PS5 | 1 | L | — | P1, P4, P6 | device suite (1); Neptunia A/B (1); Tetris A/B (1) |
| 3 | **P5** F5 stage memo + push descriptors (continues lane 1's vertex-stage cut) | 1 (after P2's core lands, or a second gpu agent if P2 stays out of `renderer/`) | M | lane 1's split timers | P1, P4, P6 | Tetris A/B (1) |
| 4 | **P4** F6 + F7: mutex/cond single truth in the runner, yield and short sleeps | 2 | M | — | P2, P5, P6 | one long Neptunia combat run (G44 watch) |
| 5 | **P6** F8 G42 ops (gfx7 rules for the five blockers) | fresh shader agent | M | — | everything | device op tests (1, short) |
| 6 | **P3** F2 push-model tracking (design from P1's numbers) | 2 | L | P1 | P2, P5, P6 | device suite + Neptunia A/B with watch-check (1–2) |
| 7 | **P7** F3 shared-section guest memory | 2 | L | P3 | P8 | both titles A/B (2) |
| 8 | **P8** F4 interpreter/recorder split; F11 present; F12 spin | 1 | M–L | P2 | P7 | Neptunia A/B, Tetris A/B (2) |
| 9 | **P9** F9 + F10 GTA VI (W-MEM5/W-AMPR reopened, create-time shaders, compute queues) | after both titles pass docs/11 §1 | L per group | P2, P7 | — | GTA VI runs, owner-approved build |

**GPU queue in order:** P5 Tetris A/B (cheap and already in flight) → P2 device suite →
P2 Neptunia A/B → P2 Tetris A/B → P6 op tests → P3 → P4 long run → P7 → P8.

**Expected position** if the bounds hold [I]: after P2, Neptunia ≈28 ms (≈35 fps) and Tetris
tail ≤16.7 ms. After P3 + P5 + P7, Neptunia's command thread ≈18–20 ms. P8 is the step that has
to bring it under 16.7 ms.

## 5. What we already took from rps5e

Not re-reported above. Each was taken as facts with a `reference-matched` tag (ledger
"HLE provenance").

| Area | What | Where in psxrs |
|---|---|---|
| NID names | 515 PS5 names from `merged_exports.tsv`, plus `sceKernelHasTrinityMode` | `crates/os/data/ps5_nid_names.tsv`, `nid_names_ps5.rs` (BRINGUP5.md "Static diff") |
| AGC | builder/packet layouts, register-patch words, defaults, draws, shader object, submit refusal of `AgrSubmitDcb` | `crates/os/src/ps5_agc/*`, `crates/os/data/agc_defaults_13.tsv`; in-image builders `runner_transport_c/agc.rs` (S8a) |
| gfx10 GPU facts | register maps, context defaults, descriptors, surfaces, HTILE/depth/colour rules, buffer record/stride rule | `crates/gpu/src/constants/gfx10*.rs`, `data/gfx10_context_defaults.tsv`, `model/gfx10/*`, `renderer/gfx10/*`; READS.md:320 |
| Display | display-buffer address bit and sRGB scan-out rule | `os/src/ps5_hle/display_buffers.rs:33`; X9-PRESENT.md:154-162; G35 |
| CPU state | MXCSR `0x9fc0` at thread start | ledger W-LIFT6 |
| RDNA decode | the two SDWA moves LLVM cannot decode | ledger W-RDNA |
| HLE values | Ngs2 event 0, Rtc conversions, save data, Json2, system/user service params, net/rudp/http/ssl offline answers, time zone, sync-on-address, semaphores, unwind info, kernel process, direct memory | the `crates/os` files that cite rps5e (about 110 source files, grep `rps5e`) |
| Flip pacing | a flip completes no sooner than `rate + 1` vblanks after the last one, and a late flip at once (psxrs's S7b took this from shadPS4Plus; rps5e agrees) | `os/src/video_out_flip/pacing.rs` |
| EOP order | labels visible after the GPU work before them (rps5e `RPS5E_LABELS_AT_EOP`, `R/.../pm4/interp.rs:189-226`) ≈ our P05 packet-ordered deferred EOP writes | `gpu/src/services/executor/{deferred,end_of_pipe}.rs` |
| Native runtime (R3) | TLS trampolines, red zone copy, SIGILL emulation as the reference design | docs/02 §2.9–2.10, docs/09 N01 |

## 6. What doesn't apply, and where rps5e is not better

| rps5e trait | Why it does not apply, or why ours is better |
|---|---|
| Native guest execution (40–75 ns imports) | Our primary backend is C-lift by owner decision (docs/01 §0). The cost model carries to R3/N01, whose plan already names pre-resolved import thunks (docs/09 §4.2 N01). After S7a/S8a, the lift image already answers the hottest imports |
| No PS4 at all: no `libSceGnmDriver`, no gfx7 decoder | Neptunia's whole GPU path (GNM, GCN, PS4 compute queues) has no reference there. Only ISA-shared semantics carry (F8) |
| Built-in game patches (GTA VI watchdog NOPs at eboot `0x847C4C5`/`0x847C411`; display `cmove` NOPs, `R/crates/ps5core/patches/PPSA38500*.json`) | Forbidden here: no game-specific bypasses (docs/09 §1). F9 is our route around the watchdog |
| Skipping draws whose pipeline is not ready (`RPS5E_COMPILE_WAIT_MS=0` in `run`, `R/AGENTS.md` §5, `provider.rs:439-465`) | Forbidden here: no draw skipping (docs/09 §1); a refusal stops by name |
| Linux mechanisms: memfd, userfaultfd (0.9 vs 7.1 µs per fault), `PROTECT_BRIDGE` (Unix only) | Windows-only host. On Windows rps5e falls back to `VirtualProtect` + VEH, and its Windows numbers are unmeasured; P1 measures ours |
| Fault-based tracking on every rewritten page (GTA V ~1550 faults/frame before premarking) | Our `MEM_WRITE_WATCH` costs nothing per guest write. F2 is better only for ranges that are rarely written. Keep hot ranges unwatched, and keep `GetWriteWatch` where P1 shows it is cheaper |
| ~500 `RPS5E_*` switches, many experimental and off (`HOT_PAGES` gave stale data, slices, HW RT) | Our rule is exact by default with few opt-in measures. Take only the defaults that are measured and on |
| Mutex error semantics | Equal to ours (EPERM non-owner/unowned, EINVAL destroyed). F6 changes the design, not the answers |
| Flip pacing, EOP label timing, AGC builders in fast paths | Already equivalent (§5): S7b, P05, S8a |
| Frame rate | rps5e is not at 60 either: GTA V 37 fps (47–48 with BDA), Demon's Souls "low fps" (`R/README.md:29-34`). Its value to us is structure, not a finished 60 fps path |
| CI and Windows parity | CI runs on Ubuntu only, and "Windows on par with Linux" is under Later (`R/ROADMAP.md`). Windows behaviours we copy need our own measurement |
| Licence | GPL-2.0-only. Facts and behaviour only; no code, constants tables or file structure transcribed (docs/02 §2.8) |

## 7. KytyPS5: how it runs Tetris at 60 fps (coordinator request)

The owner reports that KytyPS5 build `61db2f8`
(`P:\Games\PS5\KytyPS5-2026-11-26-61db2f8-Windows-x64`) runs Tetris Forever at a steady 60 fps on
this machine (RTX 5090, bus 04). It was launched with `--present-mode Mailbox`,
`--vblank-frequency 60`, `--shader-cache`, `--flush-draws 0` and `--guest-tsc`.

The source at the same commit is `D:\Projects\KytyPS5-GTA6-Tests` (`61db2f88`); cites `K/src/…`
point into it. It is **GPL-2.0** (`K/LICENSE`, v2 June 1991), so the same clean-room rule
applies. It was read only, not built or run. Kyty runs on Windows, so the facts below hold for
our host. They back F1, F2 and F11 with a design that reaches 60 fps on Tetris here.

| Area | Kyty fact | Matches |
|---|---|---|
| Command processing | One GPU thread (`std::jthread`, reserves a core: `K/src/graphics/guest_gpu/graphicsRun.cpp:42, 410-418`). `Submit`/`SubmitCompute` only enqueue a submission per queue (graphics 0, compute 1..n) (`:112-134`). The thread runs queue heads round-robin, and a head whose wait is unmet goes back as blocked and is retried after ≤100 ms (`:440-460, 497-500`) | F1 |
| Frame back-pressure | `SuspendPoint` takes a binary semaphore (initially 1) before it enqueues its marker (`graphicsRun.cpp:144-152`; `graphicsRun.h:85`). The GPU thread releases it when it reaches the marker, "once the CP has submitted every packet before it, without waiting for the host GPU" (`graphicsRun.cpp:530-537`). That is one frame in flight, and the guest never waits for GPU completion there. Caches age once per frame at that point (`:531-532`) | F1 |
| `--flush-draws 0` | Off (`K/src/common/emulatorConfig.h:104`). With N>0, the scheduler submits every N draws (`graphicsRun.cpp:737-747`). At 0, work is submitted at buffer ends and sync points only | our batching |
| Write tracking | Page protection with per-page CPU/GPU dirty state (`K/src/graphics/host_gpu/pageManager.cpp:188-206`, 4 KiB pages `regionDefinitions.h:12`). A Windows vectored handler takes the access violation (`K/src/common/hostException.cpp:106, 237`). A cache check is `IsRegionCpuModified`, a state read with no system call (`K/src/graphics/host_gpu/memoryTracker.h:25, 39-42`) | F2 on Windows |
| Caches | Buffer, texture and sampler caches, a stream buffer, and a fault manager (`K/src/graphics/host_gpu/renderer/cache/*`). A descriptor heap and a pipeline cache with serialization (`renderer/pipeline/{descriptorHeap,pipelineCache,pipelineSerialization}.cpp`). `--shader-cache` keeps pipelines on disk (`emulatorConfig.h:88`; `_PipelineCache/` beside the binary) | F5, F9 |
| Flip pacing | A present thread loops at the vblank period `1 s / vblank_frequency` (`K/src/graphics/presentation/videoOut.cpp:805-830`). Each tick begins a vblank, presents one queued flip from the flip queue, or re-presents the last frame. Vblank events come from that clock (`:795-800`). Mailbox is the default present mode (`emulatorConfig.h:27, 67`) | F11; S7b's rule |
| `--guest-tsc` | The guest is told a fixed 1.6 GHz TSC frequency, and its RDTSC/RDTSCP reads are scaled to it (`K/src/kernel/pthread.cpp:170-190`; multiplier applied at link time, `K/src/loader/runtimeLinker.cpp:1619`). Off by default (`emulatorConfig.h:81`) | psxrs reports the host TSC and its frequency (`crates/os/src/services/platform.rs:136-152`) [V]. Whether Tetris's timing depends on it is [I], not shown. Low priority: one A/B if Tetris's pacing still drifts after F1 |

**What it means for the plan.** Tetris's 60 fps on Kyty has no ingredient that §2 lacks: an
asynchronous GPU thread with one frame in flight (F1), push-model tracking checked without
system calls (F2), cached pipelines (F5/F9) and a vblank-clocked present thread (F11). This
supports P2 as the first large item. It does not prove the same gain on our lift backend, whose
guest side still pays the transport.

## 8. Owner decisions needed

1. **F1 changes the submit model** from "executes before the call returns" to console-style
   asynchronous execution with one frame in flight. This is the largest gain, and it is a change
   to the architecture docs/09 §3 describes.
2. **F2/F3 change the runner's memory model.** It goes from a private write-watched reservation
   to a pagefile section with protection-fault tracking, and PS5 titles are charged about
   13.5 GiB of commit up front, as rps5e is on Windows.
3. **Not proposed, but the alternative to F2+F3:** run the Rust host inside the runner process
   (rps5e's one-process shape). Looks would be in-process (0.44 µs measured), reads would be
   pointers, and imports would cost about 0.1 µs. It reverses the two-process lift design and
   the web plan's split, so this audit does not recommend it without the owner.
