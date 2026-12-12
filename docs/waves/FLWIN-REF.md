# W-FLWIN reference study: how the First Light PC Edition runtime solves our hurdles

Worktree `D:\Projects\psxrs-flref`, branch `wave-flref` from `gameplay-60fps` at `15328f22`.
This is research only: it changes no source. Ledger row W-FLWIN (`docs/05-LEDGER.md`);
earlier rounds are `FLWIN.md`, `FLWIN-SPEED.md`, `FLWIN-PIC.md`, `FLWIN-STALL.md` and
`FLWIN-DRAW.md`.

**Studied.** `P:\Games\PS4\RECOMPS\inFAMOUS-First-Light-PC-Edition` was read only: nothing was
run, built or written there. It is the "inFAMOUS: Second Son PC Edition" runtime with First
Light added. It grew out of shadPS4's core but now has its own command processor, Vulkan
backend and GCN translator (475 commits, head `8391a0a`). Sources:

- its git log;
- the current `src/runtime/gpu/` tree;
- its porting documents, which the head no longer has. They were read out of history with
  `git show` (the tag `archive/docs-first-light-20261027` holds eight of them; the others are
  older commits). They are mostly in Russian, so the wording below is our translation.

**Licence.** That project is GPL-2 and psxrs is MIT. This doc describes designs and
measurements only. No code from it may enter psxrs, and psxrs source must never cite its files
or lines. Its own source files are named here only to say where a design was read.

**What its numbers mean.** Almost every figure it publishes was measured on **Second Son**: an
RTX 2060 and a Ryzen 5 5500 at 720p to 1080p, often in Second Son's city, beach or village. That
is the same engine as First Light, but not the same game. Its First Light figures are few:

- the README's "35–45 fps in early sessions";
- commit `b258cb3`: 40.9 fps standing in the city at 1080p.

It targets CUSA00897 (EU); ours is CUSA00575 (US). Its First Light hook addresses therefore do
not transfer. **[inferred]** marks a statement we reasoned out but did not read.

## What it runs on First Light by default

These are read from `game-first-light/play.cmd` and the launcher's First Light block.

**On:**

- The "native" command processor mode: a parallel command processor, sampled shader-code trust,
  a register journal that carries only changed values, and descriptor-table reads by cache line.
- The city performance preset: a dynamic-state memo, lock-free hot paths and draw runs.
- A frontend thread and an emitter thread; the command ring is 128 entries.
- Rounds that end without a drain, asynchronous writes and asynchronous flips.
- Background pipeline builds, and the pipeline-cache save off the I/O lock.
- An import window with headroom for the vertex heap.
- The sparse buffer cache (but not on AMD), and the shader cache with prediction from
  templates.

**Off** (it says these are not mapped or not measured on First Light): Second Son's engine
hooks for draw tags and the native G-buffer, and both forms of "early submission". The async
compute queue and lazy write-back are opt-in experiments.

## Hurdle 1: the command thread's cost per draw (15–16.5 µs own, 23–30 µs of frame)

### (a) How they do it

**Three threads where we have two** (P4.10, CP-0, R8; on). The work is split as follows:

- **T1** parses PM4 and does the per-draw "frontend": program lookup, the descriptor-table walk,
  the descriptors, and the module key.
- **T2** does the backend: the buffer cache, the image cache, descriptors, barriers, and the
  decision of what to record. The register file is replicated on T2: T1 sends a journal of the
  register writes that changed values, and T2 replays it up to each record.
- The **emitter** makes the frequent `vkCmd*` calls (draw, pipeline bind, push descriptors and
  constants, vertex and index buffers, dynamic state) from a 16 MiB ring. Everything else first
  synchronises with the emitter.

T1 and T2 are joined by a ring of 128 records with backpressure. The spin-then-sleep wait spins
for 20 µs; a 0 µs spin slept 31 times as often with no gain.

Measured on Second Son:

- Moving parsing and the frontend onto their own thread: village CP path 36 → 26 ms a frame,
  25 → 31 fps (P4.10).
- Batched emitter publishes: T2 −2.2 ms a frame, city 39.1 → 41.5 fps (R8).

**Their per-draw cost**, measured:

- 1.8 µs on T1 (FRAMEBREAK, `DIAG_PACKET_TIME`);
- 2.5–2.9 µs on T2 (P4.12);
- in the Second Son city, about 2.5–2.8 µs per draw on each thread at 10,400 draws and 46 fps
  (R9).

Before the split, one thread cost about 6 µs a draw (P4.4 §9). Their own estimate is that 60 fps
at 12,000 draws needs 1.4 µs a draw per thread.

**No per-draw byte copies for most buffers** (P4.4 §2). A shader's buffer is an offset into one
device-local mirror of the guest GPU address space (hurdle 3). Only read-only ranges of 16 KiB
or less are copied by the CPU, into a stream ring.

- N5: a small read-only range the CPU has not written for a while is promoted into the mirror
  and write-protected. Each later CPU write backs it off for 60, 120 … 7,680 frames.
- With N5, streamed bytes fell from 35 to 5.3 MiB a frame, and beach CP time from 37.2 to 31.3 ms.
- The stream ring is cached host memory for the CPU, and a device-local mirror the GPU reads.
  A small command buffer before each batch copies across only the bytes handed out since the
  last submit (N2: village 15.0 → 16.8 fps, GPU 57 → 50 ms).

**Small memos that paid** (each A/B in its doc):

- **Render-target cache**, keyed by register-group versions: 93 % hits, 9.9 → 3.7 ms a frame.
- **Texture memo**, keyed by the T# while the image cache's epoch holds: 99 % hits, binding
  10.2 → 8.0 ms.
- **Dynamic-state shadow:** only changed `vkCmdSet*` calls are made, and the memo skips the
  whole set-up when the 11 register groups it reads are unchanged (about 90 % of draws). City
  26.0 → 28.3 fps.
- **Pipeline bind and 72-byte push constants skipped when unchanged:** 85 % of draws. Beach
  27.9 → 30.8 fps (N8).
- **Register journal:** 66–68 % of register writes repeat the stored value and are dropped.
- **Descriptor tables read by 64-byte line:** 238 M loads → 19 M.
- **Direct-mapped pointer memos** in front of the program, fetch-shader and texture maps:
  CP −1.9 to −2.6 ms.

**Descriptors.** Every draw pushes one set with `VK_KHR_push_descriptor`. It falls back to a set
from the batch's pool only past `maxPushDescriptors`. Diff-only pushes were measured and dropped:
pushes repeat on only 0.04 % of draws.

**Stage reuse failed for them too.** Their stage memo hits about 25 % of stages and never hits a
dispatch. The R8 census found:

- the vertex stage reproduces the previous preparation of the same program in 0.4 % of draws;
- the pixel stage does so in 48 %;
- repeated draws were not cheaper.

This agrees with our D3 disproof (FLWIN-DRAW).

### (b) What psxrs does now

The command thread (`renderer/execution.rs`, `renderer/request*.rs`, `renderer/stages.rs`,
`renderer/bound*.rs`, `renderer/kept_streams.rs`, `renderer/draw_looks.rs`, `renderer/pool*.rs`)
does both T1's and T2's work on one thread. It builds a `DrawRequest` holding the bytes of every
stream and buffer, either read into a pool `Vec` or a kept `Arc<[u8]>`.

The recorder thread (`renderer/recorder.rs`, `platform/render/record*.rs`) only records, and
waits 24 of 42 samples (FLWIN-SPEED). Each draw:

- takes a look at the batched write watch, a report under the tracker's lock
  (`cli/lift_run/lift_protocol/write_watch*.rs`);
- allocates and writes a descriptor set per stage (`platform/render/sets.rs`,
  `descriptor_arena.rs`);
- rebinds its pipeline, scissor and blend constants on every draw (`platform/render/
  record_draw.rs` `commands`).

What is left after FLWIN-DRAW at the light pier is reads 10.3–12 µs and programs 4.2–4.5 µs a
draw.

### (c) Proposed reimplementation and expected gain

1. **Move the request's read phase off the PM4 thread** (their T1/T2 split). The PM4 thread
   keeps parsing, the program stage and module keys. A second "binding" thread takes:
   - the register state, as a journal of changed writes against its own register replica (the
     design of their P4.10);
   - the program results;
   - the bindings, kept-range lookups, write-watch looks and pool takes, which it does itself
     before handing the finished request to the recorder.

   Expected **[inferred]**: the PM4 thread goes from 15–16.5 to about 4.5–6 µs a draw (the
   programs phase plus parsing). The pier then becomes bound by the slower of the two threads
   (reads 10–12 µs) rather than by their sum. Heavy pier about 12–16 → 20–25 fps on its own.
   Their single-to-parallel step gave +20–25 %, from an already lower base.
2. **Bind from a device-resident buffer cache instead of copying bytes** (hurdle 3, item 1).
   This removes most of the reads phase itself: copies, pool takes, and `Arc` bookkeeping. Only
   small read-only ranges stay on a stream ring.
3. **On the recorder:** push descriptors where the device has them (RTX 5090 does), and skip
   pipeline, dynamic-state and push-constant calls that are unchanged since the last draw in the
   command buffer. This frees the recorder for the work of item 1, not the PM4 thread. Gain
   about 1 µs a draw of recorder time **[inferred from N8, R9's T2 table]**.

### (d) Risk

- Item 1 is a restructure of the renderer's threading. Ordering against live reads, wave runs and
  labels must move with it. Their P4.11 needed a stabilisation round: a timeline race, and
  copy/write ordering.
- A replica register file doubles register bookkeeping, which is cheap.
- Item 3 is low risk.

## Hurdle 2: compute (25 % of the command thread waits for compute runs; dispatch 37–44 µs CPU; 3,600 dispatches in 847 ms)

### (a) How they do it

- **One Vulkan queue, draws and dispatches recorded in guest order into the same command
  buffers** on T2 (P4.4, N3). Their CP-8 and FRAMEBREAK sections measured what a second queue
  brings:
  - an async compute queue on the graphics family gave no overlap (NVIDIA runs it on one
    engine);
  - on the compute family it lost the device in 7 of 8 runs.
  
  It remains an opt-in experiment.
- **Barriers by range, not after every dispatch:**
  - **N3:** a dispatch or a timeline copy whose ranges touch nothing written since the last
    barrier gets no barrier. Village GPU 50.3 → 46.9 ms; copies' barriers 536 k → 7.4 k.
  - **N7:** storage images and GDS no longer count as writes of unknown extent.
  - **N10:** two dispatches of the same queue whose ranges conflict need no barrier when the
    guest put no synchronisation between them. Each range carries an "epoch" that advances on
    EVENT_WRITE, ACQUIRE_MEM, a fence or a met wait. A conflict inside one epoch gets no
    barrier, because the console's CP also overlaps dispatches that the game does not separate
    with a CS partial flush or a wait. 99 % of the conflicting dispatches had no guest sync
    between them. Dispatch barriers 1.3 M → 59 k a run; **village GPU 41.2 → 24.3 ms, 20.5 →
    28.2 fps.**
- **Compute data in video memory:**
  - P4.4 measured shaders reading guest buffers straight from imported host memory over PCIe.
    That cost most of the frame (the tiled lighting dispatch alone took 30 ms, and 0.8 ms once
    its inputs were in video memory).
  - Stores into their sparse mirror were about 150 times slower than into dense memory
    (skinning 834 → 5.5 µs). So a dispatch of 8 or more workgroups writes bindings of up to
    256 KiB into a dense 128 MiB device-local "shadow" ring, and they are copied back after it
    (7.8 → 11.6 fps).
  - Below 8 workgroups the copies cost more than they saved: shadow barriers 692 → 47 a frame.
  - Tiny 1×1×1 dispatches cost 12–22 µs of GPU each, about 1,470 of them 17.9 ms a frame
    (night sprint, the village's GPU profile).
- **Dispatch CPU cost:** 1.7–2.0 µs on T1 (program lookup 0.3, table walk and descriptors 0.8,
  key 0.15, record copy 0.27) and 5–5.8 µs on T2. Dispatches use push descriptors like draws.
- **Wave64:** there is no wave model. A wave64 program runs as independent 32-wide subgroups,
  one invocation per lane.
  - Ballots, readfirstlane and EXEC counts hold within a subgroup only (`a5bafb7`).
  - `v_mbcnt` with a constant mask is computed from the invocation index modulo 64, so it is
    exact at any subgroup size.
  - A readlane with a constant lane past the subgroup is declined.
  - Code that needs 64 lanes in lockstep is handled per program: the smoke particle sort was
    split into one dispatch per merge level.
  - `b2debe8` pins `requiredSubgroupSize` to the size the module was translated for, through
    subgroup size control, because RDNA hung running wave-64 code at 32. NVIDIA is unchanged.
- **f64:** emitted natively with the Float64 capability; `v_fma_f64` is GLSL `Fma` on doubles.
  There is no software binary64.

### (b) What psxrs does now

- **Separate submissions.** Dispatches are recorded by the PM4 thread into "wave runs"
  (`platform/wave_stream.rs`, `wave_batch.rs`, `wave_lane*.rs`), apart from the draw batches the
  recorder submits. The two are chained on one timeline (`platform/queue.rs`). So a dispatch
  that stores where a queued draw reads must first make the recorder submit
  (`renderer/live_reads.rs`, `execution.rs` `finish_live_reads`): 10 % of the PM4 thread.
- **A full barrier after every dispatch.** Every lane and wave-model dispatch is followed by a
  compute-write → compute-read/write memory barrier (`platform/wave_batch.rs` `between`, called
  from `wave_lane_record.rs` and `wave_run.rs`). Every run opens with an all-commands barrier
  and closes with a host barrier.
- **Lane bindings are in host memory.** Lane-path buffers are bound in place in imported guest
  memory, which is host memory read over PCIe (`wave_memory.rs`). Only ranges the device cannot
  bind there are copied through a device-local scratch slot, before and after the dispatch
  (`wave_lane_copies.rs`, `wave_lane_copy_plan.rs`).
- **One descriptor set per dispatch,** allocated and written with `update_descriptor_sets`
  (`wave_lane_record.rs`).
- **Labels wait for every run.** At a buffer's end a deferred label lands through
  `executor/deferred_shared.rs` `land`. An entry without a batch token asks
  `before_host(0, u64::MAX)`, and `WaveFlight::before_host` then retires every run in flight
  (`platform/wave_flight.rs`). This is the 25 % wait: `land_done` → `land_entry` →
  `before_host` → `retire` (FLWIN-DRAW profile).
- **The wave model.** Pairs two subgroups into a wave of 64 and runs binary64 in software, which
  is wrong in 2 of 64 lanes for `v_fma_f64` (FLWIN-STALL).

### (c) Proposed reimplementation and expected gain

1. **Guest-order epochs for compute barriers.** Replace the unconditional `between` barrier
   with a range check (RAW/WAW/WAR against ranges written since the last barrier), and with the
   guest-epoch rule:
   - the epoch advances on EVENT_WRITE / ACQUIRE_MEM / RELEASE_MEM / met WAIT_REG_MEM on that
     queue;
   - inside one epoch, conflicting dispatches get no barrier.
   
   The lane path already knows every dispatch's read and stored ranges
   (`stream.writes.read`/`stored`). Expected: their village GPU went 41 → 24 ms on the same
   engine's particle pools. Our 3,600-dispatch shot change (847 ms device time) and the 25 %
   buffer-end wait are the same shape **[inferred]**: hundreds of small dispatches serialised
   by barriers. This is the cheapest large item here.
2. **Labels wait only for what precedes them.** Give each deferred end-of-pipe entry the run's
   (or batch's) completion token at the time it was queued. Land it when that token is done,
   instead of retiring every run in flight (the `None => (0, u64::MAX)` case in
   `deferred_shared.rs` `land`). Their labels are written after the work before them completes,
   and never wait for later work. Expected: most of the 25 % wait becomes GPU-overlapped time
   **[inferred: the profile does not split which entries had no token]**.
3. **Dispatches recorded by the recorder, in the draws' stream.** Queue a dispatch's request on
   the recorder's queue like a draw, so the queue's order replaces `send_live_reads`. The PM4
   thread no longer blocks on the recorder (10 %), and a dispatch costs the PM4 thread only its
   preparation. This is docs/16 §6.2 ("one command stream, no CPU settles"), already planned.
4. **Compute bindings in video memory.** Stored bindings of real dispatches go to dense
   device-local memory, with a copy back when a host reader needs it. Read bindings come from
   the device-resident cache of hurdle 3. Their threshold was 8 or more workgroups and up to
   256 KiB; smaller dispatches stay in place. Expected: the device time of the compute runs
   falls by a large factor where they read or write tens of KiB over PCIe. Their lighting went
   30 → 0.8 ms **[measured on Second Son; on PCIe 5 and an RTX 5090 the factor is unknown]**.
5. **Per-dispatch CPU:** push descriptors instead of a set per dispatch, and a per-program
   binding plan kept with the kept program (D2 already keeps the program). Target their 2 + 5
   µs instead of 37–44.
6. **Wave64:** take `v_fma_f64` off the wave model; the lane path's SPIR-V doubles already match
   the host. Fix or refuse the software fma. Add `requiredSubgroupSize` pinning through subgroup
   size control in `platform/subgroups.rs` and the pipeline builders. On the RTX 5090 (fixed 32)
   this changes nothing; it is for AMD and Intel portability.

### (d) Risk

- **Item 1** changes the memory-ordering contract. A game that relies on dispatch order without
  a CS partial flush would break. Their argument is the console's semantics, and their
  validation run was "weak evidence" by their own words: sparse memory is poorly tracked by
  sync validation. Verify with the face, hair and particle captures and the watch check.
- **Item 2** needs every deferred entry to carry a correct token.
- **Item 3** is the larger restructure, and overlaps hurdle 1's item 1.
- **Item 4:** their sparse mirror crashed AMD drivers (`8391a0a`); use dense device-local blocks
  (see hurdle 3).

## Hurdle 3: guest memory coherence and the remaining stalls

Measured on our side: start-up 1.8–2 s, loading 1.1–1.6 s, a shot change 1.7–2.1 s, and 21–23
frames over 250 ms in 240 s.

### (a) How they do it

- **Write tracking by page protection, not write-watch** (`page_tracker`, P4.4 §E).
  - Guest memory has two views: the guest's own view is write-protected per 4 KiB page; Vulkan
    imports a second "backing" view of the same physical pages, which is never protected
    (changing the protection of imported memory lost the device on NVIDIA).
  - A fault on an armed page gives back its whole 64 KiB block and marks it written.
  - The GPU thread drains the written-block bitmap into coalesced ranges before it executes more
    work.
  - Writes the tracker cannot see are reported explicitly: CP DMA and WRITE_DATA, file reads,
    unmaps.
- **A device-local mirror of the guest GPU address space** (`vk_buffer_cache`, P4.4):
  - one sparse buffer whose offset is the guest address (512 GiB to 1 TiB of address space);
  - 64 KiB blocks of device memory bound where the GPU touches it, from 64 MiB allocations,
    with a 2.5 GiB budget (beyond it, the host import);
  - a two-level flat block table, plus a valid bit per page.
  
  How it works:
  - A GPU read uploads the invalid pages of the range: a GPU copy from the host import, after
    which the pages are write-protected.
  - The first missing page of a block brings along the block's other invalid pages (P4.9-B:
    village GPU −7 ms, 26.4 → 31.3 fps).
  - Bindings over 16 MiB stay on the host import.
  - Within a batch a range prepared once is answered from a memo (N11).
- **Write-back** of GPU-written ranges at each batch end, before that batch's labels land.
  - **Changed words only (N9):** ranges of 1 MiB or more keep a device-local shadow of what the
    host holds. A small compute shader writes to the host only the words that differ.
    - Copied back per run: 100 GB → 4.6 GB.
    - Village p95: 67 → 51 ms.
    - A CPU write the GPU did not make is no longer overwritten.
  - **Smaller ranges:** one copy command per window, instead of about 2,100 a frame.
  - **Lazy write-back:** keeps large GPU-written blocks hidden (no access), and the first reader
    pulls them back. It is built but off: +5 % average and −2.4 ms GPU, but the 1 % low did not
    improve and p95 got worse (FRAMEBREAK FB-7).
- **Images:**
  - Detiling is done on the GPU by compute kernels into scratch, then copied into the image.
  - Uploads and detiles are not waited for on the CPU.
  - Uploaded images are evicted least-recently-used over a budget that follows
    `VK_EXT_memory_budget`.
  - GPU-written images unused for 300 frames are written back through a tiling kernel as a
    timeline copy, then retired.
- **Stall fixes in play** (R9):
  - The vertex heap (2.5 GiB) was imported again whenever its binding grew by a page:
    100 ms of driver time and 219–252 ms frames.
  - The fix imports a window 64 MiB past the binding's end and retires the windows it replaces.
    The heap is then imported once at load and never during play.
  - Pipeline-cache saves no longer hold the shader cache's I/O lock, which had caused 1–4.5 s
    freezes once a minute.
  - CP writes of the compute ring's read pointer, which happened after every packet, are now
    made only when the value changes: a third of the compute queue's CP time.

### (b) What psxrs does now

- **Write tracking.** The runner arms pages with a vectored handler and a striped lock
  (`build/src/lift/runner_c/track.rs`). The host asks per draw through the write watch protocol
  (`lift_protocol/write_watch*.rs`), and device writes are reported since FLWIN-PIC.
- **Buffers are host memory.** Draw-bound storage buffers are either copied per draw (≤ 64 KiB
  on a discrete card, FLWIN round 2 C2; kept bytes since D1) or bound as imported guest memory
  (`platform/render/guest_import.rs`, `guest_prefetch.rs`). Lane compute binds imported memory
  in place. Nothing guest-backed lives in device-local memory except the kept-stream copies
  (`platform/render/stream_buffers.rs`) and scratch.
- **Textures** are detiled on the CPU, in bands on 8 threads (`platform/render/
  texture_batch.rs`), and uploaded without a wait (FLWIN-STALL).
- **Sparse was tried in FLWIN-STALL** for a different purpose: binding host-imported memory
  under a sparse buffer. That was disproved, because sparse memory there must be device-local.

### (c) Proposed reimplementation and expected gain

1. **A device-local guest buffer cache.** Device-local blocks (64 KiB), keyed by guest address
   through a flat two-level table, each with a page-valid bitmap.
   - A binding uploads its invalid pages by a device copy from the existing host imports, and
     is then an offset into the cache's buffer.
   - Use dense device-local buffers per 64 MiB region rather than one sparse buffer
     **[inferred]**. The RTX 5090 does allow sparse device-local, and that is exactly their
     design. But their AMD crash (`8391a0a`) and the 150-times-slower sparse stores argue for
     dense regions, with a binding that crosses a region falling back to today's path.
   - Invalidation comes from the write watch already in place (the device's own writes are
     known at recording time).
   - Expected:
     - removes the per-draw byte reads for every buffer that does not change, which is most of
       hurdle 1's reads phase;
     - takes guest reads off PCIe for draws and dispatches (hurdle 2, item 4).
   - Their single-thread figure went from 6–8 to 11.6 fps with this cache plus write shadows,
     with GPU time halved (P4.4 §4).
2. **Detile on the GPU.** A compute kernel per tile mode reads the imported (or now cached)
   bytes and writes the image. This takes the start-up, loading and shot-change detile work off
   the CPU. The kernels have to be written from the GCN addressing rules psxrs already models
   (`model/tiling`); the MIT Kyty project also has tiling code to compare against.
3. **Changed-words write-back** for large GPU-written ranges, in the deferred image write-back
   wave that is running (FLWIN-BACK), plus one copy per window for small ranges. Their lazy
   variant did not help the 1 % low, so start eager with diff.
4. **Already matched; keep it:**
   - The import headroom design (R9) matches what FLWIN-STALL built: pieces shared, prefetch
     ahead.
   - The pipeline-cache save is made only at exit (`platform/context_memory.rs`), so their
     once-a-minute freeze does not apply.

### (d) Risk

- Item 1 is the largest change in this doc. It needs:
  - invalidation that is exact against the write watch;
  - write-back of device-written blocks before any host read, which the existing `WaveFlight`
    and live-read hazards would have to learn;
  - a memory budget.
- Their buffer cache took a review round of 2 HIGH and 6 MEDIUM findings (`c75187b`).
- GPU detile needs every tile mode First Light uses, with the CPU path kept as the fallback for
  the rest.

## Hurdle 4: frame pacing and the game's own waits

### (a) How they do it

The game keeps one frame in flight. In the village, FRAMEBREAK found that 19 of 25.4 ms a frame
was the game waiting for its own async-compute labels. The links of one wait (9.6 ms):

- the CP reaching the label's RELEASE_MEM: 6.0 ms;
- queued on the GPU behind graphics: 1.6 ms;
- execution: 1.7 ms.

The fixes:

- serve the compute ring promptly (CP-8);
- an idle wait for the GPU that also wakes on a game submission (`VK_SEMAPHORE_WAIT_ANY_BIT`
  with a second timeline);
- WAIT_REG_MEMs whose compare holds for any value are not even read (`POLL_TRIVIAL`: city
  28.8 → 32.8 fps).

Their 17/31 ms alternation was the game's compute request queued behind 3.8 graphics batches on
one queue. Compute-first, preemption and priority were all measured, and all made the tails
worse.

Batches are 500 draws; 128 and 150 were worse.

### (b) What psxrs does now

Met waits are tested in queue order without finishing draws (`executor/wait_order.rs`), and
end-of-pipe writes are deferred (`executor/deferred*.rs`). We have no measurement of how long
First Light waits on its compute labels on our side.

### (c) Proposed

1. Measure first: time the game's threads blocked on the compute queue's labels at the pier and
   in the cutscene, link by link, as FRAMEBREAK did. Use the existing progress timers and one
   label trace.
2. If the CP's arrival at the label dominates, the hurdle 2 items move it.
3. Copy `POLL_TRIVIAL` (skip reading a wait that any value meets) if First Light issues such
   waits. Their city's were occlusion-record polls.

### (d) Risk

Low. These are measurements, and a semantics-neutral skip.

## Hurdle 5: pictures

### (a) How they do it

Two First Light picture fixes are in its log:

- **`ca536e9`:** the EliminateFastClear draw (`CB_COLOR_CONTROL` mode 2) was dropped as a no-op.
  It now applies the target's pending CMASK clear, which fixed white silhouettes after
  cutscenes.
- **`b85649c`:** a slice rendered as a target is found in the GPU-written array image that holds
  it. That image has more layers or levels than the request, and is preferred to a new image at
  the same address. This fixed main-menu characters staying as silhouettes in the game: a
  four-slice 1920×1080 screen mask and a shadow map had been split into separate images.

### (b) What psxrs does now

- `renderer/targets.rs` `colors` refuses any colour-control mode but 0 and 1, so a mode-2
  (eliminate fast clear) draw is refused by name.
- The gfx7 path reads `COLOR_INFO_FAST_CLEAR` only in `renderer/float_pairs/drawn.rs`.
- **[inferred, not checked]** We have not confirmed:
  - whether CUSA00575 issues mode-2 draws;
  - what our refusal then does to the frame;
  - whether a pending CMASK clear colour is ever applied.
- Array slices bound as targets: not checked against our target and stored-image lookups
  (`platform/render/targets.rs`, `stored*.rs`).

### (c) Proposed

- Run a mode census in the next picture run, using the draw trace.
- If mode 2 appears, apply the pending clear colour to the texels CMASK marks as cleared (the
  console's elimination), instead of refusing.
- Check that a target lookup prefers an existing larger array image at the same address.

### (d) Risk

Low. Both are local to the target path.

## Ranked: what to build next

Ranked by expected effect on the owner's goal (60 fps, no stutter), cheapest first among
equals.

| # | Design (hurdle) | psxrs files | Expected | Risk |
|---|---|---|---|---|
| 1 | Guest-order epoch and range barriers for dispatches, replacing the barrier after every dispatch (2.1) | `platform/wave_batch.rs`, `wave_lane_record.rs`, `wave_run.rs`, `wave_stream_writes.rs` | their GPU 41 → 24 ms on the same engine; our shot-change burst and buffer-end wait **[inferred]** | ordering contract |
| 2 | Labels wait only for the work queued before them, not every run (2.2) | `executor/deferred_shared.rs`, `deferred_carry.rs`, `platform/wave_flight.rs` | most of the PM4 thread's 25 % buffer-end wait **[inferred]** | each entry needs its token |
| 3 | Split the PM4 thread: parse and programs, then a binding thread with a register replica and a journal of changed writes (1.1) | `renderer/execution.rs`, `request*.rs`, `bound*.rs`, `kept_streams.rs`, `draw_looks.rs`, `recorder.rs` | PM4 thread 15 → about 5 µs a draw; pier set by the slower stage (their +20–25 %) | threading restructure |
| 4 | Dispatches on the recorder's queue in the draws' stream (2.3, docs/16 §6.2) | `renderer/compute*.rs`, `live_reads.rs`, `recorder*.rs`, `platform/wave_lane*.rs` | the 10 % live-read wait; dispatch CPU cost leaves the PM4 thread | pairs with 3 |
| 5 | Device-local guest buffer cache: dense 64 KiB blocks, page-valid bitmap, upload from imports, invalidation from the write watch (3.1) | new beside `platform/render/guest_import.rs`, `stream_buffers.rs`; `renderer/bound*.rs` | reads phase mostly gone; compute and draw reads off PCIe (their lighting 30 → 0.8 ms) | the largest change; budget, write-back |
| 6 | Dense device-local store bindings for real dispatches (≥ 8 groups, ≤ 256 KiB), copied back (2.4) | `platform/wave_lane_copies.rs`, `wave_lane_copy_plan.rs` | compute device time **[inferred]** | low once 5 exists |
| 7 | Push descriptors plus skipping unchanged binds and dynamic state on the recorder and for dispatches (1.3, 2.5) | `platform/render/sets.rs`, `record_draw.rs`, `wave_lane_record.rs` | about 1 µs a draw of recorder time; dispatch set-up | low |
| 8 | GPU detile kernels (3.2) | `platform/render/texture_batch.rs`, `model/tiling` | loading and shot-change stalls | tile-mode coverage |
| 9 | Changed-words write-back and one copy per window (3.3) | the FLWIN-BACK wave's files | cutscene write-back cost | low |
| 10 | Mode-2 fast-clear elimination census and fix; array-slice target lookup (5) | `renderer/targets.rs`, `platform/render/targets.rs` | pictures after cutscenes **[inferred]** | low |
| 11 | `v_fma_f64` off the wave model; subgroup-size pinning (2.6) | `shader` lane/wave, `platform/subgroups.rs` | correctness, portability | low |
| 12 | Measure the game's compute-label waits link by link; poll-trivial skip (4) | progress timers, `executor/wait_order.rs` | tells whether 1–4 reach the critical path | none |

Not recommended from their experience:

- an async compute queue on NVIDIA (no overlap on the graphics family; device loss on the
  compute family);
- smaller batches (128 and 150 were worse than 500);
- multithreaded secondary command buffers (the profiles never justified them);
- skipping draws whose pipeline is still building, which their background pipeline path does
  and our rule forbids;
- engine hooks keyed to CUSA00897 addresses.

## Implementation round (lead, owner's request, 2026-12-11)

Branch `wave-flref` recreated from `gameplay-60fps` at `176d1dd6`, worktree
`D:\Projects\psxrs-flref`. Title CUSA00575, `lift` backend, build `games\FirstLight`, RTX 5090
on PCI bus 04 only (the write-back wave, `wave-flback`, holds bus 02 and owns
`platform/wave_lane*.rs`, `wave_stream.rs` and the shot-change burst: edits there stay
minimal). Owned: `crates/gpu` (renderer, executor, platform) and its tests, this doc.

### Plan, in order; each item measured alone against the commit before it

**What the code says before any change** (read at `176d1dd6`):

- A wave run is one guest stretch without a sync packet. The executor sends the open run
  (`renderer.dispatches_done`) before every packet that is not a dispatch, a NOP or a
  register write, and before every indirect-buffer call (`executor/operation.rs`,
  `executor/mod.rs`). The exceptions are an end-of-shader label or DMA copy queued after the
  dispatches (`after_dispatches`, recorded in the run between a compute→transfer and a
  transfer→compute barrier, `wave_queued.rs`) and a wait met in queue order. So between two
  dispatches of one run the guest issued no EVENT_WRITE, ACQUIRE_MEM, RELEASE_MEM, unmet
  WAIT_REG_MEM or draw: on the console, nothing orders them.
- Yet each lane dispatch is followed by a compute→compute barrier (`wave_batch.rs`
  `between`, from `wave_lane_record.rs`), as is each wave-model dispatch (`wave_run.rs`).
- A put-off end-of-pipe write lands (`executor/deferred_shared.rs` `land`) only after its
  batch and the runs sent before it are done, and then asks
  `WaveFlight::before_host(address, length, write)`. That retires every run in flight when
  any of them may read or write the label's bytes, or when a wave-model run (reads any
  memory) is in flight. This is the "end-of-buffer compute wait".

**R1. Dispatch barriers by guest order** (hurdle 2, item 1).

- Inside a run, a lane dispatch no longer gets a barrier after it. The run is one guest sync
  epoch, so the guest put nothing between its dispatches that orders them.
- What stays:
  - the run's opening barrier (every earlier submission) and its closing barriers;
  - the barriers around each queued label or copy, which chain the dispatches before a
    queued label to those after it;
  - the barriers of a lane dispatch's scratch copies (they wait for every compute shader
    before them, so a scratch slot is never overwritten under a running dispatch);
  - image transitions;
  - the wave model's barrier after each of its dispatches (it reads and writes any memory
    and shares one status block).
- A diagnostic switch restores the barrier after every lane dispatch, for a picture bisect.
- Files: `platform/wave_lane_record.rs` (one call), a new `platform/wave_order.rs` (the rule
  and the switch).
- Disproved if the pier, cutscene and shot change show no device-time gain, or the picture
  changes (faces, hair, particles, lighting).

**R2. A label waits only for what can touch its bytes** (hurdle 2, item 2).

- First measure the cause of each retirement under the label landing:
  - a wave-model run in flight (reads any memory);
  - a lane binding reading the label's bytes;
  - a stored range or a queued label or copy writing them;
  - a run sent before the label.
  
  Use `PSXRS_DIAG_RETIRES=1` with finer causes named in `WaveFlight::before_host`, which
  today overwrites the "label landing" cause with "host write".
- Then wait only for the runs whose own ranges reach the label, not every run in flight.
  The runs sent before the label are already done (its proof says so); runs sent after it
  that only read its bytes are console-equivalent (the label's write and a later dispatch's
  read are unordered there too); a run that writes the bytes must end first, or the older
  label would undo the newer write.
- The change follows from the cause breakdown. If the waits are reads-only, drop the read
  test for labels. If they come from the wave model's "reads any memory", bound the wave
  model's reads (or, if it is no longer on the path, nothing). If they are real writes, the
  item is disproved.
- Files: `platform/wave_flight.rs`, `platform/wave_stream_writes.rs`,
  `executor/deferred_shared.rs`.

**R4. Dispatches recorded by the recorder, in the draws' stream** (hurdle 2, item 3).

- Today a dispatch whose stores reach a range a queued draw reads live makes the recorder
  submit and waits (`renderer/live_reads.rs`, `execution.rs`): 10 % of the command thread.
- Instead, the dispatch is queued on the recorder's queue behind those draws. The recorder
  ends the open batch and records the dispatch into the wave stream in its turn, so the
  queue's order replaces the wait.
- The host hazards (`WaveFlight`) must know the dispatch's ranges when it is queued, not
  when it is recorded.
- Files: `renderer/compute_lane_run.rs`, `renderer/live_reads.rs`, `renderer/recorder*.rs`,
  and the lane recorder's entry (minimal, the other wave owns it).
- If the hazard bookkeeping cannot be made exact within the round, it is reported, not
  forced.

**R3. A binding thread** (hurdle 1, item 1): the request's reads phase off the PM4 thread
with a register replica. This is a restructure; it is attempted only after R1, R2 and R4
are measured, and it is reported as far as it got.

**R5. A device-local guest buffer cache** (hurdle 3, item 1): only if time allows after R3.

**R10. Mode-2 fast-clear elimination.**

- Census first: `renderer/targets.rs` refuses any colour-control mode but 0 and 1, and a
  refused draw stops the run with its reason. Every base run's output is searched for
  "colour control mode". If CUSA00575 never issues mode 2 on the route, the item is closed
  as not reached.
- Otherwise the draw applies the target's pending clear colour where CMASK marks the
  texels cleared, instead of refusing.

### Measurement

- **Hosts.** Each host is built in this worktree (`cargo build --release -p cli`) and copied
  aside. Before each run, `games\FirstLight` is relinked with that host
  (`psxrs-build.exe relink --outdir games\FirstLight -o FirstLight --machine`).
- **Runs.** From `D:\Projects\psxrs`: `py scripts/play.py firstlight-play --exe
  games/FirstLight/FirstLight.exe --bus 04 --seconds 240`, interleaved A, B, A, B against the
  commit before.
- **Windows.** Title 8–20 s, cutscene 60–175 s, pier 175–235 s, read with `play.py frames`
  and `play.py summary`. The pier is compared only within one state (light about 1,050
  draws, heavy 2,200–2,800).
- **Read from each run:**
  - fps, median, p95 and p99 frame time;
  - frames over 250 ms;
  - µs a draw (reads plus programs rows over draws);
  - the command thread's buffer-end waits and dispatch times (coarse timers);
  - GPU busy and machine load.
- **Picture.** Each kept item's sheets are read side by side against its base.
- **Gates.** Before each commit, with no timing run going:
  - `cargo fmt -p gpu --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo test --workspace`;
  - `cargo test -p cli --test style`.

### Results

Runs are `firstlight-play --seconds 240` on bus 04 from `D:\Projects\psxrs`. Each host was
built in this worktree and relinked into `games\FirstLight` just before its run. "Settles" is
the command thread's wait for the wave runs (the coarse `wave settles` timer, ms in 10 s).
"Dispatch" is the `dispatches` timer per dispatch. µs a draw is the renderer's reads plus
programs rows over draws.

#### Before the write-back wave's merge: R1 alone (base `176d1dd6`, hosts base / r1)

Nine runs, interleaved. One base run (r1-1) stopped answering at 108 s under 89–99 % machine
load from outside the wave, so it has no pier.

| Run | Host | Title fps | Cutscene fps, median | Pier fps, median (draws) | Cutscene runs: GPU ms each, settles |
|---|---|---|---|---|---|
| r1-3 | base | 51.5 | 13.1, 71.4 | 20.0, 48.1 (1,738) | 1.02, 1,558 |
| r1b-1 | base | 43.7 | 11.9, 78.9 | 14.8, 64.5 (2,748 heavy) | 1.05, 1,492 |
| r1b-3 | base | 52.8 | 12.7, 74.8 | 14.8, 68.1 (2,702 heavy) | 1.04, 1,575 |
| r1-2 | r1 | 18.8 (a stall at the title) | 13.5, 69.5 | 30.9, 29.0 (1,039 light) | 1.00, 1,583 |
| r1-4 | r1 | 47.1 | 13.2, 73.9 | 28.0, 32.8 (1,045 light) | 1.02, 1,531 |
| r1b-2 | r1 | 51.9 | 14.4, 67.9 | 29.2, 30.3 (1,139 light) | 1.00, 1,663 |
| r1b-4 | r1 | 52.7 | 15.2, 64.5 | 34.4, 26.1 (1,053 light) | 1.00, 1,857 |

- The cutscene looked a little faster with R1 (13.2 to 15.2 fps against 11.9 to 13.1). But
  the wave runs' device time per run (1.00 against 1.02 to 1.05 ms) and the command thread's
  settles did not change.
- Every R1 run reached the light pier and every base run the heavy one, so the piers cannot be
  compared.
- Sheets of r1b-3 against r1b-4: the same scenes, faces whole and textured, nothing missing.

**Retirement causes** (`PSXRS_DIAG_RETIRES=1`, run diag-1, r1 host, whole run, 7,000
retirements). These were read for R2:

| Cause | Count |
|---|---|
| label landing: a run stores there | 2,819 |
| host read: a run stores there | 1,523 |
| host read: a queued label or copy writes there | 1,470 |
| runs all in flight | 1,020 |
| lane scratch full | 148 |
| label landing: a queued label or copy writes there | 16 |
| host write: a run reads there | 3 |

A put-off label was retiring the runs because a later run's stored V#, which is the whole
binding, covered its bytes. Reads of those bytes did not cause any of these retirements. R2 was
built to drop that test for a label whose proof is done.

#### After the write-back wave's merge (`e8802410`): R1, R2 and R4, each measured alone

The lead merged the write-back wave (`e8802410`) during this round. These hosts are built on
`e8802410` and add the items one at a time:

- **mbase**: `e8802410` itself.
- **mr1**: R1 (`37c4cc8a`) merged with it.
- **mr2**: R1, the store feature (below) and R2 (`e5a84e38`) merged with it.
- **mr4**: all of these plus R4 (the merge commit `6e887429`).

They were run in three rotations: mbase, mr1, mr2, mr4, then the same again twice (runs m-1 to
m-12). Load was 12 to 25 %. After this merge the route replays almost frame for frame.

| Host | Title fps | Cutscene fps, median, p95 | Heavy pier fps, median (draws) | Cutscene settles | Pier settles | Dispatch µs (cutscene) |
|---|---|---|---|---|---|---|
| mbase (m-1, m-5, m-9) | 53.3, 53.4, 53.2 | 19.6, 19.6, 19.2; 44.0, 44.0, 45.2; 98.7, 97.0, 103.9 | 17.3, 17.1 (2,564, 2,606); m-5 19.7 at 2,228 | 890, 894, 869 | 85, 99, 82 | 30.8, 31.0, 31.5 |
| mr1 (m-2, m-6, m-10) | 53.5, 53.4, 53.4 | 20.2, 19.5, 19.5; 43.2, 43.9, 44.0 | 17.0, 16.9 (2,681, 2,607); m-2 22.0 at 1,948 | 893, 901, 895 | 109, 80, 79 | 31.0, 30.8, 30.6 |
| mr2 (m-3, m-7, m-11) | 53.5, 54.2, 53.2 | 19.7, 24.1*, 19.5; 43.6, 37.4*, 44.0 | 17.3, 17.0 (2,623, 2,589); m-7* light 42.3 at 1,058 | 897, 1,108*, 886 | 80, 254*, 79 | 30.6, 27.6*, 31.1 |
| mr4 (m-4, m-8, m-12) | 53.9, 53.5, 53.5 | 19.6, 19.7, 19.6; 43.6, 43.6, 43.8 | 17.7, 16.9, 17.5 (2,567, 2,669, 2,646) | 905, 907, 904 | 86, 77, 80 | 30.3, 30.5, 30.5 |

\* In run m-7 the route went another way after the cutscene's first shots, to the light pier.
That run is not compared.

**Frames over 250 ms:** 3 or 4 in every run on every host.

**µs a draw:** 15.0 to 15.4 at the heavy pier and 19.2 to 19.5 in the cutscene, whatever the
host.

- **R1 (no barrier between a run's lane dispatches): disproved, reverted (`7df793b2`).** Every
  window equals its base within 0.6 fps. The wave runs' device time is unchanged too: 0.50 ms a
  run in the cutscene and 0.32 to 0.34 ms at the heavy pier, against 0.50 and 0.34 for the base.
  The barriers between a run's dispatches were not what the runs cost on this device. That is
  unlike the reference's measurement on an RTX 2060 with its own memory model.
- **R2 (a proven label waits only for a later fence or an unbounded writer): disproved,
  reverted (`4fa27ac1`).** After the write-back wave, the heavy pier's settles are 80 ms in 10 s
  on every host, so there is little left for R2 to take. The cutscene's settles (about 900 ms in
  10 s) did not move.
- **R4 (a dispatch after live-read draws not waiting for the recorder): disproved, reverted
  (`0a889a55`).** The dispatch time stays 30 to 31 µs in the cutscene and 36 to 37 µs at the
  pier. Neither window changed.
- **Picture:** the sheets of m-9 (mbase) and m-12 (mr4) were read side by side. They show the
  same scenes at the same seconds: faces whole and textured, Fetch's hair, the pier, the boats
  and the HUD. Nothing is missing or stale.

**R10 (mode-2 fast-clear elimination): not reached, closed.** A colour-control mode other than
0 or 1 is refused by name (`renderer/targets.rs`), and a refused draw stops the run. None of the
21 runs of this round has a "colour control mode" line or any draw refusal, and every one runs
its 240 s. CUSA00575's route (title, boat cutscene, pier) issues no eliminate-fast-clear draw.

**Lead item: draw stages may store (`86a064ed`): kept.**

- `fragmentStoresAndAtomics` and `vertexPipelineStoresAndAtomics` are turned on at device
  creation where the device supports them. Test: `only_the_supported_extensions_are_turned_on`
  now also checks both features follow support.
- It was in mr2 and mr4, which equal mbase. Correctness only.

**Diagnostic kept (`6a4e7f08`).** `PSXRS_DIAG_RETIRES=1` names, for each retirement a host
access makes, the test that held, and keeps the caller's own cause.

#### R3 and R5: not built

What the merged tree's runs say:

- At the heavy pier, the frame is the command thread's per-draw work: 15.3 µs × about 2,600
  draws = 40 ms of a 57 ms median.
- Settles are 8 ms of 10 s (0.8 %), and dispatches 1 s of 10 s.
- So R3 (the request's reads phase on a second thread) is the item that can still move the
  heavy pier. Moving about 11 µs a draw of reads off the PM4 thread would bound the frame near
  2,600 × 11 µs ≈ 29 ms [inferred].

It was not started in this round, for two reasons found in the code:

1. **Guest memory.** Guest memory reaches the executor only as a `&dyn GuestAccess` borrowed for
   one submit (`os::GraphicsHost::submit`, `services/host.rs`). Reads also go through the
   executor's `Ordered` wrapper, which lands put-off writes and waits for wave runs. A second
   thread therefore needs either a scoped thread per submit, or an owned handle plumbed from
   `crates/build`'s lift protocol through `os`.
2. **Ordering.** The binding thread must finish every queued draw's reads before any of these:
   - a host write of guest memory (the `guest_writing` and `guest_wrote` hooks, RELEASE_MEM,
     DMA, WRITE_DATA, labels);
   - a dispatch, whose run could otherwise overwrite what an earlier draw had yet to read;
   - a batch's send or finish, which are CPU-visible points that the write watch's looks must
     not cross (`os::GuestAccess::watch_many`);
   - stored-image draws and the PS5 path.
   
   It must also take over the request's other per-draw users: the pool, the live reads, the
   recorder's `record` and target notes, and `float_pairs.check`, which needs the program
   modules the PM4 thread loads.

This is the reference's P4.10 change, which needed a stabilisation round of its own. It is
the next wave, with this list as its plan. R5 (the device-local buffer cache) waits behind it.

#### Ranked list, revised by this round

1. **R3, the binding thread.** It is now the only measured lever at the heavy pier (16.9 to
   17.7 fps, per-draw bound).
2. **The cutscene's wave settles.** About 900 ms in 10 s; the next step is
   `PSXRS_DIAG_RETIRES=1` on the merged tree to name their causes now.
3. **R5,** after R3.

R1, R2 and R4 are dropped: measured neutral on this device and tree.

## Round 3: the rest of the ranked list (lead, owner's request, 2026-12-12)

Worktree `D:\Projects\psxrs-flvram`, branch `wave-flvram` from `6bbe151c`, with
`gameplay-60fps` (`2b16b895`) merged first (`063e3587`). R3 (the binding thread, `gpu-binds`) was
built and merged in its own wave (`docs/waves/FLWIN-BIND.md`). After it:

- the command thread costs 5.7 µs a draw, and the binding thread 13.2 µs (reads 11.6, binds
  1.6), which now sets the heavy pier (20 to 22 fps);
- the cutscene's compute waits split into 35 % host reads where a queued label or copy writes,
  16 % label landings and 10 % the run limit.

R9 is moot: First Light makes no draw store to guest memory.

Same rules as before:

- bus 04 for timing, interleaved A, B, A, B against a base built from the same tree;
- bus 02 for pictures only;
- relinks of `games\FirstLight`;
- each item kept or reverted on its numbers, and its result committed in this doc as it lands.

### Plan, in order

**R5. The binding thread's reads.**

- **Profile first.** cdb samples of `gpu-binds` at the heavy pier, plus one run with the fine
  timers (`PSXRS_LIFT_PROGRESS=2`), to name where its 13.2 µs a draw go.
- **If they are the copies of guest bytes** (pool takes, `memmove`, watch looks of copied
  buffers), build the device-local guest buffer cache:
  - device-local blocks (64 KiB), found by guest address through a flat table, each with a
    bitmap of valid pages;
  - a binding's invalid pages filled by a device copy from the existing guest imports, after
    which the binding is an offset into the cache's buffer;
  - pages invalidated by the write watch (a look that says "changed", and the device's own
    writes as they are told to the watch).
- **If the time goes elsewhere,** build what the profile names instead.
- Disproved if the binding thread's µs a draw does not fall, or the heavy pier does not gain.

**R6. Dense device-memory outputs for real dispatches.** A lane dispatch of 8 or more
workgroups stores bindings of up to 256 KiB into device-local scratch and copies them back,
instead of storing in place in imported host memory. First count which stored bindings are
in place, and their sizes. Disproved if the compute runs' device time does not fall.

**R7. Push descriptors; skip unchanged binds and state.** On the recorder thread:

- push each stage's set (`VK_KHR_push_descriptor`) where the device has it and the binding
  count fits;
- skip `vkCmdBindPipeline`, scissor, blend constants and vertex/index buffers when they equal
  the last draw's in the command buffer.

The recorder is not the limit today, so the gain is expected only where it is. It is kept
only if a window gains and nothing regresses.

**R8. Detile textures on the GPU** (the loading and shot-change stalls).

- First count the CPU detile time in those stalls (`texture_batch.rs`).
- If it is a real share, detile the dominant tile modes on the device with a compute kernel:
  the guest bytes are copied in from the imports, then detiled into the image. All other
  modes keep the CPU path.
- Disproved if the stalls don't shorten.

**R11.**

- (a) Check whether any program still takes the wave model's software `v_fma_f64`. If one
  does, route it to the lane path, whose SPIR-V doubles match the host.
- (b) Pin `requiredSubgroupSize` to 32 through subgroup size control in the stages that allow
  it. This changes nothing on the RTX 5090 (fixed 32); it is for portability. It gets a unit
  test for the choice and a timing check that it is neutral.

**R12. The cutscene's compute waits.**

- Name which reads wait on queued labels and copies: a program, a descriptor walk or a wait
  packet.
- Then reorder only where the guest's order allows. For example, a label or copy queued after
  the runs, which a host read waits for, could be landed from the stream's own completion
  instead of retiring every run.
- Look at the run limit too.

Each item is measured as before:

- fps, median, p95 and p99 per window;
- frames over 250 ms;
- µs a draw on each thread;
- the compute waits;
- load.

Pictures are checked on bus 02 for each kept item.

### R5 profile: where the binding thread's 13.2 µs a draw go

**Runs.** Run `prof` on the base host (`4e7a0650`) reached the light pier. It took 40 cdb
samples, 23 of them with `gpu-binds` busy. Run `fine` (`PSXRS_LIFT_PROGRESS=2`) reached the
heavy pier: binding thread reads 13.4 µs and binds 1.9 µs a draw; command thread programs
6.2 µs. A second profile was stopped (lead).

**Where the busy samples go** (inclusive, of 23):

| Function | Samples | Share |
|---|---|---|
| the draw's batched write-watch look (`draw_looks::look_once`) | 13 | 57 % |
| — `watch_many` through the tracker | 7 | 30 % |
| — re-arming pages (`ZwProtectVirtualMemory`) | 3 | 13 % |
| — kept-range lookups (`kept_streams::watched_range`, `Pool::all`) | 5 | 22 % |
| copying buffer bytes (`bound::bound`, `bound_buffer::copied`) | 3 | 13 % |
| streams | 2 | 9 % |
| recorder queueing | 2 | 9 % |

Five leaves are allocator frames (`mi_page_malloc_zero`, `_mi_malloc_generic`), under the
look batch's and the tracker's per-call vectors.

**Finding.**

- The binding thread is bound by its looks, not by copying guest bytes. A device-resident
  buffer cache would still need the same look for every binding, so it would take about 13 %
  at most.
- So R5 is built in two steps:
  - **R5a**, what the profile names: the look path without per-draw and per-call
    allocations (the look list, the answers, the tracker's groups and page ranges, reused
    across draws);
  - **R5b**, the device buffer cache, measured after it.

### R5a result: neutral, reverted (`ac079498`)

Runs r5a-1 to r5a-4, base `4e7a0650` against `8c5cb7b2`, bus 04, load 12 to 21 %.

| Run | Host | Title fps | Cutscene fps, median | Pier fps, median (draws) | Binding thread µs a draw (pier): reads + binds |
|---|---|---|---|---|---|
| r5a-1 | base | 54.2 | 23.9, 37.2 | 30.3, 32.9 (1,615 middle) | 11.2 + 1.6 |
| r5a-2 | R5a | 55.0 | 22.9, 38.5 | 20.3, 47.5 (2,708 heavy) | 11.3 + 1.6 |
| r5a-3 | base | 54.9 | 23.2, 37.8 | 20.3, 50.0 (2,646 heavy) | 11.7 + 1.6 |
| r5a-4 | R5a | 55.0 | 22.9, 38.4 | 20.4, 50.4 (2,698 heavy) | 11.3 + 1.6 |

- At the heavy pier R5a takes about 0.4 µs a draw off the binding thread's reads, but the
  frame rate is the same: 20.3 to 20.4 fps on both hosts.
- The cutscene is within its spread.
- Frames over 250 ms: 2 to 5 on both hosts.
- The vectors were not what the looks cost. The tracker's report per look is (R5c).

### R5c: unchanged answers kept across draws (`c0f64591`)

**What it is.** The write watch's tracker (`crates/build`, `write_watch_memo.rs`) keeps each
unchanged answer with a generation: the runner's faults, host writes made disarmed, device
writes told to it, and `MAP`/`UNMAP`/`PROTECT` requests. A later look of the same range and
stamp in the same generation takes the kept answer, with no report, harvest or re-arming.

**Exact.** Run check-1 (`PSXRS_WATCH_CHECK=1`, bus 04) compared every use against memory:

| Uses | Unchanged | Disagreements |
|---|---|---|
| buffers | 3,659,810 | 0 |
| streams | 2,906,095 | 0 |
| programs | 983,721 | 0 |
| indices | 942,197 | 0 |

**First form: slower, not kept.** Runs r5c-1 to r5c-4, base `4e7a0650` against `c72418ce`:

| Window | Base | R5c |
|---|---|---|
| title fps | 54.4, 54.5 | 52.4, 52.2 |
| cutscene fps | 22.5, 22.9 | 22.4, 20.9 |
| heavy pier, µs of frame a draw | 16.3, 18.4 | 21.2 |
| binding thread reads, µs a draw | 11.7 | 12.1 to 12.3 |

- The command thread's own work fell (title programs 13.5 → 6 to 7.6 µs a draw, cutscene
  6.5 → 5.0): its program looks are now answered from the memo.
- The binding thread got slower. Two causes in the code:
  - every generation change cleared the whole map, and a fault comes about every 25 draws;
  - the memo's lock was held through each report, so the two threads queued on it.
- **Second form (R5c', `138d7fbd`):** each answer keeps its own generation and is not taken
  in another, so nothing is ever cleared; and the report is made without the memo's lock.

**R5c': disproved, both forms reverted (`323998e4`).** Same host `138d7fbd`, with
`PSXRS_DIAG_WATCH_MEMO=0` (off) against the memo on, interleaved off, on, off, on:

| Run | Memo | Title fps | Cutscene fps | Pier fps (draws) | Binding thread reads, µs a draw (pier) |
|---|---|---|---|---|---|
| memo-off1 | off | 53.8 | 23.3 | 38.3 (1,064 light) | 10.9 |
| memo-on1 | on | 53.7 | 22.9 | 36.1 (1,158 light) | 11.7 |
| memo-off2 | off | 53.7 | 21.6 | 22.3 (2,227 heavy) | 11.4 |
| memo-on2 | on | 53.7 | 23.0 | 37.6 (1,067 light) | 12.0 |

- With the memo the binding thread is 0.6 to 0.8 µs a draw slower, and the light pier 1 to
  2 fps slower.
- A fault arrives about every 25 draws, so most looks come back in a later generation and miss.
  The hashing then costs more than the hits save.
- The answers were exact throughout: the watch check found 0 disagreements.

### R5b: kept storage buffers in device memory: neutral, reverted (`56458f3a`)

**What it did.** A storage binding whose bytes are kept (an `Arc` the write watch vouched
for) was bound from the device-local copy that kept streams already use
(`render/stream_buffers.rs`), instead of being copied into host draw memory every draw. That
is the reference's buffer cache, reduced to what psxrs's kept bytes allow: the binding thread
still looks at every range, as R5's profile said it would have to.

**Runs r5b-1 to r5b-4,** host `138d7fbd` against `f1aca814`, bus 04:

| Run | Host | Title fps | Cutscene fps | Pier fps (draws) | Pier ms of frame per 1,000 draws |
|---|---|---|---|---|---|
| r5b-1 | before | 53.2 | 22.7 | 35.3 (1,182) | 21.9 |
| r5b-2 | R5b | 53.6 | 22.8 | 36.7 (1,114) | 22.2 |
| r5b-3 | before | 53.1 | 22.5 | 34.1 (1,231) | 21.8 |
| r5b-4 | R5b | 53.0 | 22.5 | 35.9 (1,146) | 22.1 |

- Every window is equal within its spread, and the binding thread's reads are 11.8 to 11.9 µs
  a draw on both hosts.
- The device reading these bytes over the bus was not what a frame waits for. The GPU has
  room at the pier.

### R7: skip unchanged binds and state within a pass, kept (`8abd1772`)

**What it does.** A draw records its pipeline, scissor and blend constants only when they
differ from the last draw's in the same open pass (`render/pass_bound.rs`). Another pipeline
sets its dynamic state again; a new pass starts with nothing bound.

**Runs r7-1 to r7-4,** R5c host `c72418ce` against R7 `8abd1772` (R7 does not depend on
R5c), bus 04, load 13 to 22 %:

| Run | Host | Title fps, p95 | Cutscene fps, median | Pier fps, median (draws) | Pier ms of frame per 1,000 draws |
|---|---|---|---|---|---|
| r7-1 | before | 50.9, 35.1 | 22.3, 40.7 | 35.3, 26.0 (1,159) | 22.4 |
| r7-2 | R7 | 52.8, 33.0 | 22.6, 40.1 | 36.4, 25.1 (1,091) | 23.0 |
| r7-3 | before | 51.9, 33.2 | 22.2, 40.8 | 34.5, 26.6 (1,191) | 22.3 |
| r7-4 | R7 | 52.7, 32.7 | 22.1, 40.7 | 31.8, 29.5 (1,338) | 22.0 |

- **Title:** +1 to +2 fps in both pairs, p95 down 0.5 to 2 ms.
- **Cutscene and pier:** equal within their spread.
- Frames over 250 ms: 2 to 4 on both hosts.
- The recorder is not the frame's limit, so only the title, where it shares the CPU, shows the
  gain.
- **Kept** on the rule: a window gains and none regresses.
- **Push descriptors** (the other half of R7) were not built. The recorder has room, so
  cheaper set writes there would not move the frame.

### R12: the cutscene's compute waits, by packet

Run diag-1 (R7 host, `PSXRS_DIAG_RETIRES=1`) counts every retirement under the packet that
made it (`c72418ce`). Its machine load was 62 % in the cutscene from the gates beside it, so
its timings are not used; its counts are.

| Packet: cause: what reached it | Count |
|---|---|
| (binding thread) a draw's reads: a run stores there | 2,925 |
| DrawIndirect: host read: a queued label or copy writes there | 943 |
| DrawIndirect: label landing: a queued label or copy writes there | 546 |
| DmaData: runs all in flight | 349 |
| DispatchDirect: runs all in flight | 111 |
| EventWriteEos: runs all in flight | 65 |
| DrawIndirect: host read / label landing: a run stores there | 50 |

**Command thread.** Every one of its read waits is an indirect draw reading its arguments,
which a DMA copy or label queued behind the compute runs writes. The game builds draw
arguments on the GPU. These are true read-after-write orders: the draw's request needs its
count, and for its vertex streams' reach, its index range. Only executing the indirect draw on
the device from the guest's own buffer would remove them, and then every stream such a draw
reads would have to be bound in place. That is a change of how a draw is built, not a wait
rule.

**The run limit's waits** (525) are oldest-run waits of about the runs' device time.

**Binding thread.** Its waits are draws reading vertex bytes a dispatch had just stored
(skinning): real orders, waited off the command thread since R3.

**Size.** On the merged tree with R3, the cutscene's settles are 100 to 130 ms in 10 s (about
1 to 1.3 %) and the command thread's drains and waits 1.7 to 1.8 µs a draw. Nothing in this
breakdown would move the cutscene's frame rate. **R12 is closed with no change.** Executing
indirect draws on the device is recorded as a possible later item.

### R6: already in the tree, nothing to build

Lane dispatches already store into device-local scratch and copy back, rather than into
imported host memory. `platform/wave_lane_copy_plan.rs` `copy_plan_for`, from FLWIN rounds 1
and 2 (C2, C7 `45984886`), copies on a discrete card every range that:

- fits the limits: up to 8 MiB a range, 32 MiB a dispatch;
- aliases no other range of the dispatch;
- if stored, is at most 64 KiB per workgroup the dispatch runs.

That is the reference's design, with a byte limit per workgroup where the reference uses a
workgroup count. First Light's skinning dispatch (198 groups, 152 KiB stored) is already
copied. Nothing is left to build, and no A/B is run.

### R11: nothing to change on First Light

- **(a)** No run of this round has a "goes to the wave model" line. Every First Light compute
  program takes the lane path, so the wave model's software `v_fma_f64` never runs for this
  title. Its two wrong lanes (FLWIN-STALL) stay a known defect of the wave model alone.
- **(b)** The RTX 5090's subgroups are fixed at 32, so pinning `requiredSubgroupSize` cannot
  change anything here. It matters only on a device whose default size is not 32 (RDNA). That
  device today fails `subgroups::of_32` and turns the subgroup features off. Pinning the size
  would let such a device use them, which is portability work. Not built in this round, whose
  goal is First Light's frame rate.

### R8: the stalls are not detiling

`play.py stalls` over the `fine` run (base host, whole run) splits the frames over 100 ms by
their dominant phase:

| Dominant phase | Frames | What their reads are |
|---|---|---|
| the reads phase | 80 | looks 2,306 ms, descriptor reads 1,823 ms, buffer reads 298 ms, textures 631 MB in 80 ms |
| outside a submit | 9 | textures 286 MB in 182 ms |
| captures, present, programs | 19 | — |

- Texture bytes are read fast, and the stall frames are spent in the write-watch looks and
  descriptor reads. R5c targets those.
- A GPU detiler would take only part of the 182 ms "outside submit" frames' texture work.
- R8 is not built. If the stalls remain after R5c, it is the item to measure next.

### Picture and final state

**Picture.** Run pic-final on bus 02 used the branch's final host: `56458f3a` code, with R7
and the R12 diagnostic, relinked into `games\FirstLight` (exe `c5d6eea5`).

- Its sheet was read against r5b-3 (bus 04, a host without R7). They show the same title,
  boat shots (Shane and Fetch: faces whole and textured, hair), the pier (torch light,
  LIGHTSPEED boat, buoys) and the HUD. Nothing is missing, stale or misplaced.
- No refusal and no device fault. The one "refused" line is the presentation's normal close.
- The run ends at step 117 of 175 at the 240 s limit, as every run of this round does.

`games\FirstLight` stays relinked with that host, and the round's run folders are deleted.

### Round 3: where it stands

| Item | What | Result | In the branch |
|---|---|---|---|
| R5 profile | where the binding thread's 13.2 µs go | the batched write-watch look 57 %, byte copies 13 % | doc |
| R5a | the look path without per-draw vectors | neutral (−0.4 µs a draw, fps equal) | reverted `ac079498` |
| R5c, R5c' | unchanged answers kept across draws | exact, but slower (+0.6 to 0.8 µs a draw) | reverted `323998e4` |
| R5b | kept storage buffers in device memory | neutral | reverted `56458f3a` |
| R6 | dense device outputs for dispatches | already built (FLWIN C2/C7) | — |
| R7 | skip unchanged pipeline, scissor, blend in a pass | title +1 to 2 fps, rest equal | **kept** `8abd1772` |
| R8 | GPU detile | stalls are looks and descriptor reads, not detile | not built |
| R11 | `v_fma_f64`, subgroup pin | no wave-model program on First Light; subgroups fixed at 32 | not built |
| R12 | the cutscene's compute waits | indirect draws reading GPU-built arguments; about 1 % of the cutscene | diagnostic kept `c72418ce` |

**What is left between the heavy pier's 20 to 22 fps and 60.** The frame is the binding
thread: 11.8 to 12 µs a draw of reads and 1.7 µs of binds, at about 2,200 to 2,800 draws. Of
its reads, the batched write-watch look is the largest part.

- Every cheaper look this round was tried and lost: fewer vectors, kept answers, fewer
  copies. What a look costs is the tracker's report per range under its lock, and the
  stream, buffer and texture bookkeeping around it.
- The next levers are structural:
  1. **Fewer ranges looked at per draw.** Look at a texture once per frame rather than once
     per use while its pages stay armed, with the arming made by a frame-start sweep. This
     would change the look contract (docs/09 §6.2), so it needs the owner's or lead's
     decision.
  2. **Indirect draws executed on the device.** This removes the cutscene's remaining
     command-thread waits.
  3. **Splitting the binding thread's work into two pipelined stages** (looks, then reads and
     recording), each on its own thread.

  None of these is on the reference's list. Each needs its own wave.

## Round 4: the binding thread in two stages, then indirect draws (lead, 2026-12-12)

The branch was `wave-flvram`, fast-forwarded to `gameplay-60fps` at `f5c078ea`. The lead
declined lever 1 (one texture look a frame): docs/09 §6.2 rejects "unchanged" shortcuts across
draws. This round builds lever 3, then lever 2, each measured alone against a base on the same
tree.

### Plan

**L3. Two binding stages.** Each stage runs on its own thread, through its own `Lender`.

- **Stage 1, `gpu-looks`,** makes a draw's first pass (`draw_looks::look_once`):
  - the descriptor words it reads for both passes;
  - the T# set-ups;
  - the kept-texture lookups;
  - the batched write-watch look.
  
  It hands its results to stage 2 with the shell: the draw's words, set-ups and answers.
- **Stage 2, `gpu-binds`,** does the rest as today: indices, streams, bindings, kept-range
  bookkeeping, the float-pair check, the live reads, and recording.
- **The one state the stages share.** A look compares a range with the stamp its kept bytes
  have, and stage 2 sets those stamps (it keeps or shares bytes under a look's stamp). So:
  - stage 2 publishes each kept range's stamp, and each kept index range's least and greatest
    index, to a small shared index under its own lock;
  - stage 1 reads that index for its looks' stamps;
  - a stamp that moved meanwhile makes stage 2's use look by itself, as today. Stage 2 takes a
    batched answer only for exactly its range and stamp, so a stale stamp costs a lone look,
    never a wrong answer.
- **Ordering.** As FLWIN-BIND's:
  - every drain point drains stage 1 first, then stage 2;
  - both run inside the lent memory's submission;
  - both are drained at its end;
  - the command thread's recorder handle drains both before it acts.
- **Disproved if** the heavy pier's per-draw frame cost does not fall toward the larger
  stage's cost, or the lone looks from moved stamps eat the gain.

**L2. Indirect draws on the device,** if the cutscene shows a gain to take.

- A `DrawIndirect` or `DrawIndexIndirect` whose arguments a queued label or copy behind the
  compute runs writes is recorded as `vkCmdDrawIndirect` or `vkCmdDrawIndexedIndirect`, from
  the imported guest buffer.
- Its streams must then be bound in place (`Bound::Guest`), since their reach is unknown on
  the host.
- Whether that holds for First Light's indirect draws is checked first: what they bind, and
  whether their streams can be bound in place.

Measured as before:

- fps, median, p95 and p99 per window;
- frames over 250 ms;
- µs a draw per thread;
- load.

Pictures are checked on bus 02 for a kept item.

### L3: set aside, macos built it

This branch's own two-stage split was written and its unit tests passed (`0a867acf`: the looks
stage `gpu-looks`, a first pass handed through a channel, stamps published by the binding
stage). The lead stopped it before any run: the macos branch had built and kept the same
lever (BIND-FL item 1, `f4998610`). It was reverted unrun (`b9650ea4`). `gameplay-60fps` with
macos's BIND-FL, REC-FL, DEV6-FL and MOV-FL (`e0a03431`) was merged here (`7e8bb847`).

**R7 and REC-FL coexist.**

- REC-FL change 2 (equal binds skipped, last stage set pushed) was reverted on macos after the
  device hung.
- Only REC-FL change 1 is in the tree: a draw batch's submit made on a submit thread.
- In the merge, `render/record_draw.rs` binds through R7's `Pass::binding`
  (`render/pass_bound.rs`). Nothing else in `platform/render` binds a graphics pipeline or sets
  a scissor, so R7's in-pass state is the only one.

**The merged tree on Windows,** runs m4-1 to m4-4: base host `ac04957d` (= `f5c078ea`
code) against the merged host `7e8bb847`, interleaved, bus 04, load 10 to 24 %.

| Run | Host | Title fps | Cutscene fps, median, p95 | Pier fps, median (draws) | Pier µs a draw: command own, looks stage, binding reads + binds | Frames over 250 ms |
|---|---|---|---|---|---|---|
| m4-1 | base | 47.8 | 22.7, 39.9, 88.2 | 37.1, 25.0 (1,070 light) | 4.2; —; 11.0 + 1.8 | 4 |
| m4-2 | merged | (title shots shifted: 38 draws a frame) | 22.8, 36.8, 90.7 | **42.4, 21.7 (1,050 light)** | 5.6; 7.9; 8.1 + 1.6 | 8 |
| m4-3 | base | 52.6 | 21.0, 41.7, 96.3 | 22.3, 43.6 (2,154 heavy) | 4.4; —; 11.5 + 1.7 | 3 |
| m4-4 | merged | 52.5 | **26.4, 34.5, 72.0** | **46.3, 20.1 (1,054 light)** | 5.3; 7.9; 7.9 + 1.4 | 3 |

- **Light pier:** 37.1 → 42.4 and 46.3 fps; frame per 1,000 draws 23.4 → 20.7 and 19.1 ms.
  The two binding stages split the old 12.8 µs a draw into 7.9 (looks) and 7.9 to 8.1 +
  1.4 to 1.6 (reads and binds).
- **Cutscene:** 22.7 and 21.0 → 22.8 and 26.4 fps; p95 88 to 96 → 72 to 91 ms.
- **Heavy pier:** no merged run reached it. The light pier's per-draw numbers say it would be
  set by the binding stage at about 9.5 µs a draw [inferred].
- **Risk seen:** m4-2 had 8 frames over 250 ms and a 2.2 s cutscene frame, against 3 to 4
  elsewhere. Its title shots came out shifted (the movies' new order, MOV-FL, moves the title
  route). m4-4 has neither. It is noted, not chased: one run of two.
- The dispatch timer rose from 29 to 34 µs to 40 to 69 µs a dispatch. That is
  DEV6-FL's split lighting kernel (more, shorter dispatches) and the binding stages' share of
  the CPU [inferred].

### L2: not built: nothing in the cutscene to take

- **Size.** On the merged tree the cutscene's wave settles, which include the command thread's
  waits for indirect arguments, are 132 to 133 ms in 10 s (1.3 %). R12's breakdown put the
  indirect draws' reads at about half of the command thread's retirements. Executing them on
  the device would take at most about 0.7 % of the cutscene's command thread, which is not on
  its critical path (it waits on the binding stages).
- **Cost.** A First Light indirect draw's arguments do more than count:
  - they write the base vertex and first instance into user-data registers
    (`executor/draws.rs` `indirect_draw`), which the translated programs read as SGPRs;
  - a zero count skips the draw;
  - the index range sets every stream's reach.
  
  Executing them on the device needs the programs to take those values from
  `BaseVertex`/`BaseInstance`, and every stream such a draw reads bound in place. That is a
  translator and request change for well under 1 %.
- macos BIND-FL reached the same verdict for the pier.
- **Not built.** It is listed for the cutscene only if a later profile puts it on the
  critical path.

## Round 5: the three open issues (lead, 2026-12-12)

Worktree `D:\Projects\psxrs-flfix`, branch `wave-flfix` from `gameplay-60fps` at `ebe7cee0`.
Same rules and grants. Each issue is fixed, not only diagnosed, in this order.

### Plan

**F1. The dispatch cost (29 to 34 → 40 to 69 µs a dispatch since the macos merge).**

- The suspect is DEV6-FL's lighting-kernel cut. A cut module's dispatch is two dispatches
  over the same bindings and a 1 GiB group-memory buffer
  (`renderer/compute_lane_cut.rs`).
- **A/B on one host,** the merged `ebe7cee0`, with `PSXRS_DIAG_NO_CUT=1` (every module whole)
  against the default, interleaved twice. Compare the dispatch timer, the wave runs' device
  time, the cutscene and the pier.
- **If the cut costs more than it saves on Windows,** it does not apply here: off by default
  on a discrete card with its own memory, kept where it was measured (the Mac's unified
  memory). This gets its own commit and a unit test for the choice.
- **If the cut is not the cause,** the counters split the dispatch timer by what changed:
  the binding stages' drains at a dispatch, REC-FL's submit thread. The fix follows from
  what they name.

**F2. The heavy pier on the merged tree.**

- The same runs give heavy-pier windows when the route reaches the heavy state (2,200+ draws
  a frame); more runs are added until two of each host do.
- Measure each stage's µs a draw.
- If the reads stage (about 9.5 µs a draw on the light pier) sets the frame, cdb samples of
  `gpu-binds` in a heavy window name what to fix, and it is fixed and measured.

**F3. The long frames** (m4-2: a 2.2 s cutscene frame and 8 frames over 250 ms).

- Every run of F1 and F2 is checked for frames over 250 ms with `play.py stalls`, which gives
  each one's dominant phase.
- A frame over 1 s that repeats is reproduced on its own with the stall's diagnostics. Its
  cause is fixed and measured by the count of long frames over the same runs.

Measured as before: fps, median, p95, p99 per window; frames over 250 ms; µs a draw per stage;
the dispatch timer; load. A kept change's picture is checked on bus 02.

### F1 first A/B: the lighting cut is not the cause, and it gains in the cutscene

Runs nocut1, cut1, nocut2 and cut2: the merged `ebe7cee0` host, interleaved, with
`PSXRS_DIAG_NO_CUT=1` (no cut) against the default (cut). Load was 9 to 36 %, except cut2, where
the machine went to 75 to 99 % from 105 s on (another agent's builds). Its cutscene's last third
and its pier are starved, so they are not compared.

| Run | Cut | Cutscene fps (dispatch µs) | Pier fps (draws), dispatch µs | Pier µs a draw: looks; reads + binds |
|---|---|---|---|---|
| nocut1 | off | 24.5 (41.5) | 23.8 (2,559 heavy), 63.8 | 8.8; 8.0 + 1.7 |
| cut1 | on | **26.3** (43.2) | 39.0 (1,287), 67.1 | 7.9; 7.8 + 1.6 |
| nocut2 | off | 24.4 (42.7) | 27.2 (2,060 heavy), 63.3 | 9.0; 8.3 + 1.7 |
| cut2 | on | 19.1 (49.5, starved) | starved | — |

- **The dispatch timer is 63 to 67 µs at the pier with or without the cut,** so the cut is
  not what raised it.
- **The cutscene is about +1.8 fps with the cut,** so the cut stays.
- **What the dispatch timer holds now.** The binding stages' drain at each dispatch
  (`binds.drain("a dispatch")`). At the pier the `bind drains:` lines give 506 to 613 drains
  at dispatches a 10 s, waiting 537 to 635 ms, over 40,000 dispatches. That is 13 to 16 µs a
  dispatch of waiting for the binding stages to finish the draws queued before it: their
  backlog, met at the dispatch.
- About half the rise from 29 to 34 µs is therefore not the dispatch's own work. The rest is
  measured against WAIT-FL's submission changes below.

### A hang at about 97 s (profile run `prof`, base host)

- The player's frames stopped at 3,707 (about 97 s) and never resumed: GPU 0 %, the control
  pipe unanswered.
- The harness quit it at 129 s. The presentation could not detach within 20 s, and the
  process ended by its handle (exit `0xC0000409`).
- Machine load was 75 to 81 % at the time, from another agent's builds.
- No stack was taken: the process was gone when it was looked at.
- From here on every run goes through a catcher that samples the player's threads with cdb
  the moment it stops answering (`ab2.sh`). F3 reproduces it with that.

### WAIT-FL's hold and join on Windows: both cost; neither is reverted on this branch

**Setup.** `gameplay-60fps` with macos WAIT-FL and the Windows movie decoder was merged here
(`cd41935f`). Three hosts, two of them scratch builds on a detached HEAD that are not on this
branch (the lead's instruction):

- **mw:** the merged tree (join `1e399912` and hold `2a13ce5d`);
- **nohold:** `2a13ce5d` reverted (join only);
- **nojoin:** both reverted (neither).

**Runs w-1 to w-6:** two rotations mw, nohold, nojoin, bus 04, load 14 to 25 %. Every
run's pier reached the same state (1,274 to 1,323 draws a frame). The title now plays its
movie (2 draws a frame), so it is not compared.

| Host | Cutscene fps | Pier fps, median ms | Pier buffer-end waits, ms in 10 s | Dispatch µs (pier) | Pier µs a draw: looks; reads + binds |
|---|---|---|---|---|---|
| mw (join + hold) | 25.1, 25.0 | 29.4, 29.7; 33.4, 32.9 | 129, 140 | 47.7, 47.9 | 11.3, 11.1; 10.8 + 1.7 |
| nohold (join) | 26.2, 25.9 | 30.9, 31.4; 32.4, 31.6 | 25, 29 | 43.6, 43.5 | 10.6, 10.6; 10.1 + 1.7 |
| nojoin (neither) | 25.9, 26.0 | **31.8, 32.2; 31.7, 31.0** | 4, 3 | 44.0, 43.7 | 10.0, 10.3; 10.0 + 1.7 |

- **The 1 ms hold costs on Windows.**
  - The pier: −1.5 fps, about −5 %.
  - The cutscene: −1 fps.
  - The command thread's buffer-end waits rise from 25 to 29 ms to 129 to 140 ms in 10 s.
  - NVIDIA's submits are cheap, as the macos lead feared, so holding a run 1 ms only delays
    the batch after it.
- **The join costs a little more at the pier.** Pier −0.9 fps without the hold; cutscene
  equal; buffer-end waits 25 to 29 → 3 to 4 ms.
- **Best on Windows: neither,** +2.5 fps (+8 %) at the pier against the merged tree.
- Frames over 250 ms are 8 to 12 a run on every host, at the same moments, so WAIT-FL has no
  part in the long frames.
- **WAIT-FL explains about 4 µs of the dispatch timer's rise** (47.7 to 47.9 → 43.5 to
  44.0 µs), its waits at a buffer's end and at the run hold. With F1's 13 to 16 µs of binding
  drains, that leaves the dispatch at about 28 to 31 µs of its own work, the pre-merge cost.
- **Not reverted on `wave-flfix`.** The lead relays this to macos first, since FEED-FL is
  built on the same files.

### F2 and F3: what the samples inside the long frames and at the pier show

**Profile p1** (merged host `cd41935f`, cdb samples at fixed times) and **catch run c1** (a
cdb sample whenever the frame rows stop for 0.6 s). Both ran with the hang catcher. The hang
did not repeat in either run, nor in w-1 to w-6.

**F2: the binding stages wait on the wave flight's lock.**

- Of 18 busy `gpu-binds` samples at the pier, 5 wait for `WaveFlight::lock`.
- In each of those 5, `gpu-commands` waits for the same lock. The holder is `gpu-looks`,
  inside `WaveStream::retire` → `retire_now` → `Commands::wait_sent`: a look whose range a
  run in flight stores, waiting for the device to finish the runs **while holding the lock**.
- The waiting stage's own access may not touch those runs at all. Every other thread's
  hazard check queues behind one stage's wait for the device.

**F3: the long frames.**

- **Start-up frame,** about 2.0 to 2.7 s, at 18 to 23 s after the title movie:
  - `gpu-commands` detiles a compute image's levels on the CPU (`wave_texels::detiled` →
    `Surface::read_level`, already banded on 8 threads);
  - `gpu-import-ahead` makes its first big imports (`NtGdiDdDDICreateAllocation`);
  - the frame row: reads 518 ms (268 MB of textures in 193 ms).
  
  This is the level's first load.
- **A 5.4 s frame at 66.9 s,** seen once (c1):
  - the recorder thread (named `gpu-commands`) is in `Image::with_parts_in` for a new render
    target (`RenderDevice::ensure_targets`), blocked on an SRW lock inside `nvoglv64`;
  - a driver worker thread of its own is running;
  - every renderer stage is idle, and the command thread drains them.
  
  It is the driver's own work behind a lock our image creation needs. Not caught in the other
  runs.
- **The cutscene's loading frame,** about 1.1 to 1.4 s at 115 to 123 s: reads 693 to 749 ms
  in the frame row. The sample landed after it ended.
- **Shot changes:** 0.8 s at about 129 s and 0.5 s at about 171 s, as in round 4: the compute
  burst (FLWIN-STALL).

### F2 fix: wait for the runs without the flight's lock (`35de5582`)

**The change.** `WaveFlight::before_host` (`platform/wave_flight.rs`) still sends the runs
under the lock. It now waits for the device without the lock, then retires under it before
the access goes on, so the write watch hears of their writes first.

**Runs lk-1 to lk-4,** merged host `cd41935f` against the change, bus 04, interleaved,
load 14 to 19 %:

| Host | Cutscene fps | Pier fps (draws) | Binding reads µs a draw | Looks µs a draw | Command programs µs a draw | Buffer-end waits, ms in 10 s |
|---|---|---|---|---|---|---|
| merged | 25.2, 25.2 | 30.2 (1,289), 29.7 (1,301) | 10.5, 10.4 | 11.0, 11.1 | 6.8, 7.0 | 142, 134 |
| change | 25.3, 25.2 | 30.0 (1,310), 30.0 (1,301) | **8.1, 7.9** | 11.0, 10.9 | **4.6, 4.6** | 1,409, 1,421 |

- **The stages.** The binding stage's reads fall 2.5 µs a draw (−24 %), and the command
  thread's programs 2.3 µs.
- **The frame rate is equal,** at the same draws.
- Frames over 250 ms: 8 a run on both hosts, at the same moments.
- **Picture:** the sheets of lk-3 and lk-4 show the same title, the films (now playing), the
  cutscene faces and the pier. Nothing is missing.

**Why the frame did not move.** Since the films play, 175 to 235 s is the in-engine cutscene
(about 1,300 draws), not the pier. The summary over 195 to 235 s (lk-2):

| What | Share of the window |
|---|---|
| looks stage busy | 39 % |
| reads stage busy | 30 % |
| wave runs on the device | 27 % |
| draw batches on the device | 24 % |
| full batches' waits | 10 s of 40 |

- No stage is saturated. The title keeps one frame in flight, and the frame is the CPU's
  work then the device's, one after the other.
- The waits the lock used to hide moved to the command thread's buffer end (134 → 1,409 ms
  in 10 s), which is also off the frame's path.
- The pier proper was measured next.

**The pier proper, runs hv-1 to hv-4,** 340 s each, the same hosts. Since the films play, the
pier's gameplay is at 240 to 335 s.

| Run | Host | Late-window fps, median (draws) | Looks µs a draw | Reads + binds µs a draw | Load |
|---|---|---|---|---|---|
| hv-1 | merged | 40.8, 22.9 ms (1,068 light) | 8.5 | 8.6 + 1.6 | 21 % |
| hv-2 | change | 39.5, 23.3 ms (1,054 light) | 8.8 | 7.8 + 1.6 | 21 % |
| hv-3 | merged | 36.5, 25.6 ms (1,046 light) | 9.9 | 10.2 + 1.9 | 48 % (another agent's build) |
| hv-4 | change | **23.1, 40.2 ms (2,580 heavy)** | 9.0 | 8.0 + 1.7 | 22 % |

- **Light pier:** 39.5 fps with the change, against 40.8 (and 36.5 under load) without. No
  gain.
- **Heavy pier:** reached once (hv-4, with the change), at **23.1 fps**, 15.6 µs of frame a
  draw. Each stage costs about 9 to 9.7 µs a draw there. Even the slower stage (2,580 × 9.7
  µs ≈ 25 ms) is less than the frame (40 ms), so the heavy pier is not set by a binding
  stage either. It is the CPU-then-device chain of the one frame in flight, as at the middle
  pier.
- **F2's change is disproved and reverted (`179ff045`):** the stages' cost fell, but no
  frame rate moved.

**F2 result.** On the merged tree the heavy pier runs at 23 fps (it was 20 to 22 in round 4),
and neither binding stage sets its frame. What sets it is the frame's serial chain: the title
waits for each frame's end of pipe before it builds the next, so the CPU's work and the
device's do not overlap across frames.

### FEED-FL merged (`666951c2`): Windows matches "neither", no regression

**Runs fd-1 to fd-6,** 340 s, bus 04, interleaved twice, load 14 to 25 %:

- **pre:** `309ebe2d`, the head before the merge (code = the merged `cd41935f`, WAIT-FL on);
- **post:** `666951c2`, after the merge;
- **nojoin:** the "neither" scratch host from the WAIT-FL A/B.

| Run | Host | Cutscene fps | Pier fps, median (draws) | Late fps, median (draws) | Buffer-end waits (pier, ms in 10 s) | Dispatch µs (pier) |
|---|---|---|---|---|---|---|
| fd-1 | pre | 25.0 | 29.9, 32.8 (1,273) | 39.7, 23.5 (1,062) | 150 | 49.0 |
| fd-2 | post | 25.9 | **32.6, 30.3 (1,271)** | **42.9, 21.6 (1,067)** | 4 | 42.7 |
| fd-3 | nojoin | 25.9 | 25.7 (1,763) | 24.2, 37.9 (2,569 heavy) | 3 | 41.0 |
| fd-4 | pre | 25.1 | 29.6, 33.1 (1,296) | 39.2, 23.8 (1,067) | 137 | 47.9 |
| fd-5 | post | 26.0 | **32.6, 30.4 (1,278)** | **42.6, 21.7 (1,062)** | 4 | 43.1 |
| fd-6 | nojoin | device lost at about 30 s (below) | — | — | — | — |

- **The merged tree is the "neither" result,** with no regression:
  - the about-1,300-draw window: 32.6 fps, against 31.8 and 32.2 for "neither" in w-3 and
    w-6;
  - against the head before the merge: +2.7 to 3.0 fps (+9 to 10 %);
  - the light pier: +3.2 to 3.4 fps;
  - the cutscene: +0.9 fps.
- Buffer-end waits fall back to 4 ms in 10 s, and the dispatch timer to 42.7 to 43.1 µs.
- Frames over 250 ms: 8 a run on both hosts, at the same moments.
- **The heavy pier with neither:** fd-3 reached it at 24.2 fps (2,569 draws). Round 4's heavy
  pier was 20 to 22 fps; the lock change's hv-4 was 23.1.

**A device loss (fd-6, "nojoin" scratch host).**

- The title movie played, then fps fell to 1 at 20 s, the device sat at 100 % busy at 30 s,
  and the log reads `device lost at fence wait` (a fault address `0x201096520`, precision
  `0x10`).
- After the loss, `gpu bind` refused "a draw reads 0x21dfe000 bytes at 0x848022000; binding
  7": the 542 MiB V# of FLWIN round 1, now as a consequence of the loss.
- The catcher's cdb could not attach (the process was exiting).
- It is the first device loss of this reference work. F3 reproduces it next, on the merged
  head.

### Movies on Windows (lead's question): refused, no decoder

**They do not play.** Windows has no video decoder: `os/src/services/platform/videodec_gone.rs`
refuses to create one ("only the macOS VideoToolbox decoder exists"), and
`sceVideodecCreateDecoder` answers the title with the console's own failure. That has been so
since M6 (`d6fb5e1c7`, 2026-12-08), before every Windows base of this reference work.

**What run nocut1-1 shows** (`ebe7cee0` host, 240 s):

- The title opens `art/movies/cutscene/splash_america.bsf` once and `v_int_therapy.bsf` once:
  the intro and the first cutscene. Each is given up at its decoder's refusal, and the screen
  shows what the title draws without the movie (the black "loading" shot at 75 s).
- It opens `art/movies/tv/tv_default_feed_2x2.bsf` **3,386 times**, about every 100 ms from
  about 95 s on: the in-world TV feed retrying its movie after each refused decoder.
- The log has no refusal line for these. The refusal is the title's own error code, so
  nothing stops and nothing is printed.

**What is missing:** a Windows `VideoDecoderHost` (H.264 access units in, NV12 frames out in
display order) behind `os::videodec`, as macOS's VideoToolbox arm is. Media Foundation's H.264
decoder is the platform's own. Not built in this round.

**The title-shot shift is not from this path.**

- The refusal is the same on every Windows host since 12-08: the base `ac04957d` and the
  merged `7e8bb847` alike.
- MOV-FL's change to how `sceVideodecFlush` reads its arguments is reached only with a
  decoder, which Windows never creates.
- Only one merged run of two (m4-2) had its title shots shifted; m4-4 had none. It is the
  route's own timing variance [inferred]. The TV feed's 10 opens a second are file opens on
  the title's thread, the same on every host.

### The device loss on the merged head: a shader timeout, not a memory fault

**Runs:** dl-1 to dl-3, c2, mpd1, mpn1 (merged head `666951c2`, 240 to 340 s each): no
loss. mpd2 and mpn2 (the same host, back to back, 13:37 and 13:38): **both lost the device**,
at 27 s and 20.5 s. With fd-6 (13:09, the nojoin scratch host), three losses in about 20 runs
since the Windows movie decoder (`c301e3301`) entered the tree. None in the rounds 2 to 4 runs
before it.

**What each loss shows:**

- The title's splash movie plays (1 to 13 s); the title world loads (the 2 s frame at about
  18 s); then fps falls to 5 with the card at 100 % (clean runs: 60 fps and 33 to 60 % busy at
  20 s).
- Windows' System log: `nvlddmkm` event 153 ("error occurred on GPUID 400", bus 04) every
  second for 3 s, then event 4101, "display driver stopped responding and has successfully
  recovered": a **timeout detection and recovery**, the same at 13:10:24 (fd-6) and 13:38:14
  (mpd2).
- `VK_EXT_device_fault` reports one address each time, of type **instruction pointer
  unknown**, precision 0x10: `0x201096520` (fd-6), `0x2010d9fd0` (mpd2), `0x2010b8d50` (mpn2).
  That type is the program counter of a shader that was running when the device was lost, not
  a read, write or execute fault. No memory-fault record was given in any of the three.
- The three addresses lie within 280 KiB of each other: the same region of shader code each
  time [inferred: the same program or a few programs of one pass].
- What follows the loss is a consequence: `fence wait failed with VkResult -4`, then the bind
  refusals ("a draw reads 0x21dfe000 bytes at 0x848022000; binding 7") as the title reads
  buffers the lost device never wrote.

**So:** a runaway or very long shader at the first title-world frames after the splash
movie, long enough for Windows to reset the card; not a memory fault [inferred from the fault
type, the TDR and the 100 % busy card; which program is not yet known].

**Which draw or dispatch: not caught.** 14 runs with the draw trace on the merged head
(tr1 to tr4 with `PSXRS_DIAG_BATCH_SYNC`, tr5 to tr8 the trace alone, tr9 to tr14 the trace
from 14 s on with `PSXRS_DIAG_AT=14:60000`) did not reproduce it. The trace's own cost moves
the timing (CPU load 20 to 70 % against 11 %). The catcher's cdb could not attach to either
loss (the process was already exiting). The programs the title world runs then are the same in
the clean trace runs: the light-list compute `929b8015` (groups 2 to 198) and some
single-group programs, one wave pipeline made at its first dispatch at 17.6 to 18.4 s in every
run, lost or not.

**Next:** a cheaper record that survives the loss: the last batch's programs kept in memory
and printed by the device-fault report itself, with no per-draw printing. Not built in this
round; the lead decides whether it is the next row.

### F3 on the merged head: the long frames are loads; freeing off the thread disproved

**Where they fall** (c2, the catcher on the merged head, cdb at each frame over 300 ms): the
same moments on every host and run: about 18 s (1.9 to 2.3 s), 115 s (1.1 to 1.7 s), 129 s
(0.7 to 0.9 s), 150 s (0.3 to 0.5 s), 170 s (0.5 to 0.6 s), each a load in the title (files
opened on its thread at those moments, the frames' 3 submits).

**What their columns and samples show:**

- The 18 s frame: 2.1 to 2.5 s, of which the renderer's timers hold about 0.6 s (reads 0.43 s,
  268 MB of textures read in 0.17 s, programs 0.05 s, looks 0.04 s). Batch waits are under
  1 ms: it is not the device. The rest is outside the GPU threads' timers: the title's own
  loading in the lift image's process [inferred: the samples are of the player's process and
  show its GPU threads idle or freeing].
- The 115 s frame: reads 0.47 to 0.71 s (looks 0.11 to 0.13 s, 216 MB of textures), batch
  waits 0.07 to 0.09 s.
- Samples inside them: `gpu-commands` freeing device memory (`NtGdiDdDDIDestroyAllocation2`
  from the uploads' `release_done`, `NtGdiDdDDIFreeGpuVirtualAddress` from an image's drop),
  `ReleaseTextures` dropping images, `gpu-binds` in mimalloc's purge (`ZwFreeVirtualMemory`),
  and CPU detiling (`tiling::layout::Surface::band`) at 19 s.

**Two fixes measured, neither kept:**

| Change | Runs | 18 s frame (ms) | 115 s frame (ms) | Frames over 250 ms |
|---|---|---|---|---|
| merged head | rp1-1, rp1-3 | 2,091, 2,127 | 1,321, 1,395 | 9, 8 |
| images and staging dropped on a thread of their own | rp1-2, rp1-4 | 1,983, 2,154 | 1,234, 1,661 | 9, 8 |
| merged head | mpd1 | 2,288 | 1,256 | 14 |
| mimalloc purges off (`MIMALLOC_PURGE_DELAY=-1`) | mpn1 | 1,914 | 1,138 | 8 |

- The reaper thread (uploads' kept staging buffers and images, and a finished batch's
  textures, dropped in order on `gpu-reaper`) moved nothing past the run-to-run spread; the
  pier and cutscene fps were the same. Removed, not committed.
- The purge setting: one pair only, inside the spread of the rp1 runs (1.9 to 2.2 s). Its
  second pair was lost to the device losses above. Not pursued.

**So:** the long frames are the title's loads. The freeing the samples showed is a part of
them, not their cause. What is left on the renderer's side is the reads of a load's textures
(0.4 to 0.7 s a load); the rest is the title's own load time [inferred], which a console also
shows as a loading frame.

### The device loss named: one 13-draw shadow batch after the splash, no loop in it

**The record** (`2f177c1a`, `2dfe9193`, then the per-draw counts): always on. Each pipeline
a command buffer binds is noted, with a dispatch's module key, guest program and groups, and
a draw's vertex and pixel modules (a hash of their SPIR-V), count and instances. Each
submission keeps its command buffer's last 48 of these, and its place in the queue once
`vkQueueSubmit` has taken it. On `ERROR_DEVICE_LOST` the last 24 submissions are printed
after the device fault report, in the queue's order. A submission whose fence was seen
signalled is finished, and with it every submission before it on the queue (a fence's
signal covers all earlier work in submission order). With `PSXRS_DIAG_SHADER_SPIRV` each draw
module is also written under the name the report gives it.

**Plain runs on bus 04, 45 to 60 s each (merged head plus the record):**

| Record | Runs | Losses |
|---|---|---|
| pipeline binds only | lo1 to lo9, lo21 to lo29 | lo9, lo29 |
| every draw (one lock a draw) | lo41 to lo80 | **none in 40** |
| pipeline binds, plus each draw's counts at its bind | lo81 to lo93 | lo93 |

Every draw under the record's lock hid the loss: 0 in 40 runs, where about 1 in 10 is
expected (a chance of about 1 % [inferred]). So the loss needs the recorder's timing as it is,
which makes it a race on the host's side, not a fixed property of a shader [inferred].

**All three reports name the same place.**

- The queue held, in order:
  - five lane submissions (`a16fa93a`, `4f62c46c` twice, `929b8015` as 2 and 68 dispatches);
  - one lane submission `d7fe6238`, **finished**;
  - then one draw batch of 13 draws, **not finished**;
  - then a 5-draw batch, not finished (on the queue in lo93, not yet in lo29).
- Since `d7fe6238`'s submission finished, everything before it finished: no lane or wave
  dispatch was running. **The device was in the 13-draw batch** or the 5-draw one after it.
- The 13 draws, the same each time (lo93's counts):
  - 2 of vertex `df12508f` with pixel `dfefec4a`, 3 vertices each (a full-screen triangle);
  - **7 of vertex `67899446` with pixel `40e45257`: 35,136, 10,092, 6,219, 6,921, 6,990,
    5,286 and 13,809 vertices**, two pipelines alternating;
  - 1 of `df12508f` with `0a946e5b`, 3 vertices;
  - 3 of `d45e5495` with `cc9b7844`: 246, 18 and 504 × 2 vertices.
- **No module of the batch has a loop:** none of the seven has an `OpLoopMerge`
  (disassembled from the run's dump). Neither does the 5-draw batch's pixel side. So it is
  not ISSREF gap 6 (a vertex-stage loop), and not a lane or wave program.
- No draw is large: the most is 35,136 vertices, one instance.
- `67899446` is guest vertex program `506f6d8a` or `fb2b730d` (the same SPIR-V). It is 1,580
  lines with no loop. It reads three storage buffers and three `vec4` inputs, a skinned
  mesh's shape, under a 38-line pixel program: a depth or shadow pass [inferred].

**What fits [inferred]:** a draw with no loop and an ordinary count can still run for
seconds when its positions are garbage. The skinned draws' 35,000-vertex triangles, spread
across a whole shadow target each, would do it. That would happen if one of their storage
buffers (the bone matrices) held what the guest had not written yet. The timing-dependence
points that way, as does the 100 % busy card for seconds before the reset.

**Next (not done):**

- A bisect that needs about 30 runs an arm: `PSXRS_DIAG_SKIP_VERTEX=506f6d8a,fb2b730d`
  against unset, to confirm the skinned draws.
- Then which of their three buffers is read before it is written.
- The movie A/B (`PSXRS_VIDEODEC=0`, `bb4b6172`) against unset, with the record on, so a
  loss in either arm names its batch.

**A fourth loss** (ldoff1, below, the issref scratch host with late dispatch off): the same
13-draw batch with the same counts, 27 s in. No submission was seen finished in that report,
so it names the batch only as the last one on the queue.

### ISSREF 8b (late dispatch) on Windows: it loses here too

**Host:** a scratch merge of this branch's head with `origin/issref` at `0d6b50c9` (8b with
`c1c1a96b`'s fix, off by default; wave-flhook's `61e2af7e` included). It was built in a scratch
worktree and deleted after. **Runs:** 340 s, bus 04, interleaved:
`PSXRS_LATE_DISPATCH` unset, then `=1`, then unset, then `=1`.

| Run | Late dispatch | Cutscene fps | Pier fps (draws) | Late fps (draws) | Dispatch µs | Bind waits µs/draw (pier) |
|---|---|---|---|---|---|---|
| ldoff1 | off | device lost at 27 s (above) | — | — | — | — |
| ldon1 | on | 25.7 | 31.8 (1,310) | 41.2 (1,049) | 1.6 | 11.1 |
| ldoff2 | off | 26.1 | **33.3** (1,299) | **43.3** (1,062) | 39.0 | 3.2 |
| ldon2 | on | 25.9 | 24.5 (1,809, heavy pier) | 23.3 (2,628, heavy) | 1.6 | 9.4 |

- The dispatch timer falls from 39 to 43 µs to 1.6 µs: the command thread no longer drains.
- The wait moves to the binding stages: bind waits go from 3 to 11 µs a draw.
- On the comparable pair (ldon1 against ldoff2, the same light pier): **on is 1.5 fps slower at
  the pier (−4.5 %), 2.1 slower in the late window, 0.4 in the cutscene.** That matches the
  Mac (38.9 against 47 to 50 ms).
- ldon2 took the heavy pier (route variance), so it is not comparable.
- No device loss with 8b on (2 runs). The one loss was with it off, and it is this round's
  known loss, not 8b's.
- **Verdict: keep it off on Windows too.**
