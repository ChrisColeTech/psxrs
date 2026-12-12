# 09 — Concrete 1080p60 implementation plan

Owner-requested W-X9 planning audit, 2026-12-02. Source baseline: **`58a412c`**.
Planning branch/worktree: `wave-60fps-plan`, `D:\Projects\psxrs-60fps-plan`.
This is an implementation plan, not an implemented speedup or X9 acceptance report.

## Current execution status and next patches (2026-12-03)

P01–P04 and the active-control support are merged. The release/build-prune workflow is also
implemented; the normal interactive player is `dist/psxrs/psxrs-build.exe play <package>`.
P05 is now implemented by the owner-requested fresh agent (`7db2489`), with focused CPU and
lead device acceptance:24×40 draws match synchronous pixels/barriers, slot reuse and counted
coverage pass. Actual title speedup is not yet measured. Core F keys are owner-validated;
intrusive popup feedback is removed. The newest host is the host-only build under
`target/x86_64-pc-windows-msvc/release/psxrs-build.exe`; dist is the older published release.
Owner directs focused checks and gameplay implementation, not repeated broad test cycles.
All dormant branches have now been retired. Older branch names in this plan resolve to
`archive/2026-12-03/<branch-name>` tags; only main has a branch/worktree. Preserve these
snapshots as reference and start new implementation from current main.
Completed run captures/logs were removed after review. Historical artifact paths in this plan
record the original evidence locations, not retained archives. Current packages live under
`target/packages`; required harness input references live outside the checkout.

The earlier agent runs used `--test-run`, silent audio and no-focus windows by explicit lead
direction. Those are automated checks, not delivery of an interactive app. User-requested demos
must use normal play and distinguish actual gameplay from title/menu FPS. `PSXRS_LIFT_PROGRESS`
also enables detailed PS4 measuring hooks; instrumented background rates are not automatically
the normal interactive baseline. Keep error reporting intact in both modes.

The next implementation queue is concrete:

1. **Finish P07a, then merge:** preserve the implemented maintenance1 present-fence ownership
   and detach-before-DestroyWindow boundary; correct the fixture's complete-reply/pipe-disconnect
   handling and verify the bounded resize/close case. Source is tagged
   `archive/2026-12-03/wave-playability`; its
   unmerged state and G40 must not be described as fixed in the release.
2. **P05 implemented:** two completion-owned PS4 slots and fence-ordered EOP writes are accepted
   for integration. Include its actual active-gameplay effect in the next meaningful title run;
   do not repeat the device fixture without a new change/failure. See `X9-P05-OVERLAP.md`.
3. **P06, PS5 counted-clear batching:** queue independent counted clears and their query tokens,
   then resolve coverage in order before the first dependent draw/side effect. Current Tetris
   rows show twelve one-draw alone batches plus a normal batch per frame. Remove unnecessary
   submit/wait round trips without assuming coverage or ignoring HTILE dependencies.
4. **P08, dispatch/import work:** bind import handles once instead of allocating module/NID
   lookup strings on every call; preserve the same accounting, lifecycle and error wrapper.
   Direct known transfers retain must-tail semantics and exception checks. Indexed indirect
   dispatch remains conditional on the specific hot-path evidence in the original brief.

Continue actual combat/piece-control checks alongside these patches. Neptunia movement/camera
and sword-hit feedback have been observed outside its tutorial; strict automation, Tetris's
single-drop ambiguity (G41), physical-pad verification and sustained 60 fps remain open. A live
player handed to the owner occupies the GPU slot; no automated GPU workload runs beside it.

## 1. Executive decision — what to change

**Keep C-lift primary. Fix the shared renderer's repeated work and completion lifetimes before
changing CPU backends.** The hardware-capable working hypothesis is appropriate: the observed GPU
draw work is substantially below 16.67 ms in these scenes. Software currently spends much longer
reading, preparing and synchronously retiring that work. This does not guarantee combat will cost
the same as the recorded tutorial.

Implement these in order, with the independent CPU/harness lane alongside them:

1. **Restore PS5's connection to the existing shared texture write-watch.** This is the most
   concrete newly verified finding: the ledger says it merged, but current PS5 code still reads
   and compares entire textures and supplies `stamp: None`. This is restoration/integration work,
   not invention of another texture cache. The preserved active Tetris log agrees with the source.
2. **Replace a descriptor pool per draw with completion-owned descriptor arenas.** Keep sets
   immutable while recorded/in flight; reset arenas only after their fence. This is immediately
   implementable without changing any guest synchronization semantics.
3. **Reuse immutable samplers and image views**, then introduce bounded two-slot recording/submit
   overlap with correctly ordered PS4 completion writes. Reuse the overlap branch's design and
   tests, not its unqualified performance verdict or an indiscriminate merge.
4. **Reduce PS4 draw-preparation overhead without making memory stale:** persistent scratch,
   structural resource-read plans, contiguous descriptor reads, and cheaper watch bookkeeping.
   Already-merged kept-stream sharing/device-local uploads are retained.
5. **Batch independent PS5 counted clears up to their first dependency**, retaining exact coverage
   queries and all HTILE checks. Fix present-semaphore ownership before reducing present waits;
   combine the retained-frame copy and swapchain blit into one submission.
6. **Improve generated dispatch/import lookup at their existing ABI boundaries**, preserving
   must-tail transfers, full state visibility and exception-return checks. Native is a parallel
   R3 candidate only after its pre-first-flip boundary, import-trap cost and memory parity are solved.

The target is **sustained 1920×1080, 60 completed game frames/s with controls, audio and correct
rendering** in PS4 Neptunia x Senran Kagura (CUSA29604) and PS5 Tetris Forever (PPSA25646).
No draw skipping, fake successful imports, tutorial-only acceptance, resolution reduction, clock
speed hacks or game-specific bypasses. Two titles establish two-title acceptance, **not all PS4/PS5
games**. Console modes that intentionally update at 30 Hz would need separate, semantic frame-rate
work; this plan does not silently double their animation or simulation speed.

**Start P01 and P02 now; neither needs another profiling project to specify its implementation.**
The remaining gates below choose between concrete implementations, not whether to start work.

## 2. Evidence, revisions and valid comparisons

### 2.1 Source and artifact index

Unless explicitly marked otherwise, repository paths/functions below were read at `58a412c`.
Abbreviations used in the patch tables are exact directory prefixes:

| Prefix | Repository directory |
|---|---|
| `G` | `crates/gpu/src/services/` |
| `R` | `crates/gpu/src/services/platform/render/` |
| `D` | `crates/gpu/src/services/renderer/` |
| `P` | `crates/gpu/src/services/platform/present/` |
| `L` | `crates/build/src/cli/lift_run/lift_protocol/` |
| `C` | `crates/build/src/lift/` |
| `N` | `crates/runtime_native/src/services/platform/` |

Preserved evidence root **E** is
`D:\Projects\psxrs\target\accepted-sampler\build\play\`.

- **E-N:** `20261202-191805-slots-lead-neptunia/`.
- **E-T:** `20261202-192932-slots-lead-tetris/`.
- Both contain `run.json`, `result.json`, `player.out.txt`, events and `game/captures/`.
  Old commands in BATCH name the removed `psxrs-sampler` worktree. For reading artifacts substitute
  `D:\Projects\psxrs\target\accepted-sampler` for that worktree root, retaining the rest of the path.
- Package copies are at `D:\Projects\psxrs\target\accepted-sampler\target\packages\`
  `{neptunia-slots,tetris-slots}`; the preserved host is under that same `target/release/`.
- Native accepted startup outputs: `D:\Projects\psxrs\target\accepted-r3\target\`.
- Unmerged overlap: `D:\Projects\psxrs-overlap`, clean HEAD **`d049ac3`**.
- Unmerged native graphics: `D:\Projects\psxrs-native-graphics`, clean HEAD **`0ba5ae5`**.
  Lead probe: `target/r3-lead-probe/stderr.txt` there. Both worktrees were read-only.

`docs/waves/BATCH.md:1231–1265,1468–1495` records commands and results. Its private image hashes:
Neptunia `09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5`;
Tetris `986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c`;
host `bb3fdb434134149667c9162ccff68c3092163c9062321bf0699b40d4dff59624`.
These identify prior runs, not a claim that the exact `58a412c` release was measured.

### 2.2 Verified baseline and limits

| Evidence | Valid statement | Invalid inference |
|---|---|---|
| Transport merged `6aefcf5`; BATCH final CPU acceptance | Three synthetic medians 1.7 µs alone, 2.1 µs with yield-spinner; 60 s sleeps cancelled in 121.2491–142.2989 ms; 185 handles/5 threads after each isolated round | Historical 33.8–42.1 µs pipe result is not a freshly rebuilt A/B, and the saving cannot be applied again |
| E-N, result and BATCH lead acceptance | Route complete 210.8 s; exit 0 after 600.6 s; 1,340 flips / 90.2 s of whole progress rows selected by 430–513 s = **14.85 fps**; median about 67 ms; CPU 15–17% | `130-watch.png` is **Basic Controls 1, page 1/5**, with a moving tutorial preview. It is not free combat |
| E-T, result and BATCH lead acceptance | Route complete 159.4 s; exit 0 after 600.7 s; active 180–290 s selection gives 2,696 flips / 110.2 s = **24.46 fps**; CPU 6–9% | `080-watch.png` shows a falling piece; `100-watch.png` is GAME OVER. Later 35–37 fps is not gameplay |
| Both lead runs | Image unchanged, test_run_used 0, recorded zero refusal/fault/stop lines; bus 04; lead recorded clean process exit | Menu inputs and watching pieces fall do not prove playable controls, physical pad or sustained active gameplay |
| R3 merged `0300616` | Startup acceptance reached 1,239 imports and the VideoOut boundary | No first-flip or native speed claim |
| Native graphics `0ba5ae5` | Agent recorded 2,093 CPU test results + 44 scripts; lead 25 native results. Probe initializes bus04, opens VideoOut handle 1 and registers buffers | 23,211 imports in 45 s, no submit/flip report, terminated at limit: not clean completion, not proven deadlock, not faster gameplay |

Images named above were opened during this audit. E-T `run.json`'s default `[300,590]` window
is unsuitable for active-play acceptance. Both result files say `steps_done: 0` with a watch step;
route completion comes from the route evidence, not that field. Tetris report generation timed out
after player exit and after `result.json` was written; do not describe the whole harness as clean.

The historical ~21 fps Tetris 200–590 s result mixes active and game-over states. The historical
29.4 fps was unreproduced. The overlap branch's 5–10% slowdown is a real reported rejection, but
its mixed-state window cannot establish an exact active-play regression size. Preserve that
uncertainty; it is not permission to accept the branch without a controlled comparison.

### 2.3 Important correction to the written history: PS5 watch is disconnected

`D/gfx10/resources.rs::Sources::in_memory` at `58a412c` calls `texture_bytes` directly and
constructs `TextureSpec { stamp: None, ... }`. `D/bound.rs::texture` for PS4 instead calls the
shared `D/texture_watch.rs::watched_texture`. `G/gfx10/checked.rs::Checked::watch` already exists
and checks target/HTILE exclusion before forwarding. Thus this is **not** a missing primitive.

Read-only git history shows `ce99cbd` introduced PS5 watch, and `ffe4a31` disabled the PS5 call
site for the PS4-only merge. Reading the file at **`54c74f7` itself also shows the disabled path**.
Consequently READS/ledger's “PS5 textures merged with G37” does not describe that merge's final
file. The queue lock fix is present; the PS5 skip is not. The audit does not edit the ledger;
the lead should reconcile that row when accepting P01.

E-T `player.out.txt:900–921` independently supports this: 251 flips, 4,267 texture reads,
26,107.4 MB and **4,361 ms** in texture reads, versus only 1 ms in device texture lookup.
There is no texture-watch progress line in that output. The `gfx10` building time is 5,910 ms;
the texture reads are **inside** building, not an additional phase. P01 targets this live cost.

### 2.4 Frame budget — targets, not added-up predictions

60 Hz is **1,000/60 = 16.6667 ms**. Use complete presents and elapsed time, not the average of
row FPS. GPU timestamp spans, CPU fence waits, HLE duration, nested preparation phases and
per-thread wall times are different quantities. Never add them into a fictitious frame.

| Observed quantity | Per-frame interpretation and decision |
|---|---|
| E-N selected rows: submits 60.13 s / 1,340 | **44.9 ms** inside submit. Reads 23.2 s / 1,340 = **17.3 ms**; batches 18.0 s = **13.4 ms**; programs 3.8 s = **2.8 ms**. Present 2.8 s = **2.1 ms**, on the flip path; do not add it into submit |
| E-N phase-unlisted ~12.5% of submit | Not “unknown CPU”; detailed measured timers include device setups, packet/CE/DMA work and tracking. Example `player.out.txt:49525–49543`: 6,688.4 ms = 1,973.4 timers + 4,423.5 phases + 291.0 tracking + 0.4 not timed |
| E-N full + EOP GPU spans | About 4.05 ms × 1 full + 0.45 ms × 9 EOP = **8.1 ms/frame** of these draw batches. Their ~13.4 ms waited is not another 13.4 ms of GPU. Upload/present work outside these queries is not covered |
| E-N ~67 ms frame minus ~44.9 ms submit | About **22 ms residual**, not a sampled attribution to generated C. It includes other HLE, transport, waits, scheduling and flip work; aggregate thread totals overlap |
| E-T active selected rows | Mean interval **40.88 ms**. Target-shown 2,696 batches, GPU 2.27 s (**0.84 ms/frame**); alone 32,352 (**12/frame**), GPU 1.20 s (**0.45 ms/frame** aggregate); waits 3.75 + 3.99 s = **2.87 ms/frame**. Present 8.4 s = **3.12 ms/frame**, nested in the flip path |
| E-T `graphics: 0 submits` | Missing PS5 coverage in this PS4 counter. `Gfx10Queue`/`gfx10` lines and HLE `sceAgcDriverSubmitDcb` show substantial actual submissions |

The aggregate E-N/E-T figures above are the lead's preserved-log reductions; the cited individual
rows were checked here, not freshly measured. For example E-N's 149-frame row has 2,585 ms reads,
1,997 ms batches and 1,201 ms GPU, consistent with those reductions. E-T's 251-frame row gives
**17.37 ms/frame of texture reads alone**. This bounds that row's opportunity, not a promised gain.

Engineering allocation after patches, to be checked on active play:

- CPU critical production chain: guest/HLE/transport **≤5 ms**, resource resolution/preparation
  **≤5 ms**, recording/publishing **≤3 ms**, exposed synchronization/present **≤2 ms**: **≤15 ms**,
  leaving 1.67 ms headroom. These are disjoint accounting targets, not current measured shares.
- GPU queue service including draw/copy/present work: **≤12 ms/frame**, leaving 4.67 ms headroom.
  CPU preparation and previous GPU execution overlap; throughput is constrained by the longer
  pipeline stage plus exposed dependencies, not CPU budget + GPU budget.
- Neptunia needs roughly a fourfold interval reduction from the tutorial baseline; Tetris roughly
  2.45-fold from active falling-piece play. P01/P02 alone cannot establish either full result.
  Missing a budget after the concrete sequence means X9 stays open with the failed component named.

## 3. End-to-end path map

### 3.1 Common C-lift execution and memory

`crates/translator/src/emit_flow.rs::{direct_call,indirect_call,jump,sync_state}` emits guest
state synchronization, calls and transfers. `C/runner.rs::function_table` dispatches guest RIP
and synthetic host-import slots. Direct known guest calls already call `f_<address>`; transfers
already use `LX_TAIL`. `C/runner_transport_c/slots.rs::{slot_call,slot_ready}` publishes one
request per guest thread, with bounded 25 µs spin then event wait. `L/slot_workers.rs::{work,answer}`
calls `L/serve.rs::serve` → `os::Registry::call` → the single shared HLE implementation via `Args`.
Callbacks return through the existing guest-call channel, not a duplicate HLE runtime.

GPU/HLE reads use `L/guest_access.rs::Access::{read,write,watch}` and `ProcessMemory`: after BASE,
reads are process-memory reads, **not per-read import pipe round trips**. `L/write_watch.rs::Tracker`
records every reset under its mutex and covers MAP/UNMAP/PROTECT with layout counters. Texture
and PS4 stream hits hold immutable bytes/images; a changed/unknown report reads afresh.

### 3.2 PS4

`crates/os/src/gnm_submit.rs::Submit::{submit,run,submit_and_flip}` validates buffer pairs,
sends defaults, calls `GraphicsHost::submit`, then raises returned interrupts. GPU route:

```text
G/host.rs::Host::submit
  -> G/submission.rs::Host::run_buffers (executor -> renderer -> presenter locks)
  -> G/executor/pair.rs / Executor::run_pair (draw + constant-engine ordering)
  -> D/mod.rs::DeviceRenderer::request
     -> D/stages.rs::load, modules.rs, sources.rs (byte-validated program cache)
     -> bindings.rs (indices, one-pass Reach, watched/shared streams), bound.rs
  -> R/objects.rs::DrawObjects::build (pipeline hit, pool, sets, views, samplers)
  -> R/record.rs::draw (barriers, part copies, draw)
  -> R/batch.rs::Batch::finish -> resources/commands.rs::Commands::submit (wait)
  -> EOP labels/interrupts; return to guest
  -> VideoOut -> G/host.rs::Host::present -> P/from_target.rs::present_target
  -> retained image copy -> P/swapchain.rs::Swapchain::present -> accepted present
```

PS4 constant-engine dumps/DMA can alter memory used by later draws; stale descriptor/data caches
must not cross those writes. A partial render-target texture currently copies a crop on the GPU
(`R/parts.rs::{shown_part,record}`), even though its allocation is reused after completion.

### 3.3 PS5

`crates/os/src/ps5_agc/submit.rs::Submits::graphics` →
`G/gfx10.rs::Gfx10Queue::{submit,execute}` reads/checks the DCB, maintains PS5 state and processes
packets in order. PS5 NOP flip payloads must never enter the PS4 executor that ignores NOPs.
`G/gfx10/device.rs` → `D/gfx10.rs::draw_gfx10` → `D/gfx10/build.rs::request` constructs the same
`DrawRequest` used by PS4. It uses cached RDNA modules, formatted loads and checked textures.
`build::apart` additionally excludes the current draw's own new targets, which the old-target
memory wrapper alone cannot exclude.

`D/gfx10/htile.rs::Cleared::draw` checks depth tests before recording; a clear runs alone through
`R/mod.rs::draw_counting`, queries exact covered samples, and records HTILE bytes before/after.
`G/gfx10/effects.rs::run` finishes preceding draws for release/wait/safe-wait/flip; a write advances
the CPU-visible point. Flip uses the shared renderer/presenter. Buffer completion still waits.

E-T thread 4 spends 9,290 ms of a 10,012 ms row in 250 `sceAgcDriverSubmitDcb` calls;
thread 1 spends 9,404 ms in `7H0iTOciTLo`, **pthread_mutex_lock** (alias in
`crates/os/src/startup_posix.rs::ALIASES`). These times overlap. The main thread's wait is not
proof that its emulated CPU loop consumes the frame: first remove the producer's texture reads.

### 3.4 Native candidate

At `0ba5ae5`, `N/execution.rs::Session::with_graphics` maps modules and reserves the dynamic
arena before the graphics factory; `N/execution_graphics.rs::prepare` registers shared HLE.
`N/execution_imports.rs::ImportTargets::new` still emits **INT3/RET import stubs**.
`N/execution_fault.rs::{handler,dispatch_import}` routes them through VEH and
`N/execution_call_args.rs::dispatch` into the registry. Executing guest x86 directly does not
remove this exception/ABI/memory cost.

`N/execution_access.rs::IdentityAccess::transfer` locks the session, clones static ranges,
extends dynamic ranges, sorts, checks coverage/protection, then calls Read/WriteProcessMemory
on the current process. `GuestAccess::watch` is not overridden: unknown, thus no texture/stream
skip. `AccessLease::close` revokes retained access before mappings disappear. Preserve this
lifetime rule when replacing repeated range preparation; do not substitute unchecked Rust slices
over concurrently written guest memory.

The probe's last lines (23180–23212) alternate libkernel lock/unlock callers
`0x14204e061`/`0x14204ec2e`, with changing allocation-like values. No diagnosis follows from
that alone. The first-flip barrier is an R3 correctness/startup task, not an FPS result.

## 4. Prioritized PATCH TABLE

The table is a work order. **Unknown gains are deliberate**; no row's prospective savings may be
added to another row's nested cost. Numeric gates below are proposed acceptance criteria, not runs
performed by this audit. New filenames are explicitly marked **new**. All patches require the
shared correctness/performance gates in §7 as well as their row-specific tests.

### 4.1 Shared renderer and memory patches

| ID / priority | Exact files and functions | Current behavior | Concrete algorithm / data / lifetime change | Prerequisite | Known cost and justified gain | Correctness contract | Numeric acceptance | Failure / rollback | Bounded agent brief |
|---|---|---|---|---|---|---|---|---|---|
| **P02 / start now** | `R/objects.rs::build,release,Drop`; `R/sets.rs::stage_set`; `R/held.rs::Held`; `R/mod.rs::end_batch`; **new** `R/descriptor_arena.rs` | One pool/draw, 64 descriptors of each type, max 2 sets; allocate stages separately; destroy pool after batch | A bounded arena of descriptor-pool blocks owned by the recording/completion slot; count actual descriptor types from stage bindings, allocate both layouts together, never update a recorded set; reset blocks after fence; retain high-water blocks | None; leave synchronous completion in place | E-N has 43,657 draws per representative 149-frame row: one pool each by source, not a measured allocation counter. Setup 449.3 ms (~3.0 ms/frame) includes more than pools. Gain **unknown**, pool destruction historically ~0.3 ms/frame including other objects | Exact bindings, layouts and failure behavior; no premature pool reset/free or per-draw set reuse | Repeated 128-draw fixture: after warmup **0 pool create/destroy**, ≤1 set-allocation call/draw, 0 pixel differences; overflow/refusal/failure tests | Allocation failure remains named; poisoned device stops; revert arena if early reuse or >3% repeatable two-title interval regression | Implement arena + tests only, host-only; first reviewable slice ≤1 day; ready brief §5.2 |
| **P03 / next shared** | `R/sets.rs::{sampler,texture,target,view}`; `R/objects.rs`; `R/held.rs`; `platform/resources/image.rs::Image`; **new** `R/sampler_cache.rs`, `R/view_cache.rs` | Same immutable sampler/view rebuilt for each binding; `stage_set` makes tiny Vecs and calls update once/binding | Full-key sampler cache (float bits, effective device anisotropy, every emitted field); image-owned view cache keyed by format/type/aspect/mips/layers/swizzle. Texture/target/part allocation identity, not guest address or recycled raw handle. Draw retains owners. Build stable descriptor-info arrays, one update/stage | P02 for common ownership; can design alongside | Creates are inside setup; view/sampler release ~0.3 ms/frame in example. Gain **unknown**, bounded by setup + respective releases, overlaps P02 | No key omission, hash-only equality or layout change elision. Views destroyed before image. Part content still recopied every use | 1,000 same-key draws: 1 sampler/view creation per key, 0 after warmup; 1,000 replacement/eviction cycles with 0 stale pixels; key mutation suite | Keep old one-shot construction behind test comparison until equality; stop on lifetime/key mismatch | Cache only immutable Vulkan objects, not mutable descriptor contents; ≤1 day, CPU then granted GPU gate |
| **P04 / high PS4 leverage** | `D/stages.rs::{words_at,load}`; `D/bindings.rs::{add_streams,indices}`; `D/sources.rs::{unchanged,Sources::get}`; `D/pool.rs`; `L/write_watch.rs::Tracker::watch`; **new** `D/read_plan.rs` | Reconstruct WordPath traversal and small Vecs every draw; byte-validation allocates fresh buffers; each watched range allocates report scratch | Cache **structural** read plans with resource/module identity, never pointers or guest bytes. Resolve pointer hops freshly in dependency order; group only adjacent/overlapping already-resolved terminal descriptor words within one draw, no holes/speculative pages. Decode from one staging range; on combined-read failure use original exact reads for original errors. Retain capped per-renderer comparison scratch and per-tracker report capacity, exact byte checks and per-use watch remain | P01/P03 integrated before final title check; read-plan can be separate owner | E-N reads 17.3 ms/frame; example descriptors 4.32, looks 4.52, buffers 1.95 ms/frame, plus conversion/prep. Gain **unknown**. Duplicate-only caching upper opportunity ~1 ms/frame historically: not the main design | Parent pointer resolved before pointee; all target/protection checks retained. No cache across draws/CE writes. Report reset+record remains atomic. Sharing assumptions only within draw | Synthetic 64 contiguous descriptors: 64→1 terminal read, 0 reads across holes; first/last byte, pointer change, MAP/UNMAP, protected-page tests 0 wrong; compare scratch 0 steady allocations | Do not merge if realistic descriptor shapes do not reduce reads or prep regresses >3%; keep scratch subpatch independently if useful | First slice persistent scratch (≤half day); next structural plan (≤1 day). One bounded count of span lengths in 120 active frames chooses maximum coalescing span; no broad profile |
| **P05 / high PS4 leverage** | `R/batch.rs`, `R/mod.rs`; `platform/resources/commands.rs::submit`; `G/executor/memory.rs`, `G/submission.rs`; overlap candidate `render/{flight,sending}.rs`, `executor/{deferred,end_of_pipe}.rs` | Next batch records only after previous fence; full/EOP waits exposed | Two completion slots, each owns command buffer, draw memory, P02 arena, query allocations and object references. Submit full/EOP batches without waiting; retire oldest only before reuse. Order pending EOP writes with completion sequence; overlap-aware guest read/write/watch drains dependencies. Keep submit-return/event/flip boundary completion | P02/P03; G33/P07a before expanded present concurrency | Current aggregate batch wait 13.4 ms/frame, GPU ~8.1; old overlap halved waits but +1.3% tutorial FPS. New gain **unknown**, cannot exceed exposed waits and not necessarily all 13.4 | One Vulkan queue, G37 lock only around queue API; barriers preserved; no early labels/interrupts; no recycled arena/part/upload memory while pending; failures suppress pending success writes | 300 scenes ×40 draws byte-equal; label/DMA/wait fixtures 0 order errors; 2 slots max; 0 new allocations after both slots warm; active A/B ≤3% regression in either title | Reject whole-branch blind merge; fall back to single-slot policy on performance failure, not weakened completion; no retry on device loss | Port and harden relevant overlap commits after accepted base, ≤2 days. One 120-active-frame A/B per title chooses one-slot vs two-slot default; preserve PS5 synchronous fast path until it benefits |
| **P07 / correctness then present** | `P/swapchain.rs::{ensure,present,Drop}`; `P/from_target.rs::{present_target,last_surface}`; `P/mod.rs`; `platform/resources/commands.rs` | One drawn semaphore reused across images; retained image copy waits, then blit submission waits, then present | **P07a:** render-finished semaphore per swapchain image, acquire semaphore per CPU slot; safe recreation retirement. **P07b:** record target→retained image copy and retained image→swapchain blit together; one completion dependency and retained snapshot per completed frame. Async present only after capture/VideoOut lifetime is explicit | Reconcile paused `wave-playability` ownership first; P05 completion abstraction for async extension | Present ~2.1 ms Neptunia /3.12 ms Tetris; only some is redundant submits/copies. Gain **unknown**; no promise to eliminate WSI time | Accepted-present counting only; last_frame is last completed image, not currently mutating target; retain format bit-copy and letterboxing; semaphore not signalled while prior present may consume it | 1,000 presents including resize/minimize/close: 0 `00067`, 0 new VUID; copy+blit 2→1 submit; retained captures byte-equal and no stale capture | Revert P07b on ordering/capture failure; keep P07a correctness fix. Device reset ends grant | Two separate commits, ≤1 day each. One 120-frame acquire/copy/queue-present split chooses whether later direct-target blit merits work; direct blit is deferred now |

### 4.2 Console-specific and CPU/runtime patches

| ID / priority | Exact files and functions | Current behavior | Concrete algorithm / data / lifetime change | Prerequisite | Known cost and justified gain | Correctness contract | Numeric acceptance | Failure / rollback | Bounded agent brief |
|---|---|---|---|---|---|---|---|---|---|
| **P01 / first, PS5** | `D/gfx10/resources.rs::Sources::in_memory`; existing `D/texture_watch.rs::watched_texture`; `G/gfx10/checked.rs::watch`; `D/gfx10/build.rs::apart`; tests under `D/gfx10/tests/` and `crates/gpu/tests/` | Full texture read+compare, per-use temporary pool, stamp None despite shared helper | Wire PS5 to the existing shared watched_texture; put gfx10 read timing/count inside fallback closure, store returned stamp; keep full range/alias checks before accepting kept content. No separate PS5 tracker | None; G37 queue lock already merged | Representative active row **17.37 ms/frame** texture reads; potential recoverable cost 0–17.37 ms in that row before checks/changes, not an expected whole-frame saving. Historical changed-texture checks show opportunity | Same helper as PS4, Checked and own-target apart remain; changed/unknown/old image reads; no missed CPU writes or trusted hash | 1,000 stable PS5 uses after first upload: 0 further texture-byte reads; changed first/last byte visible next use; checking mode 0 disagreements; no target/HTILE alias accepted | Any disagreement/stale image stops skip acceptance; retain checked full-read fallback. No title FPS claim from hit rate alone | Small restoration + actual PS5-call-path regression test, ≤half day; ready brief §5.1 |
| **P06 / after P01, PS5 clears** | `D/gfx10/htile.rs::Cleared::{draw,add,check}`, `R/mod.rs::{draw_counting,end_batch}`, `R/samples.rs`, `R/record.rs`; **new** pending-count model | Every clear isolated and waited so coverage is known before a later depth test | Queue only independent adjacent clear draws with per-draw query tokens and before-HTILE snapshots; drain/query/add in order before first dependent test or any non-clear side effect. Retain all draws and before/after comparisons. Reuse query pool ranges after completion. No speculative depth tests | Completion-owned resources from P02/P05; first dependency characterization below | 12 alone batches/frame; ~1.48 ms/frame waited in aggregate, ~0.45 ms GPU. Upper wait opportunity small; actual gain **unknown**. This cannot explain 40.88 ms frames alone | Exact count == width×height, one rectangle, correct stencil/depth; pending isn't “cleared”; points/alias/write/refusal rules unchanged; CPU writes cannot be hidden by merging | 12 independent clears then tests: 12→1 clear submit, 12 exact counts, 0 pixel differences. Alternating clear/test retains needed waits. Partial clear never proves coverage | If real clears are all immediately dependent, keep query-pool reuse only and defer submit reduction; reject “assume full clear” | ≤1 day for pending query slice. Inspect one existing/bounded 120-frame packet sequence to choose adjacent-clear grouping vs no grouping; no repeated long watch runs |
| **P08 / parallel C-lift** | `C/runner.rs::function_table`; `crates/translator/src/emit_flow.rs::{jump,direct_call,indirect_call,sync_state}`; `crates/translator/src/emit_table.rs`; `C/runner_image_c.rs`; `crates/os/src/registry.rs::Registry::call`; `L/slot_workers.rs::answer`, `L/serve.rs::serve` | Large generated switch for dynamic RIP; known nonlocal direct jumps still dispatch; imports arrive indexed then resolve module/NID again; all transfers already musttail | **P08a:** immutable resolved import handles bound once to the registry snapshot, invoked through same accounting/error/lifecycle wrapper. **P08b:** known function-start jumps become musttail direct calls; indirect dispatch gets an immutable page-indexed target table with exact RIP equality and slow fallback, preserving resume/late-module guards. Preserve sync_state initially; no register-liveness rewrite in first slice | Tests for callbacks/unwind/late modules; b requires generated-table rebuild, a host-only where possible | Neptunia residual ~22 ms is not all this cost. Old call-check cost ≤~1.1% synthetic; do not remove it. Gain **unknown** until current active sample and dispatch fixture | All architectural state at HLE/exception boundary; rip+rsp return check, MXCSR, memory ordering, named unknown target, module availability, trace/cancellation unchanged | Existing 25-call comparison and split-image exceptions 0 wrong; real-table 2,999,999 transfers no growing stack; bound-import 0 semantic differences across both Args adapters; targeted dispatch ≥10% faster to enable new table | If current sample <5% in dispatcher/lookup, defer b beyond direct edges; if ≥3% title regression revert new table, retain correct a | a ≤half day; b ≤1 day. One ≤20 s active sample chooses direct-edge-only vs indexed dispatcher, not whole lifter rewrite; no title-address special cases |
| **N01 / bounded parallel R3 candidate** | At `0ba5ae5`: `N/execution_imports.rs::ImportTargets::new`, `execution_fault.rs::dispatch_import`, `execution_call_args.rs::dispatch`, `execution_access.rs::transfer`, `execution_dynamic.rs`, `execution_graphics.rs::prepare`; native runner graphics adapter | INT3 imports; cloned/sorted ranges per transfer; watch unknown; no proven first flip | First resolve pre-submit boundary using paired startup checkpoints; then stable pre-resolved import entry + SysV→host ABI thunk to the same shared HLE wrapper, leaving genuine faults to VEH. Publish normalized mapping intervals on map changes, lease them across transfers. Extract shared watch epoch/layout model for both adapters; native write-watch only for eligible tracked reservations, unknown fallback elsewhere | R3 graphics acceptance, exact first flip, callback/FP/red-zone/TLS parity; no dependency of P01–P08 | Direct execution removes lift code but still pays exception imports, checks and full reads. Gain **unknown**, may be slower until parity | No unguarded memory memcpy, no HLE forks, no successful missing import; mappings before driver; stop/join/revoke before unmap; actual readwatch writer coverage | Synthetic mixed int/float/stack/callback ABI 0 wrong; 3 lifecycle rounds stable real OS counts; <5 µs median import target; first flip then same §7 active route before comparative FPS | If no first flip, report exact boundary and keep C-lift preferred; if watch cannot track a region read it, never call unchanged; native not selected without ≥10% repeatable useful gain or uniquely correct coverage | First checkpoint ≤half day; one ≤45 s granted startup probe only if trace cannot settle progress vs ABI failure. Import microcase ≤5 s per mode, no GPU. Full native product work separately scoped |

## 5. Ready-to-delegate first slices

### 5.1 P01 — reconnect PS5 texture watch, not a second implementation

**Branch/worktree proposed:** `wave-x9-ps5-watch`, `D:\Projects\psxrs-x9-ps5-watch`, created by
the lead from the then-accepted main (planning source `58a412c`). Owner: one GPU integration
agent. Files: `D/gfx10/resources.rs`, a new focused module/test if needed for the 200-line limit,
`D/gfx10/tests/`, `crates/gpu/tests/device_texture_reads.rs` or a focused PS5 integration fixture,
and its own wave doc. No tracker, transport, shaders, package or ledger changes.

Read READS's write-watch protocol, `bound::texture`, `Checked::watch`, `build::apart`,
`Textures::image` and the source/history discrepancy in §2.3. Steps:

1. Keep image descriptor conversion, full layout length and Checked target exclusion. Call
   `stages::within_limit` before even an unchanged result can escape, as a defensive range check.
2. Call `watched_texture(kept, checked_memory, (address,length), fallback)` exactly once per use.
   The fallback invokes existing `texture_bytes`; its `gfx10_times::read(TextureReads,...)` and
   `gfx10_textures::read` count actual reads. Return both bytes and stamp in `TextureSpec`.
   A skipped use's `len()` still covers the whole image for `apart`; don't replace it with zero.
3. Exercise the **PS5 resource caller**, not only the shared helper: first read, unchanged skip,
   changed bytes, unknown watch, wrong kept length, CPU write, remap/protect, failed read, and a
   cached image overlapping old target/HTILE or the same draw's newly discovered target.
4. The GPU fixture first creates a kept image through the real draw path; 1,000 subsequent
   unchanged uses cause zero byte reads. A write to first/last texel yields exact changed pixels.
   Checking mode reads all uses and records zero false unchanged results. With this call site
   reverted to current code, the no-reread assertion must fail. The alias tests must still refuse.
5. CPU review first. Under a later explicit GPU grant run focused device checks and one bounded
   120-active-frame Tetris interval with `PSXRS_WATCH_CHECK=1`, then a 120-frame skip interval after
   it passes. No watching game-over for a performance result. Reuse existing package copy and
   rebuild/relink host only; do not force a generated-title rebuild.

Success is integrated shared behavior and reduced actual reads with correctness; not a promised
60 fps. Failures retain full-read behavior and name the mismatch. Review budget: half day of
implementation, separate lead-assigned test slots. P01 is independent of P02's owned files.

### 5.2 P02 — completion-owned descriptor arena

**Branch/worktree proposed:** `wave-x9-descriptors`, `D:\Projects\psxrs-x9-descriptors`, from
accepted main. Owner: one renderer-lifetime agent. Own `R/{objects,sets,held,mod}.rs`, **new**
`R/descriptor_arena.rs`, its focused tests, relevant constants and wave doc. `layouts.rs` only
if descriptor requirements are stored with `Pipeline`; do not change pipeline keys or shaders.

Implementation decisions, already made for this slice:

1. Introduce `DescriptorArena` with blocks, used counts and a completion epoch. Initial block:
   room for **256 sets**, **8,192 of each currently supported descriptor type** (128 existing
   draws × current 64/type allowance). These are host allocation policy values, not console facts.
   Count requested types and sets before allocation; a request larger than a block gets a checked
   dedicated block. Keep the current batch limits. Bound retained descriptor blocks to two normal
   blocks initially; trim excess only after completion, never while sets are referenced.
2. Allocate a draw's stage layouts in a single call, assign resulting sets in vertex/pixel order.
   `DrawObjects` holds sets and pipeline/resources, **not a descriptor-pool destructor**.
   The arena's epoch outlives every recorded draw. No update-after-bind feature or per-set free.
3. On normal `end_batch`, wait first, run query checks, release draw resources, then reset the
   arena pools and draw memory. If recording never submitted, discard that recording before
   reset. If submit/wait fails, retain resources until the existing failed-device retirement
   contract says no commands can execute; poison the arena/device, never recycle into new work.
4. Out-of-pool/fragmentation may allocate one fresh checked block and retry once; other failures
   propagate. No unbounded allocation loop. Leave room for P05 to **move the entire arena into
   a completion slot**, rather than later resetting a global Held arena while another slot runs.
5. Test empty/one/two-stage draws, 128-draw repeats, exact capacity, overflow, mid-draw refusal,
   allocation failure and queued-lifetime retirement. Deliberately early reset must fail the
   lifetime fixture. After warmup, repeated same shape creates/destroys zero pools. Every set in
   a live batch is distinct; all binding payloads and 300-scene pixels match the current renderer.

Add cheap allocation counters with tests; do not add a broad profiling system. Gains remain
unknown until a granted comparison. First handoff is a buildable arena slice, ≤1 day. P03 takes
these same files **after** P02 merges, not concurrently.

## 6. Architectural decisions and rejected shortcuts

### 6.1 Lifetime model and overlap candidate disposition

Use **completion-owned resources**, not “free at end of draw.” Each slot owns its command buffer,
descriptor arena, transient draw memory and queries; recorded draws retain immutable pipelines,
images, views and sampler owners. A completion serial retires them together. Cache eviction drops
only cache ownership; a command's ownership remains. This is shared by both console renderers.

For P03, initially retain at most 1,024 sampler keys/device and 32 view keys/image allocation;
eviction drops cache ownership only. Draws retain view handles plus their parent image, without
an image↔view strong-reference cycle. Full-key misses may create valid uncached objects when
capacity is exhausted; resource pressure must never substitute a different sampler or view.

The overlap branch is a useful starting point. `flight.rs::Flight` has two buffer/ring slots,
at most one earlier batch in flight while the next records. `sending.rs::{send,take_back_counting}`
rotates/retire slots. `executor/deferred.rs::Ordered::{read,write,watch}` checks overlap with queued
EOP writes before allowing memory access. Tests previously caught a real forwarding omission in
`submission.rs::Describing`; retain that end-to-end test, not only RenderDevice tests.

It is **not ready to merge as a performance fix**:

- It predates import slots and has no P02 arena ownership. Its waiting PS5 path rotates rings even
  though PS5 doesn't use its asynchronous EOP path. Keep a single-slot synchronous path unless
  a packet dependency allows overlap; allocate the second ring lazily.
- Old Neptunia waits fell 22.9→10.2 ms/frame while interval barely improved. New 13.4 ms waits
  cannot inherit that old 12.7 ms saving. Old Tetris windows mix states; compare active state now.
- `Ordered::before` locks/scans pending writes on memory access. Fast-path an empty queue using
  a sound publication protocol; retain checks when populated. Before further complexity, the
  120-frame comparison records queue occupancy, synchronous/async submissions and blocked waits.
- Audit every error edge after successful send, especially failure while obtaining a spare or
  publishing a fence: already-submitted draws/arenas must stay owned until safe retirement.
  Timestamp and query pools follow the same rule. Drop order is necessary but not the whole proof.
- Keep EOP writes packet-ordered and settle before waits, dependent reads, end-of-buffer return
  and interrupts. Prefer associating each write with its completion serial over waiting for
  unrelated later work. Preserve clocks sampled when the completion write is applied.

### 6.2 Read/prepare work

READS already removed PS4 repeated texture/stream reads, kept-byte copies, and repeated stream
uploads; STREAMS already limits vertex ranges and enforces robust bounds. Do not propose them
again. `R/stream_buffers.rs` holds device-local copies, `D/kept_streams.rs` shares immutable Arcs,
and index range is already one pass. PS5 watch restoration is explicitly the call-site exception.

Chosen next work is **less allocation and fewer necessary syscalls at the same semantic read
point**, plus structural preparation reuse. Reject cross-draw/whole-submit “unchanged generation”
shortcuts: fresh pointer + stale texture can create a state no console saw (READS:1152–1167).
Do not add per-descriptor write-watch: historical ~2.3 µs look exceeded ~1.05 µs descriptor read.
Do not lead with exact duplicate-read memoization: historical benefit was capped near 1 ms/frame.

**Contract change, BIND-FL item 2 (lead-approved, macOS page-guard watch only).** A texture
use no longer needs its own look in every case. Within one frame (between two presents), a
texture look's "unchanged" answer is kept for its exact look (range, since-stamp) when the
range's `GuestAccess::armed_writes` was `Some` and equal before and after the look. A later
use of that look in the same frame takes the kept answer only while `armed_writes` still gives
that same value. The value is `Some` only when every page of the range is armed. It counts, per
64-page block, every disarm (a CPU write's fault, an import, a mapping or protection change) and
every device write the renderer reported; the layout counter is part of it. It is asked through
`Ordered`, as a look is, so put-off writes land and device work that may write the range ends
first. An equal value therefore proves that nothing wrote the range since the look, and the
kept answer is what a look would say now. This is not the rejected "unchanged generation"
shortcut, which skipped looks on a guess: a CPU write between two draws of one frame always
moves the value, and the second draw looks again (`renderer/tests/look_frame.rs`,
`access/tests/track_armed.rs`, `platform/tests/page_guard.rs`). Where `armed_writes` is `None`
(the Windows/Linux watches, hot pages left unarmed, unknown ranges), every use still looks.
Checked on the walk with `PSXRS_WATCH_CHECK=1`: 0 disagreements.

`D/sources.rs::unchanged` remains byte exact, but uses a reusable scratch buffer; no fresh allocation
per program check. A later program-watch threshold can be decided by **one** bounded synthetic
size sweep, 256 B–128 KiB, five repetitions, after the scratch patch, with the title's observed
size distribution. Keep byte reads for small programs. Never assume shader code immutable because
its address is unchanged, and don't skip pipeline-key or module-input validation.

P04 scratch is specifically the `now` Vec in `unchanged`, and `written` in `Tracker::watch`.
`crates/build/src/services/platform/guest_process.rs::ProcessMemory::written` already fills a
caller-supplied Vec: retain that Vec under the tracker's existing mutex, capped at 1 MiB capacity,
instead of constructing it per look. Larger reports use temporary storage and remain fully read.
Keep report scratch separate from returned immutable resource bytes; no alias can observe reuse.

Partial-target copies are real remaining copies, not an unfixed allocation problem. Do **not**
replace 1920×1088→1920×1080 crops with a naive UV scale: filtering, wrap/clamp, derivatives,
mips and texel-fetch semantics differ at the edge. A future crop snapshot cache would need target
write generations and immutable per-version images. It is deferred until P05's queue-service
budget shows these copies on the critical path; no title resolution change is authorized.

### 6.3 PS5 clear policy

The current query is a correctness dependency: `covers` requires one rectangle, 3 vertices,
1 instance and an exact width×height sample count. Removing `draw_counting` without a replacement
proof would weaken semantics. P06 batches only independent clears, publishing no cleared record
until their query results and before/after HTILE checks are valid. Flush pending clears before
building a dependent non-clear draw, not just before its Vulkan recording, because request
validation can consult rendered state. Keep the existing fallback when clear/test alternation
offers no batching. A preexisting older valid clear record behaves as before for a partial clear.

Do not certify full coverage by shader hash, title ID, screenshot or the clear register alone.
A future shared-IR proof/evaluator could prove full rectangles from program semantics and actual
vertex inputs; it is more work and is **not** this first clear patch. Known CPU depth/HTILE-write
gaps in `htile.rs:24–36` remain explicit. No optimization expands them or treats unchanged HTILE
bytes as proof that depth memory was never written.

### 6.4 C-lift and native decisions

Preserve LIFT5/6/7 work: tail calls already exist, fall-through bugs were fixed, and `rip` **and**
`rsp` must match on normal return. Do not remove exception checks for their ~1% synthetic cost.
Do not reconnect the obsolete replacement unwinder described in LIFT7. A direct-edge/indexed
dispatch change still materializes Cpu state and uses the same slow fallback for dynamic/resume
targets. No handwritten “soft” implementation of a guest interpreter or game loop.

P08a binds calls once but calls the same registry wrapper, retaining name, arity, trace, refusal,
history and lifecycle semantics. Late-module availability must remain live, not frozen in an
unconditional function pointer. The current slot protocol already removed the big IPC bottleneck;
do not rewrite it again or claim the old 34–42 µs saving. Thread 104's millions of yield calls
are genuine calls (`startup_process.rs` invokes `yield_now`), not grounds to return fake success
or sleep a guessed duration. Its impact needs a bounded active sample before any scheduling work.

At `registry.rs:160–173`, `Registry::call` allocates both module and NID strings to look up an
already-known entry. P08a's mechanical gate is **zero lookup-key allocations per bound call**,
with the same History record and shared HostFunction invoked. Bind after registration/wrapping
finishes; a new registry snapshot requires rebinding, never a process-global cached closure.

Native first: compare startup progress/checkpoints around the allocator-like trace with C-lift;
distinguish useful allocation progress, tracing overhead, lock contention and ABI corruption.
The ≤45 s probe is chosen only to distinguish those decisions, not an invitation to keep extending
timeouts. Then replace routine INT3 imports with ABI-correct thunks if the synthetic comparison
supports it. Use one shared invocation body for trap and thunk paths. Preserve integer, XMM,
stack args/returns, flags/FP environment, SysV red zone, TLS, reentrant callbacks and shutdown.

For memory parity, extract the watch bookkeeping model rather than cloning it in native. Reserve
eligible memory with write-watch before writes; module mappings/foreign allocations not covered
remain unknown. Mapping interval snapshots must be published on every commit/decommit/protection
change and pinned by the session lease. Synthetic write/readwatch parity precedes a title speed
comparison. Native also needs the real front/control/capture/audio adapter; headless flip counters
are not interactive R3 parity. C-lift work continues regardless of this candidate's outcome.

### 6.5 Reference rationale (facts/design only; no transcription)

| Read-only reference revision and exact source | What informs this plan | What is not imported |
|---|---|---|
| `D:\Projects\shadPS4Plus`, `bd9aa7ec109280c1ad9f392e5b79010f2771cf3b`, `src/video_core/renderer_vulkan/vk_resource_pool.cpp::DescriptorHeap::Commit` (120–177) | Descriptor blocks can be retained and reset after a completion tick; resource lifetime, not draw count, governs reuse | Its implementation, constants, update-after-bind feature choice or assertions |
| Same revision, `src/video_core/texture_cache/texture_cache.cpp::TextureCache::GetSampler` (730–735); `src/video_core/texture_cache/sampler.cpp::Sampler::Sampler` | Immutable sampler reuse and the fields affecting creation, including device anisotropy | Hash-only sampler identity; psxrs uses full key equality and its own supported sampler semantics |
| `D:\Projects\AnyPS5`, `55106ef00221f3e29a4b6a16ca378e52318ab2df`, `core/libs/prx/libSceAgcDriver/Graphics/src/DepthSurface.cpp::DepthSurface::CheckCurrent` (1047–1129) | Depth/HTILE validity needs ownership, write generations and ordered GPU-write observations; bytes alone aren't a proof | Its multisample implementation or claims that it solves psxrs's single-sample coverage problem |

References were read, not built or run. The governing design is docs/00's shared `Args`/GPU/shader
boundary and docs/02 §2.8 and §5.3.4. Reference architecture is evidence, not a substitute for
psxrs's own correctness tests or a measured gain. No third-party source is copied by this plan.

## 7. Implementation order, review gates and finish line

### 7.1 Dependency graph and ownership

```text
accepted main
  +-- P01 PS5 watch --------------------------+
  +-- P02 descriptor arena -> P03 objects ----+--> P05 bounded overlap --> integration
  +-- P04 scratch -> structural read plan ----+
  +-- P07a semaphore ownership ---------------+--> P07b combined present
  +-- active-control harness -----------------+--> every title acceptance
  +-- P08a resolved imports -> P08b dispatch --+--> integration
  +-- R3 graphics review -> N01 first flip -> native cost/parity -> optional comparison

P02/P05 completion ownership -> P06 independent counted-clear grouping -> integration
```

Scheduling priorities: P01 first for PS5's large proven cost; P02 then P03 for reusable lifetimes;
P04 and P05 for PS4's larger remaining work/waits; P07a before additional concurrency. P06 follows
P01, because 12 small waits are not Tetris's largest current cost. P08a can proceed independently;
P08b's enablement is conditional on its bounded decision measurement. Native never blocks X9.

| Work owner | Exact proposed branch / worktree | Exclusive files / resource needs |
|---|---|---|
| Planning audit (this work) | `wave-60fps-plan` / `D:\Projects\psxrs-60fps-plan` | Only this plan and `docs/waves/60FPS-PLAN.md`; read/write and git only, no resource grant |
| PS5 texture integration | `wave-x9-ps5-watch` / `D:\Projects\psxrs-x9-ps5-watch` | §5.1; CPU gate then granted focused GPU/Tetris |
| Renderer lifetime owner, sequential P02/P03/P05 | `wave-x9-descriptors` / `D:\Projects\psxrs-x9-descriptors`; follow-on `wave-x9-overlap` / `D:\Projects\psxrs-x9-overlap` | `R/` and resources/commands; follow-on branches only after predecessor merge; existing overlap read-only |
| Preparation owner | `wave-x9-prepare` / `D:\Projects\psxrs-x9-prepare` | P04's `D/` files + Tracker only; no P01 resources.rs overlap |
| PS5 clear owner | `wave-x9-clears` / `D:\Projects\psxrs-x9-clears` | P06 after renderer ownership released; not parallel edits to R/mod.rs |
| Present owner | preserved tag `archive/2026-12-03/wave-playability`; next wave starts from current main | P07; reconcile archived source before assigning; no dormant branch/worktree |
| Lift/runtime owner | `wave-x9-dispatch` / `D:\Projects\psxrs-x9-dispatch` | P08 registry/runner/translator; coordinate Tracker extraction with preparation/native owners |
| Acceptance harness owner | `wave-x9-controls` / `D:\Projects\psxrs-x9-controls` | `scripts/play*.py`, `scripts/scenarios.toml`, focused tests; existing frontend input reused |
| Native owner | preserved tag `archive/2026-12-03/wave-r3-graphics`; next wave starts from current main | N01; shared OS/watch extraction only with explicit transferred ownership |

These are **future briefs**, not worktrees or agents created by this audit. Each lead-issued brief
pins the actual accepted base hash, owned sources and expected files; branches do not build on
unmerged siblings. Each implementation has a wave doc first, source/test review, commit and
acceptance. Shared files have one owner at a time. The lead owns ledger corrections and merging.

**Resource contract:** one GPU workload total across **both cards**, plus one separately assigned
heavy CPU build/test slot. Every grant names wave, PCI bus (prefer 04), exact argv/environment,
timeout and PID owner. Check availability immediately before launch; no idle-GPU self-allocation,
no owner's game on the selected device, no automatic retry after device loss/reset. Release only
after owned processes exit. Use foreground supervision, sufficient enclosing timeout, test-run
storage/no focus, normal `target/` packages, kill only owned PIDs. No whole-machine quiet wait:
record concurrent load and reject incomparable results instead of reserving an idle machine.

### 7.2 Review gates

1. **Source/CPU gate per implementation:** exact changed-crate tests, fmt/clippy and workspace
   milestone gate under the CPU grant; scripts when touched. Include mutation/lifetime/alias/error
   fixtures appropriate to the patch. No default device/window opt-ins. Validate full cache keys
   and allocation failure cleanup by review, not only “validation layer quiet.”
2. **Device correctness gate:** lead-granted focused tests and existing 300-scene byte equality;
   expand fixtures for clears, crop edges, eviction/replacement and both consoles. Zero wrong
   pixels/labels and zero new validation messages. Existing `04441` remains named technical debt,
   not permission for another VUID. G33 `00067` must close for expanded present concurrency.
   Barrier-record assertions remain necessary: BATCH showed validation missing deliberate hazards.
3. **Component acceptance:** count the work removed (read syscalls/bytes, pool/view/sampler creates,
   submissions and exposed waits); preserve generated image/host hashes and backend. Component
   targets in the patch table are mandatory even if noisy FPS happens to increase.
4. **Small decision runs only:** P05 120 active frames/mode/title for scheduling choice; P06 one
   bounded packet sequence for adjacency; P08 ≤20 s active sample for dispatcher choice; native
   ≤45 s startup when needed. These are future experiments attached to decisions, not this plan's
   deliverable. Stop a decision experiment once it answers its question.
5. **Title integration:** compare identical source/version, route/save, host/compiler options,
   1080p render dimensions, driver/device, present mode and capture cadence. Active windows must
   be state-verified, aligned by gameplay progression, not fixed wall times that drift into
   game-over. If median interval regresses >3% in a matched repeat, return that patch; if noise
   prevents a conclusion, report it and retain the accepted default. No indefinite rerun loop.

### 7.3 Active-control route patch (acceptance support, not the speed plan)

The existing scenarios end in **watch**. Extend their normal control grammar and matching, not
guest memory hacks. For Neptunia, recognize Basic Controls 1 page 1/5, send **Circle** (the capture
says Close), verify the overlay is gone, then execute alternating left-stick moves, camera moves,
Square attacks, and releases with captured before/after checkpoints. Prove player displacement
and an attack response outside the tutorial preview; require enemy/hit/HUD progression where
the chosen encounter supports it. Do not infer success solely from issued pad commands.

For Tetris, actively move/rotate/drop/hold pieces with presses verified on the board; use a
state-aware placement sequence that avoids topping out. Verify lateral movement, rotation and
landing, plus score/line progression. If game-over occurs, terminate the active interval at its
first occurrence and mark the sustained gate failed; don't silently append its faster frames.
If a mode intrinsically ends before the gate, explicitly choose a sustained mode and establish
its separate baseline; don't rename short runs as a 10-minute continuous sample.

Harness preflight and reports must label `lift`/`native`, frame source, dimensions, present mode,
route state, controls used, accepted presents, guest flips, errors, skipped **draws**, cache-hit
skipped **reads**, CPU load and device bus separately. Fix PS5 submit counter coverage in the
reporting lane so zero means zero, not “not instrumented.” Keep detailed timers opt-in; final
speed evidence must not depend on switching off error reporting or dropping capture capability.

### 7.4 Final sustained acceptance (per title, per backend claimed)

- Run **two independent sessions**, each with **600 continuous seconds of verified active
  gameplay after route/warmup**, with normal 1920×1080 render output and unchanged game settings.
  Transitions excluded only by declared state boundaries; no cherry-picked middle frames.
- Internal CPU critical chain and total GPU queue service meet §2.4's allocations. Completed
  present rate **≥59.5 fps** over each session and each rolling 60 s active window; target 60 Hz.
  Per-frame median **≤16.67 ms**, p95 **≤17.5 ms**, p99 **≤20 ms**, **≤0.1%** intervals >33.34 ms,
  no unexplained >100 ms stall. The small present tolerance accommodates clock/WSI jitter; it is
  not a lowered render/simulation target. Record raw distributions, not just ten-second medians.
- Frames must be actual game output with progressing state, not shell refreshes or extra presents
  of unchanged output used to inflate FPS. Stable scenes may legitimately repeat pixels; correlate
  accepted presents with guest frame progression and controls instead of banning identical hashes.
- **Zero** refused/skipped draws, guest faults, device loss/reset, new rendering corruption or
  new validation errors. Survey bypass off. Correct HUD/depth/stencil/textures/effects compared at
  matched checkpoints; any preexisting visual gaps stay named and prevent a claim of full parity.
- Control route proves movements/attacks or piece manipulation throughout. A separately granted
  normal-play physical-pad check establishes actual button/stick transitions (G5); pipe tests
  alone cannot close it. Test-run remains no-focus and isolated.
- Audio at normal rate, no measured underruns in the timed interval, no accumulating A/V drift
  (≤50 ms change over the 600 s interval where a matched cue can be measured). A bounded audible
  normal-device check is required for the playable claim; silent pacing alone proves less.
- Quit/fault cleanup leaves no owned player/guest/worker processes and no handle/thread growth
  across repeated synthetic lifecycles. Keep the <2 s synthetic cancellation assertion; allow
  the harness's declared shutdown bound for real device teardown and record actual times.

If these fail, report the exact failed criterion and next bounded patch against the residual
component. **Do not close X9 because two short screenshots look correct or an average hits 60.**

## 8. Remaining-wave triage

| Work | Decision relative to 1080p60 |
|---|---|
| W-X9 / BATCH / READS | This plan's primary carrier; P01 corrects source/history divergence, P02–P08 remove actual work |
| G33 / present lifetime; G5 controls | Early correctness gates. Preserve paused playability work and integrate by review |
| W-R3 | Bounded parallel N01; shared architecture, no “native must be fast” assumption |
| W-L4 Web | Separate requested product lane; no Windows 1080p60 dependency. Tail-call/wasm limits remain. Don't consume the one GPU slot without an explicit Web grant |
| X7 shader coverage, loops/compute; BUFFERS | Implement when the **active** routes name a missing operation. Current two-title zero-refusal tutorial evidence does not prove combat shader coverage; never bypass a new refusal |
| G28–G31 vertex restart/step/channel rules; G35 sRGB | Correctness work if active fixtures expose them; performance patches cannot mask or widen those gaps |
| PLAYER/X8 audio and physical pad | Final playable gate; reuse existing frontend/HLE. G34's historical stop-panel row must be reconciled with PLAYER's merged fix rather than reimplemented blindly |
| PSML/AUDIO5/NP5/DIALOG5, GNM missing packet writers | Trigger on actual required imports; static GTA inventory is not a reason to delay these two titles' performance patches |
| MODULES, Kraken, BUILD5/MEM5/AMPR, X10 | Existing coverage/build/launcher work is not on this measured hot path. Keep named failures; no large GTA rebuild as an X9 prerequisite |

## 9. Audit verification and limits

Read AGENTS, docs/00, docs/04, docs/01 X9/R3/L4, docs/05, docs/08 and relevant study sections;
read BATCH/READS (including W-STREAMS inside READS), TETRIS/HTILE, X7, PLAYER, LIFT5/6/7 and R3.
Traced the current shared and console-specific source, inspected both unmerged revisions and
preserved logs/captures. Checked functions and paths cited in this plan; **new** paths are proposals.

**No builds, benchmarks, GPU tests, windows, title runs or background processes were performed
for this plan.** No performance savings are newly measured here. The branch owns only the two
planning documents. Document whitespace/diff/path review is the appropriate verification;
Rust/Python full gates would not verify a document and were not run.

Unproven: sustained free combat, active-controlled Tetris at 60, effect sizes of every new patch,
native first flip and speed, broader title coverage, console-perfect rendering/audio behavior.
The plan makes implementable choices despite those limits; P01 and P02 are ready briefs and the
remaining uncertainty has a bounded decision or an explicit defer condition.
