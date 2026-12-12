# ISSREF: what an outside Mac port of Second Son does that psxrs does not

**Reference licence: GPL-2.0-or-later** (`iss_mac_port/port/LICENSE`, GPL v2 text; `README.md`
"License: GPL-2.0-or-later (as iss_pc and shadPS4)"). psxrs is MIT. Its MoltenVK patches
(`port/scripts/macos/patches/*.patch`) are changes to MoltenVK (Apache-2.0) but are published in
this GPL repository.

**How this plan ports.** The lead's later notes asked for straight ports of working
functionality, first with the licence's obligations, then without them, psxrs staying MIT. A
line-for-line translation of GPL-2 code into an MIT program that is then distributed without the
GPL's terms would break the reference's licence, so this plan does not do that. Each item instead
names the reference file and function whose **behaviour** psxrs reproduces in its own Rust
(and, where the change is in MoltenVK, in a MoltenVK patch psxrs writes itself), with the same
switches, conditions and measurements. If the owner wants the reference's code itself, the
choices are psxrs distributed under GPL-2-or-later, or the reference author's permission; that is
the owner's decision, listed under Questions. No psxrs source comment names the reference
(AGENTS.md rule); this doc may.

Worktree `/Users/chris/Projects/psxrs-issref`, branch `issref` from `macos` at `04819695`.
Reference cloned read-only to `/Users/chris/Projects/iss_mac_port` at `5f1513a` (not built, not
run). Nothing was run on psxrs either: every psxrs number below is from the ledger and wave docs.
**[inferred]** marks a statement reasoned out, not read.

## 1. What the reference is

inFAMOUS Second Son (CUSA00223 / CUSA00004, update 1.07) on Apple silicon; a macOS fork of
`HayatoG/iss_pc` (`README.md`, `AGENTS.md` "What this is"). Only Second Son: First Light
(CUSA00575) is not run by this port (the upstream `iss_pc` added First Light, `REPORT_2026-11-26`
"Neighbour repos", in its renderer v2, which this port does not use).

**Architecture: HLE plus a CPU translation, two processes.**

- Guest CPU: two paths. The shipped default since 0.3 is a static recompiler that lifts the
  eboot's x86-64 to C and compiles it on the player's Mac to arm64 (`port/native/README.md`;
  `port/native/lifter/`; `run_macos.sh` lines 200-231, `iss-native`). The fallback is the
  eboot run under Rosetta 2 inside `tlg-probe` (`port/src/probe.c`, `AGENTS.md` "What this
  is"). Native is 17-38% faster than Rosetta (`REPORT_2026-12-10` "Native vs Rosetta picture":
  truck 110 against 83, Seattle 104 against 87). This is the same approach as psxrs's `lift`
  backend.
- HLE runtime in C (`port/src/runtime_*.c`, `port/host/host_runtime.c`).
- Under Rosetta the GPU runs in a separate arm64 process `tlggpu-host` with shared rings
  (`port/host/main.c`, `port/src/gpu_process.c`; `CLAUDE.md` "Native arm64 GPU process"); in
  the native build it is one process.
- Game-specific patches of the eboot by address, each checked against the original bytes
  (`port/native/hooks.c`, `port/src/iss_perf_patches.h`, `iss_*.h`).

**Graphics: Vulkan on a patched MoltenVK 1.4.2**, not Metal directly (`AGENTS.md`;
`port/scripts/macos/build_moltenvk.sh` and 22 patches in `port/scripts/macos/patches/`). The
renderer is shadPS4's `video_core` with heavy changes (`port/gpu/shadps4/video_core`); shaders
are shadPS4's GCN to SPIR-V recompiler, then MoltenVK's SPIRV-Cross to MSL. A native Metal
renderer was assessed and declined: MoltenVK and Metal are about 10% of the busy CPU
(`port/docs/METAL_SPIKE_2026-11-18.md` "Verdict"; `REPORT_2026-12-10` "Where the CPU goes").

**Threads** (`port/docs/parallel_gpu.md` "Two-stage draw pipeline"; `vk_draw_pipe.h`): the
command processor (stage A: PM4, registers, pipeline selection) hands draws through a 16 MiB ring
to `DrawRec` (stage B: textures, buffers, targets, barriers, descriptors); `VkRecorder` records
the Vulkan commands (MoltenVK encodes there, prefill mode 2); `DrawPrep` workers prepare draws
ahead speculatively (`parallel_gpu.md` "Scaling to the available threads"); copy threads for
uploads (`TlgCopy`); a fence thread polls VkEvents (`Rasterizer::AcbFenceThread`).

**Frame rate claimed** (`README.md` "Performance"; `REPORT_2026-12-08` "Unlocked FPS"): M3 Max,
release app, native build, frame rate unlocked: 1080p Seattle 122, bridge 146, truck crash 110,
burning village 95; 1440p 67-80; 4K 37-58; 4K with MetalFX at 67% 66-78. Sustained numbers fall
about 15-20% after 3.5 minutes on a 16" M3 Max by heat (`CLAUDE.md` 2026-11-14 "SUSTAINED
NUMBERS"); "High Power" energy mode is advised (`README.md`). M1 Air 8 GB holds 30 at 33-50% render
scale. All on Second Son, M3 Max unless named; never on an M2 Ultra; never on First Light.

## 2. How it reached gameplay and its frame rate (the measured steps)

Read from `CLAUDE.md` (2026-10-27 to 2026-12-06), `AGENTS.md` "Things already found",
`port/docs/REPORT_*`, `parallel_gpu.md`, `DESIGN_*.md`. Each figure is the reference's own,
Second Son, M3 Max, interleaved A/B runs (`lib_ab.sh`, `fps_ab.sh`).

| Step | Where | Their measurement |
|---|---|---|
| Guest arena read directly by the GPU (unified memory), readbacks whose writer finished read without draining | `CLAUDE.md` 10-28 "Direct readbacks" | interior 28.5 -> 34.3 FPS |
| Deferred image readback (a 512x512 image downloaded ~330 times a second, never read by the CPU) | `CLAUDE.md` 10-28 `TLG_DEFERRED_READBACK` | interior 34 -> 43 |
| Concurrent compute encoder in MoltenVK; compute-queue dispatches unordered between the game's own sync packets | `patches/moltenvk-1.4.2-concurrent-dispatch.patch`; `vk_rasterizer.cpp` `Rasterizer::AcbUnordered` | truck 36 -> 45; turning it off later: 72.6 -> 52.8 (`CLAUDE.md` 11-13) |
| Second VkQueue for the game's compute queue, MTLFence chain in place of a shared event per command buffer | `patches/moltenvk-1.4.2-compute-queue.patch`; `CLAUDE.md` 11-09 | bridge 59.8 -> 65.3; the semaphore cost ~0.44 ms GPU idle per command buffer; **later off in native** (`native/run_native.sh` line 30: a race with two frames in flight) |
| One VkEvent per group of compute fences, polled by a thread | `vk_rasterizer.cpp` `Rasterizer::AcbFenceGroups`, `AcbFlush`, `AcbFenceThread` | truck 70.5 -> 73.1, bridge 88.0 -> 91.6 |
| Graphics fences leave with the next submission, not one submission each | `vk_rasterizer.cpp` `Rasterizer::DeferUnifiedFence` (`TLG_GFX_FENCE_BATCH`) | truck 47.4 -> 48.3, Seattle 46.4 -> 47.5 |
| MoltenVK prefill mode 2 (encode as recorded, not after submit) | `run_macos.sh` line 49; `CLAUDE.md` 11-13 | Seattle 65.0 -> 73.1, bridge 92.3 -> 97.5 |
| Passes with no attachment bounded by the scissor, not 16384x16384 | `CLAUDE.md` 11-11 `TLG_BOUND_EMPTY_PASS` | truck 47.5 -> 61.9 |
| Read-only depth barriers keep the pass | `CLAUDE.md` 11-12 `TLG_MAC_KEEP_PASS` | Seattle 53.6 -> 56.4 |
| Framebuffer fetch for decals reading their own target at their own pixel | `vk_fb_fetch.h`; `patches/moltenvk-1.4.2-framebuffer-fetch.patch`; `CLAUDE.md` 11-12 | Seattle 55.6 -> 62.1; at 1440p 62.9 -> 69.1 (`REPORT_2026-11-28`) |
| GPU kept clocked up when it is 50-98% busy | `port/host/gpu_keepalive.m` | Seattle 33 (clocked down) -> 72-74 |
| Draw-prep workers at user-initiated QoS, a reader-writer lock | `CLAUDE.md` 11-12 | bridge 85.5 -> 87.2, truck 65.6 -> 68.3 |
| Targeted drain wake-ups | `vk_draw_pipe.h` `NotifyDrain`; `CLAUDE.md` 11-14 | CPU per draw 1.85 -> 1.29 us; FPS equal |
| Fast shader math (no SignedZeroInfNanPreserve) | `CLAUDE.md` 11-16 `TLG_FAST_SHADER_MATH` | village 63.7 -> 69.7, Seattle equal |
| Lazy texture usages (lossless compression kept) | `CLAUDE.md` 11-17 `TLG_LAZY_TEXTURE_USAGE` | village 70.2 -> 73.2 |
| Two frames in flight (eboot patch) | `native/hooks.c` `native_frames_init`, `hook_frames_wait`, `hook_frames_rotate`; commit `5059f42` | truck 86.8 -> 94.3, Seattle 87.0 -> 95.0, 1440p 69.0 -> 75.7 |
| Native lifted CPU code, then FPCR.AH for x86 NaN rules | `port/native/`; `REPORT_2026-12-08` #231 | Seattle 116.1 -> 118.3 |

**Disproved there** (with numbers in the same files): two Vulkan recorders (`DESIGN_TWO_RECORDERS.md`
"Result": -1.2%, latency not throughput); a compute lane served first
(`DESIGN_ACB_LANE.md` "Result": -2%); MoltenVK fast math setting; Metal heaps; smaller batches;
holding fences until idle; a native Metal renderer for now; KosmicKrisp (about twice the GPU
time). Their limit today: the game's own one-frame wait and the recorder's latency at 1080p
(`REPORT_2026-11-26` "Causal sweep": +200 ns a recorded command costs 26%), shader and bandwidth
work at 4K (`REPORT_2026-12-08`).

## 3. Item-by-item against psxrs

psxrs at `04819695` (ledger, WAIT-FL final): pier 43.8 ms; device busy about 28 ms a frame and
idle 16.4 ms in ~0.5 ms gaps; 21.5 `vkQueueSubmit` a frame; render passes about 14.5 ms, small
dispatches' bodies about 5.3 ms, image copies about 3.05 ms of a device frame of about 26.8 ms
(DEV6-FL); no thread is full; the frame is a chain of hand-offs (WAIT-FL "What holds the frame
now").

| Area | Reference | psxrs now | Missing or different |
|---|---|---|---|
| CPU | lifted C, compiled on the Mac (`port/native/lifter`) | lifted C (`crates/translator`) | NaN rules by FPCR.AH (#231); psxrs's FP path: `translator/src/c_fp_fast.rs` |
| Driver | MoltenVK 1.4.2 built from source with 22 patches | LunarG SDK MoltenVK, unpatched (AGENTS.md) | every MoltenVK-side item below needs a psxrs-built MoltenVK |
| Encoding | prefill 2: encoded as recorded (`run_macos.sh` 49) | prefill impossible: update-after-bind on (`platform/resources/command_handoff.rs` header; `device_extensions.rs` line 98) | the feature is for PS5 kept tables only (`renderer/kept_tables.rs`) |
| Submission order | one queue, submission order; MTLFence chain where untracked | each submission waits for the one before on a timeline (`platform/queue.rs` header) | ~0.4 ms GPU idle each by the reference's measure |
| Compute | concurrent encoder, no barrier inside a guest sync stretch | serial MoltenVK encoder; a barrier after every lane dispatch (`platform/wave_lane_record.rs` line 109, `wave_batch.rs` `between`) | concurrency |
| Labels | VkEvent per flush group, polled (`AcbFenceThread`); graphics fences batched (`DeferUnifiedFence`) | landed after the batch's fence (`executor/deferred_shared.rs` `land`); a joined batch waits for the group's last fence (WAIT-FL `c2577dec`) | mid-buffer signal |
| Own-pixel target reads | framebuffer fetch (`vk_fb_fetch.h`) | a copy of the target (`platform/render/parts.rs`, `part_shown.rs`, `record_draw.rs` `prepare`) | fetch |
| Readbacks | deferred, once per image per frame (`TLG_DEFERRED_READBACK`, `TLG_READBACK_PER_FRAME`) | image dispatches settle and write back (`renderer/compute_lane_run.rs`; drain 4.6 ms a frame, WAIT-FL) | defer to a CPU reader |
| Frame pacing | eboot patch: two frames in flight | none; the guest waits on event flags and spins (WAIT-FL) | the patch, for CUSA00575 |
| GPU clock | keep-alive filler (`gpu_keepalive.m`) | none; device ~64% busy, the zone where the reference saw P13 -> P1 | measurement, then filler |
| Shader math | fast (no SignedZeroInfNanPreserve) | safe math, products as `fma(l, r, -0.0)` (`platform/driver_settings.rs`, F1) | exactness choice |
| Quad lists | indexed triangles (`TLG_MAC_QUAD_INDEX`) | expanded triangle list (`renderer/quad_list.rs`) | **already matched** |
| Stage split | stage A / stage B / recorder | command thread / `gpu-looks` / `gpu-binds` / recorder / `gpu-submit` (BIND-FL, REC-FL) | **already matched** |
| Read-only depth in a pass | kept open | depth a draw only tests keeps its copy, shared depth copy continues the pass (DEV5-FL) | **already matched** in effect |
| Two recorders / segmented encoding | disproved there | disproved here (REC-FL) | none |
| Lossless compression | storage usage dropped | colour targets have no storage usage (`platform/render/targets.rs` 113-116) | **already matched** [inferred] |

## 4. Ranked plan

Ordered by expected frame-time gain on the First Light pier. The expectation's basis is the
reference's own number on Second Son and an M3 Max; on psxrs's M2 Ultra and First Light it is
**unknown** unless a psxrs number bounds it. Every item: one commit, one walk
(`scripts/play.py firstlight-walk`), pier windows 22 to 40 median against a base walk of the
same tree, the capture sheet against the base's, `PSXRS_WATCH_CHECK=1` 0 disagreements where
memory ordering changes; kept only if the pier is shorter and the picture unchanged.

### 0. Measure the GPU's clock during walks (WP0; before any A/B)

- **Reference:** `port/host/gpu_keepalive.m` (reads the GPU P-state residency `GPUPH` through
  IOReport twice a second; when the GPU is 50-98% active for 2 s, a small compute dispatch on a
  Metal queue of its own fills the gaps; pauses 1 s in 10; off under a frame cap);
  `tools/gpu_probes/gpu_pstate.c` (the reader). `CLAUDE.md` 2026-11-13 "THE SEATTLE
  CLOCK-DOWN": a GPU about 94% busy goes P13 -> P1 in seconds and stays there at 98% busy
  (Seattle 72 -> 33 FPS); not heat, not power, Game Mode on.
- **psxrs:** no P-state reading anywhere. The device is busy about 28 of 44 ms (64%). The pier's
  unexplained "two levels" (61 and 67 ms on one binary, docs/18 WP0 row; 59.7 and 64.3,
  `acc-dev4`) and the base-to-base spreads are unexplained.
- **Change:** a diagnostic `PSXRS_DIAG_GPU_PSTATE=1` in `crates/gpu/src/services/platform/`
  (a new `gpu_pstate.rs`, IOReport through its C API in `services/platform` as all `unsafe` is):
  a `lift progress` line per window with P-state residency. Then, only if walks show a drop, a
  filler thread (new `gpu_keepalive.rs`) on its own `MTLCommandQueue` or a second VkQueue.
- **Expected:** unknown. If the clock drops, every earlier A/B is suspect and the filler is the
  largest single gain on this list (reference: x2.2 on a clocked-down Seattle).
- **Risks:** the filler takes GPU time when the GPU is full (reference: truck 74.5 -> 72.9 when
  always on, hence the 50..98% window). Keep it off under a frame cap.
- **Check:** one walk with the diagnostic; pier windows 22 to 40 against their P-state
  residency. Picture: not affected.
- **WP0** (measurement validity for WP2 to WP4).

### 1. A fence chain in place of the per-submission timeline wait (WP2)

- **Reference:** `patches/moltenvk-1.4.2-compute-queue.patch`, `MVKCommandBuffer.mm`
  (`MVK_TLG_CHAIN_QUEUE_FAMILY`: "every compute and blit encoder of that family's queue waits
  for the one before it, across command buffers, through one MTLFence ... a shared event per
  command buffer costs ~0.4 ms") and `MVKDeviceMemory.mm` (an import with no hazard tracking).
  `CLAUDE.md` 2026-11-09 item (6): truck 44.2 -> 45.5 with the chain in place of a semaphore per
  command buffer.
- **psxrs:** every stream submission waits on the device for the one before it through the
  stream's timeline semaphore (`platform/queue.rs` header: "the wave model reaches guest memory
  by address, which it doesn't [track], so MoltenVK may start a command buffer before the one
  before it ends"; `platform/resources/command_handoff.rs` `submit`, `wait_semaphores`). On
  MoltenVK a timeline semaphore wait is a Metal shared-event wait between command buffers
  [inferred from MoltenVK's `MVKTimelineSemaphoreMTLEvent`; to confirm at the SDK's commit].
  WAIT-FL measured ~0.5 ms of device idle before nearly every submission.
- **Change:** in a psxrs-built MoltenVK (new `scripts/build/moltenvk_mac.sh` and a patch under
  `scripts/build/moltenvk/`), an opt-in setting by which every encoder of the queue waits on the
  previous encoder through one `MTLFence`. In psxrs, `platform/queue.rs` and
  `resources/command_handoff.rs` drop the timeline **wait** (keep the **signal**: host polls use
  it, `resources/completion.rs` `timeline_reached`) when that setting is on. The setting is
  checked at device creation (`platform/driver_settings.rs`).
- **Expected:** up to ~0.4 ms x 21.5 submissions = ~8.6 ms of the 16.4 ms device idle
  [inferred: the reference's per-buffer cost times psxrs's count]; pier unknown, since idle is
  where the device waits for the chain, not only for the semaphore.
- **Risks:** the chain must order every encoder (render, compute, blit) the way the timeline
  does, or a wave-model run reads guest memory before the draw batch before it wrote it. The
  reference chained only compute and blit encoders of its second queue; render encoders on the
  main queue relied on Metal's hazard tracking. Keep: stream order of every submission; the
  run-limit and label tests; the present's waits.
- **Check:** one walk; pier 22 to 40; `PSXRS_DIAG_GPU_GAPS=1` idle before each submission;
  picture against the base; watch check.
- **WP2.**

### 2. Small dispatches run concurrently (WP4)

- **Reference:** `patches/moltenvk-1.4.2-concurrent-dispatch.patch`: `getDispatchType`
  returns `MTLDispatchTypeConcurrent` for `vkCmdDispatch` encoders; `MVKCmdPipelineBarrier::encode`
  calls `tlgConcurrentDispatchBarrier` (a Metal memory barrier inside the encoder) where the
  Vulkan stream has a barrier. `vk_rasterizer.cpp` `Rasterizer::AcbUnordered` and
  `amdgpu/liverpool.cpp` (`acb_sync_pending`): dispatches between two of the game's sync packets
  get no hazard barrier. `AGENTS.md` "Things already found"; `CLAUDE.md` 2026-11-13: turning the
  concurrent encoder off costs truck 72.6 -> 52.8. The same program `5b1e2375` is the
  reference's ~590 one-workgroup dispatches a frame (`CLAUDE.md` 2026-11-14).
- **psxrs:** DEV6-FL step 3: about 400 dispatches a frame, `5b1e2375` 93 to 130 of them, each
  one workgroup of 64 threads, 30-57 us each **alone**, their bodies 5.2 to 5.5 ms of the device
  frame. MoltenVK's default compute encoder is serial, so each dispatch waits for the one before,
  and a lane dispatch is followed by a compute barrier (`platform/wave_lane_record.rs` line 109,
  `wave_batch.rs` `between`).
- **Different from what was disproved:** FLWIN-REF R1 removed the barrier between a run's
  dispatches on an RTX 5090 and gained nothing; DEV3-FL step A recorded lane dispatches together.
  Neither changed Metal's dispatch type, under which a Vulkan barrier changes nothing: the
  encoder already runs dispatches one after another [inferred]. DEV6-FL's bench ran each
  dispatch alone and never measured overlap.
- **Change:** the MoltenVK patch (concurrent dispatch type plus a memory barrier at a Vulkan
  barrier), opt-in by setting. In psxrs: `platform/wave_lane_record.rs` records `between` only
  where the run's own ranges conflict (`stream.writes` already knows each dispatch's read and
  stored ranges), never between two dispatches of one run that the guest did not separate (a
  run is one guest stretch with no sync packet: FLWIN-REF "What the code says"); scratch-copy
  and image-transition barriers stay (a new `platform/wave_order.rs`, as R1 planned, with a
  switch restoring the barrier after every dispatch).
- **Expected:** a large part of the 5.2 to 5.5 ms [inferred: 400 one-group dispatches on a
  whole M2 Ultra GPU leave it nearly empty]; reference +38% on its truck scene.
- **Risks:** a run whose dispatches the guest ordered by memory alone (no sync packet) now
  races; the reference needed `WaveMemoryBarrierPass` for an in-wave case (gameplay gap 2). The
  wave model's dispatches keep their barrier (they read any memory, one status block). Check the
  particles, faces and hair by eye.
- **Check:** one walk with a Metal System Trace at 285 and 345 s (DEV-FL method): dispatch
  encoders' union; pier 22 to 40; picture against the base; watch check.
- **WP4.**

### 3. Two frames in flight for First Light (WP6)

- **Reference:** `port/native/hooks.c` `native_frames_init`, `hook_frames_wait` (the frame
  submit at eboot `0x1f26e7` waits for frame N-2's label instead of N-1's), `hook_frames_rotate`
  (each of the five per-frame ring allocators of the graphics context gets a third physical
  buffer), the deferred-free list held one frame more (`0x196cb1`), the game's own command-buffer
  copy mode on; `hook_particle_join` (`TLG_PARTICLE_JOIN=1`: the particle manager waits for the
  previous frame's chain); `TLG_ACB_FRAME_SYNC=1` (`native/run_native.sh` lines 39-42: frame N's
  compute packets parsed only after frame N-1's flip). Commit `5059f42`: truck 86.8 -> 94.3,
  Seattle 87.0 -> 95.0, 1440p 69.0 -> 75.7. Why: the game keeps one frame at the GPU
  (`CLAUDE.md` 2026-11-09 night "WHY THE FRAME IS SERIAL").
- **psxrs:** nothing. WAIT-FL: the guest's render thread waits 16 to 22 ms a frame on event
  flags, the main thread spins on the TSC for the frame; "the device waits for work the guest
  has not yet given, in a chain of hand-offs". That is the shape the patch removes [inferred:
  First Light is the same engine; its own wait has not been located].
- **Change:** first, locate First Light's frame-submit wait and its ring allocators in CUSA00575
  (the reference's addresses do not transfer). Then a lift-time patch in `crates/translator`
  or `crates/build/src/lift/` (where such a hook belongs was not read: [inferred]); a per-title
  patch table checked against the original bytes, refusing by name on a mismatch.
- **Expected:** unknown on psxrs; reference +8.7% at 1080p where its chain was shorter.
- **Risks:** the reference turned it off once (fire and smoke vanished: the particle system
  read the previous frame's unfinished GPU results), then needed the particle join and the
  compute frame sync; with a second compute queue it raced (`run_native.sh` line 30). It is a
  change of the game's code, an owner decision for psxrs. Keep: every label in order; no buffer
  reused while the GPU reads it.
- **Check:** one walk; pier 22 to 40; the cutscene and pier captures against the base, watching
  smoke and particles; a 10-minute walk for one-frame dips.
- **WP6** (guest pacing), with WP2.

### 4. MoltenVK prefill for PS4 titles (WP3)

- **Reference:** `run_macos.sh` line 49 `MVK_CONFIG_PREFILL_METAL_COMMAND_BUFFERS=2`; no
  update-after-bind feature enabled (`video_core/renderer_vulkan/vk_instance.cpp` lines 645-660,
  the Vulkan 1.2 features list); descriptors pushed (`vk_pipeline_common.cpp`
  `Pipeline::PushWithTemplate`). `CLAUDE.md` 2026-11-13: ~14 command buffers a frame were encoded
  for ~0.45 ms each after `vkQueueSubmit`, a serial stage behind the recorder; with prefill 2
  Seattle 65.0 -> 73.1.
- **psxrs:** REC-FL: MoltenVK prefills nothing on a device with an update-after-bind feature on
  (`MVKDevice::shouldPrefillMTLCommandBuffers`), and psxrs turns on
  `descriptorBindingSampledImageUpdateAfterBind` for kept tables
  (`platform/device_extensions.rs` line 98, `table_limits.rs`). Kept tables are PS5 (gfx10)
  only (`renderer/kept_tables.rs`, `renderer/gfx10/resources.rs`). The batch's encoding is
  5.6 ms a frame on `gpu-submit` (REC-FL final).
- **Different from what was disproved:** REC-FL tried prefill with the feature on (no buffer
  ever prefilled; mode 1 submitted empty one-time buffers). This item turns the feature off.
- **Change:** `platform/device_features.rs` / `device_extensions.rs`: no update-after-bind (and
  `kept_tables: None`) on MoltenVK for a gfx7 title; prefill 2 through
  `platform/driver_settings.rs` (a third layer setting) only then. A test that a one-time
  command buffer recorded under prefill 2 writes its words (REC-FL's raw test, inverted).
- **Expected:** encoding moves onto the recorder as it records; each batch reaches the device
  sooner by its encoding time (5.6 ms / 21.5 = ~0.26 ms a batch) [inferred]; reference +12%.
- **Risks:** the recorder gets the encoding's CPU (its 17.5 ms busy plus up to 5.6); the
  reference saw a prefill crash in occlusion setup with an older MoltenVK (`CLAUDE.md` 10-27).
  Keep: the batch order on `gpu-submit`.
- **Check:** one walk; pier 22 to 40; `sample` of the recorder and `gpu-submit`; picture.
- **WP3.**

### 5. Labels landed when the GPU passes them, grouped (WP2)

- **Reference:** `vk_rasterizer.cpp` `Rasterizer::AcbFenceGroups`, `AcbFlush` (the fences since
  the last flush share one `vkCmdSetEvent`, because MoltenVK ends the Metal encoder at each),
  `AcbFenceThread` (a thread polls `getEventStatus` and writes the labels in order);
  `Rasterizer::DeferUnifiedFence` (`TLG_GFX_FENCE_BATCH=8`: a graphics fence leaves with the
  next submission, not a submission each; a host barrier before every fence keeps labels in
  order). `CLAUDE.md` 2026-11-09: "fences as VkEvents polled by a thread (encodeSignalEvent is
  seen mid command buffer ...; command buffer completion costs ~0.5 ms each)".
- **psxrs:** a put-off end-of-pipe label lands after its batch's fence
  (`executor/deferred_shared.rs` `land`, `deferred_carry.rs`); since WAIT-FL `c2577dec` a
  waited batch waits for the last fence of the joined submission, which MoltenVK signals after
  its completion handlers: batch-waits 13.8 ms a frame against 11.1 (+2.7).
- **Change:** `executor/deferred_shared.rs`: each label carries an event set at its place in the
  batch (outside a render pass; grouped per pass break); a poll thread in
  `platform/resources/` lands labels in order once their event is set. Waiters in
  `platform/resources/command_waiters.rs` wait on the event, not the joined fence.
- **Expected:** part of the 13.8 ms batch-waits [inferred]; reference +3.7% (truck) for grouping.
- **Risks:** an event inside a render pass is not allowed, so a label inside a pass needs the pass
  ended or the label moved to its end. Labels in order (a later one landed first lets the guest
  free memory an earlier one still writes: the reference's comment in `DeferUnifiedFence`).
  The interrupt order and `WAIT_REG_MEM` results must not change (WP2's gate).
- **Check:** one walk; pier 22 to 40; `batch-waits`; picture; watch check.
- **WP2.**

### 6. Framebuffer fetch for a target read at its own pixel (WP4)

- **Reference:** `video_core/renderer_vulkan/vk_fb_fetch.h`; `ImageResource::fb_fetchable` (an
  image read whose coordinates are `FragCoord.x/y` converted to integers, level 0, the image one
  of the draw's colour targets, same address and format) becomes SPIR-V `SubpassData` with
  `InputAttachmentIndex` and the T#'s channel order; the feedback barrier is skipped so the pass
  stays open; `patches/moltenvk-1.4.2-framebuffer-fetch.patch` sets SPIRV-Cross
  `use_framebuffer_fetch_subpasses` (Metal `[[color(n)]]`). `CLAUDE.md` 2026-11-12: Seattle
  restarts 3,690 -> 408 a second, 55.6 -> 62.1 FPS.
- **psxrs:** a draw that samples a target it draws into samples a copy (`platform/render/
  parts.rs`, `part_shown.rs`, `record_draw.rs` `prepare`; MoltenVK lacks the feedback-loop
  layout, `request.feedback`). Image copies are about 3.05 ms of the device frame, render passes
  about 14.5 ms (DEV6-FL).
- **Change:** `crates/shader` (the translator's image-read lowering): recognise the own-pixel
  read and emit a subpass-data read; `renderer/request*.rs` marks such a target; `platform/
  render/record.rs` attaches it as an input attachment and skips its part copy; the MoltenVK
  patch as above. Only where the read is at the fragment's own pixel; every other sampled
  target keeps its copy (the 1088 -> 1080 crop in `parts.rs` still needs one).
- **Expected:** the copies and pass ends of such draws [inferred: none of the ledger's waves
  counted them]; reference +12% at 1080p.
- **Risks:** a read that is not exactly the own pixel (a scaled `FragCoord`) must keep the copy.
  The reference turned it off below 100% render scale at first.
- **Check:** first a count with `PSXRS_DIAG_PASSES=1` of passes ended by a sampled target, then
  one walk; pier 22 to 40; Metal trace for passes and copies; picture.
- **WP4.**

### 7. The lighting kernel and the translator's lockstep barriers (WP4)

- **Reference:** `shader_recompiler/ir/passes/shared_memory_barrier_pass.cpp` (the pass returns
  at once unless `profile.needs_lds_barriers`), `video_core/renderer_vulkan/vk_pipeline_cache.cpp`
  line 663 (`needs_lds_barriers` only on NVIDIA and KosmicKrisp: never on MoltenVK). A wave64
  program runs as independent 32-wide subgroups. Its tiled lighting kernel `ce1675e0` is about
  0.54 ms a frame at the bridge (`CLAUDE.md` 2026-11-08, M3 Max), about 2 ms at 4K
  (`REPORT_2026-12-08`: "about half" of 4.2 ms).
- **psxrs:** the translator puts a group barrier wherever the lockstep rule needs one
  (`crates/shader/src/translate/shared.rs`); DEV4-FL: one barrier about 2.5 ms, the other
  sixteen about 1 ms; the First Light lighting lane about 6.0 ms after DEV6-FL's cut. `ce1675e0`
  itself was 67 ms on psxrs's lane path in W2c (ledger), not measured since.
- **Different from what was disproved:** DEV4-FL removed barriers one by one and kept outputs
  exact. The reference emits no translator-added LDS barriers on MoltenVK at all and accepts
  what the device's subgroup order gives, checked by eye (its LDS barrier pass forced on gave no
  visible change, `CLAUDE.md` 2026-10-31 and 11-07).
- **Change:** first a bench only: the lighting record (`PSXRS_DIAG_MODULE_SWAP`, the compute
  bench) with translator-added barriers off, outputs compared with the base's digests. Only if
  the device time falls and outputs match on real inputs: a per-module switch in
  `translate/shared.rs`.
- **Expected:** unknown; the bound is the barriers' 2.5 + ~1 ms.
- **Risks:** exactness (docs/18 §6 lane policy; S1 rows). An output that differs is a fail here,
  whatever the reference accepts.
- **Check:** bench with real inputs, then one walk; pier 22 to 40; picture (hair, faces,
  halos).
- **WP4.**

### 8. Image readbacks deferred to their reader (WP2)

- **Reference:** `TLG_DEFERRED_READBACK=1` and `TLG_READBACK_PER_FRAME` (`run_macos.sh` line
  177; `CLAUDE.md` 2026-10-28 and 2026-11-13 "ONE DEFERRED DOWNLOAD PER IMAGE PER FRAME"): an
  image the GPU wrote is copied to guest memory at a fence, once a frame, and a CPU read of its
  pages before then waits for it; interior 34 -> 43. Latest change: huge read-only binds reach
  unified memory on the GPU (`c8df98e`, reverted to waiting by default in `e77bf43`).
- **psxrs:** an image dispatch drains the recorder and settles and writes back at once
  (`renderer/compute_lane.rs`, `compute_lane_run.rs`); 4.6 ms a frame of command-thread drain
  (WAIT-FL step 1; its item 3, the image dispatch on the recorder's thread, not built).
- **Different from what was disproved:** WAIT-FL step 3 sent draw-target image dispatches
  unwaited and the wait moved; this item removes the write-back itself until a CPU reader
  (a page-guard fault, `single_process/access/track*.rs`) or the frame's fence asks for it.
- **Change:** `renderer/compute_lane_run.rs`: record the write-back copy, do not wait; the page
  guard arms the image's guest pages against reads; a fault waits for the copy's run.
- **Expected:** up to the 4.6 ms drain [inferred].
- **Risks:** the guard must catch every CPU reader (DMA, imports, labels). Keep the watch check
  at 0.
- **Check:** one walk; pier 22 to 40; drains by cause; picture; watch check.
- **WP2.**

### 9. Pixel-stage math without the signed-zero mode (WP4; owner decision)

- **Reference:** `TLG_FAST_SHADER_MATH` (`CLAUDE.md` 2026-11-16): no `SignedZeroInfNanPreserve`
  execution mode, so SPIRV-Cross does not write precise forms; village 63.7 -> 69.7, Seattle
  equal, shipped after the owner played it.
- **psxrs:** safe math for every stage on MoltenVK, products as `fma(l, r, -0.0)`
  (`platform/driver_settings.rs`; F1). docs/18 §6: pixel math already differs from the console.
- **Change:** a per-stage choice in `crates/shader` and `driver_settings.rs`: pixel stages
  without the precise forms, compute and vertex as now.
- **Expected:** render passes are about 14.5 ms; the reference's gain came in its fire scene,
  none in its city.
- **Risks:** F1's rounding rule; pictures differ by rounding. Owner's call.
- **Check:** one walk; pier 22 to 40; picture side by side.
- **WP4.**

### 10. Push descriptors by template, unchanged push constants skipped (WP3)

- **Reference:** `vk_pipeline_common.cpp` `Pipeline::PushWithTemplate` (templates were cheaper
  than write-based pushes on MoltenVK, `REPORT_2026-11-27`), `TLG_PUSH_SKIP` (commit `8594638`),
  `patches/moltenvk-1.4.2-push-descriptor-storage.patch` (truck 47.3 -> 48.6).
- **psxrs:** REC-FL change 2 (the pixel set pushed by writes, equal binds skipped) lost the
  device in the intro, not bisected; the recorder is not the frame's thread (REC-FL).
- **Change:** `platform/render/sets.rs`, `record_draw.rs`: the template form, one half at a time.
- **Expected:** under 1 ms a frame on a thread off the critical path (REC-FL's price).
- **Risks:** the unexplained hang. Last on this list.
- **WP3.**

**Left out:** two recorders and segmented encoding (disproved in both); a compute lane served
first (disproved there); a second compute queue (the reference turned it off with two frames in
flight; First Light's compute-queue use is not measured on psxrs); smaller batches; quad lists,
read-only depth passes and the stage split (already matched).

## 5. Gameplay gaps (break or block play, not speed)

1. **Draws with no target are dropped.** `renderer/request_draw.rs` `shell` returns `None` when
   `targets::targets` finds none ("nothing would be written anywhere"). The reference draws
   them, bounded by the scissor (`CLAUDE.md` 2026-11-11), and its occlusion flares count
   samples in such a pass (`CLAUDE.md` 2026-11-07). A targetless draw that stores to memory or
   counts samples is lost on psxrs [inferred; census of First Light's targetless draws first].
2. **Buffer memory exchanged within a wave.** `shader_recompiler/ir/passes/
   shared_memory_barrier_pass.cpp` (the `WaveMemoryBarrierPass` comment at line 353): the GPU
   particle sort exchanges data through buffer memory inside one GCN wave; on 32-wide hosts the
   halves race (duplicated and missing particles, smoke flicker); fixed with barriers after the
   buffer stores of uniform loops that also load. psxrs's lockstep rule covers LDS only
   (`crates/shader/src/translate/shared.rs`); stores are in device order
   (`translate/store_order.rs`). Same engine's particle code [inferred]. WP5.
3. **`OpArrayLength` on MoltenVK.** The reference bounds buffer loads by sizes in push
   constants because MoltenVK's `OpArrayLength` was too short (black faces) or let garbage
   through (`CLAUDE.md` "macOS-specific fixes"; `emit_spirv_context_get_set.cpp`
   `MacBufferLength`). psxrs reads one `OpArrayLength` a buffer at entry (DEV5-FL `a7f3082e`).
   Whether psxrs's lengths are right on MoltenVK is not shown. WP5.
4. **A fast-cleared depth wiped by a colour pass.** The reference's bridge lost its scenery
   for single frames because an HTILE depth clear became a pass-wide load-op clear in a colour
   pass that samples that depth (`CLAUDE.md` 2026-10-31 "FIXED"; `vk_rasterizer.cpp`, clears as
   load ops only in depth-only passes). psxrs clears a draw's scissor at the draw that carries
   the clear (`renderer/targets.rs`); a check that a colour-only draw never clears a sampled
   depth. WP5.
5. **NaN and infinity spread by blurs.** Black rounded squares in the sky: a bit-tested guard
   on float render targets and storage images (`CLAUDE.md` 2026-11-02, `NanGuardF32`). docs/18
   §6 lists "green squares" and dark artifacts open. WP5.
6. **Vertex-stage loops that never end hang the GPU.** `TLG_MAC_VS_LOOP_CAP` 1024
   (`CLAUDE.md` 2026-11-12: a tree-walking vertex shader hung Metal under a frame cap). The
   intro's intermittent Metal hang on psxrs (ledger) is unexplained. WP5.
7. **MoltenVK defects the reference patched:** a drawable released from two threads (start-up
   crash, `moltenvk-1.4.2-drawable-race.patch`); resources kept until the Metal command buffer
   completes (`e2f01ca`); lost wait-any wake-ups (`2d909fe`); `vkCmdResetQueryPool` marking
   queries available (`46f48f1`); `vkCmdClearAttachments` on an ended encoder (`a5df5cd`). Each
   is a candidate for psxrs's own MoltenVK build or a workaround. WP5 / WP7.
8. **Pipeline stalls in play.** Builds on compiler threads with the draw waiting at the bind
   only while the driver's cache is known warm (`REPORT_2026-11-26` #115, #120); pipelines met
   while playing kept across updates (#142). docs/18 WP7: lane modules are process-local. WP7.
9. **Heat.** After 3.5 minutes the reference's M3 Max loses 15-20% (`CLAUDE.md` 2026-11-14).
   psxrs's walks are about 6 minutes; a 10-minute walk shows whether the pier's later windows
   fall. WP7 (§11 gate).
10. **Second Son only** (deferred on psxrs): occlusion queries answered "hidden" for flares
    through walls; auto-exposure hook; cutscene skip; the quality floor. Addresses for
    CUSA00223 1.07 are in `port/native/tables/` and `port/src/iss_*.h`.

## 6. Unproven

- Every expected gain on First Light and the M2 Ultra; none of the reference's figures is from
  either.
- That a MoltenVK timeline wait costs ~0.4 ms of device idle (item 1): the reference measured a
  shared event on its second queue, not psxrs's timeline.
- That MoltenVK's serial dispatch type is what keeps the small dispatches apart (item 2).
- That First Light keeps one frame at the GPU the way Second Son does (item 3).
- Whether First Light issues targetless draws or in-wave buffer exchanges (gaps 1, 2).

## 8. Lead's review (2026-12-12): the plan to implement

Checked against the reference tree and psxrs `macos`. The items are sound and cite their
sources. Corrections, answers and order:

- **Licence (Q1), owner's decision:** working functionality is ported properly, the reference's
  code included; psxrs stays MIT; no credit or LICENSES steps. Port the reference's code where
  it fits (MoltenVK patches applied as patches; C++ translated to Rust) rather than re-deriving
  it from behaviour. The no-citation rule for comments in psxrs source still holds.
- **Own MoltenVK (Q2): yes.** It is the prerequisite for items 1, 2, 6 and gap 7, so it is
  step M below. Build it from source, the SDK's version or the reference's 1.4.2, whichever
  its patches apply to, with the reference's patches. Use `scripts/build/moltenvk_mac.sh`,
  output under `build/moltenvk/`, and an ICD json that walks select through
  `VK_DRIVER_FILES`. The SDK's MoltenVK stays the fallback. Every psxrs switch that needs a
  patched behaviour is read from the driver at device creation (as FEED-FL's join switch is),
  so Windows and the SDK driver are unchanged.
- **Per-title patch (Q3): allowed.** docs/00 forbids nothing of the kind. A table keyed by
  title and the original bytes refuses by name on a mismatch. It lives with the lift, not in
  `front` or `build`'s console-neutral code.
- **Fast pixel math (Q4):** build it last, behind a switch, default off. It is kept on only
  if the pier, cutscene and title captures show no visible difference. The goal is correct
  graphics.
- **Item 7 stays exact.** psxrs's lane policy requires outputs equal to the base on real
  inputs; the reference's "no visible change" does not carry over.
- **Missing from the plan, added:**
  - Gap 3 (`OpArrayLength` on MoltenVK) is a correctness check of DEV5-FL's guards. It comes
    first among the gaps: a device test comparing `OpArrayLength` with the bound range's size
    for every buffer form the translator emits (offsets, small ranges, rounding).
  - Gap 6 (a vertex-loop cap) is tested against the intro's intermittent Metal hang.
  - FEED-FL (submission path) merges before items 1, 5 and 8 start. They change the same
    files (`platform/resources/`, `executor/deferred_*`).

**Order of work:** 0 (P-state diagnostic; if the clock drops, the filler), M (own MoltenVK),
4 (prefill with update-after-bind off for gfx7), 2 (concurrent dispatch), 1 (fence chain),
5 (labels by event), 8 (deferred readback), 6 (framebuffer fetch), then the gaps 3, 6, 1, 2,
4, 5 (each a census or test first, a fix where First Light hits it), 7 (bench first, exact),
3 (two frames in flight), 10 (push templates), 9 (fast pixel math, off unless invisible).
Each item: one commit, built and tested before its walk; one walk with the pier windows 22 to
40, stopped by PID after window 41; picture against the base. A flat result is diagnosed and
fixed in the same item before any revert.

## 7. Questions

1. Licence: reimplementation from behaviour (this plan), psxrs relicensed to GPL-2-or-later, or
   the reference author's permission to take code under MIT?
2. Does psxrs build its own MoltenVK (items 1, 2, 6 and gap 7 need it)? Today it uses the SDK's.
3. Is a per-title patch of the game's code (item 3) allowed under docs/00's rules?
4. Fast pixel math (item 9): the owner's call against F1.

## 9. Windows review (binding): how each item is gated

From the Windows lead's review for Windows regressions. Every gate is a choice made once at
device creation from the driver, like `driver_settings::joins_submissions`, never a `cfg`, and
each comes with a test of both forms.

- **MoltenVK-only by construction, no extra gate:** 0 (P-state diagnostic), M (own MoltenVK),
  4 (prefill, update-after-bind off for PS4 titles), 1 (the fence chain behind a MoltenVK
  setting; test both forms), 9 (fast pixel math).
- **Gated to MoltenVK:**
  - 2, concurrent dispatch: the range-only `between` goes behind a driver setting, on for
    MoltenVK. Elsewhere the barrier after every dispatch stays.
  - 7, lighting barriers off: MoltenVK only.
  - Gap 6, the vertex-loop cap: MoltenVK only.
  - Gap 3, `OpArrayLength`: the workaround applies on MoltenVK only.
- **Gated from the start (MoltenVK on); Windows A/Bs on NVIDIA separately:** 5 (labels by
  grouped events with a poll thread), 10 (push descriptors by template), 3 (two frames in
  flight: a per-title, per-platform setting, off on Windows).
- **Shared; each needs a Windows A/B before it goes on to `gameplay-60fps`, each in its own
  commit, listed in the report:** 8b (the lane-path dispatch made later); gaps 1 (targetless
  draws), 2 (in-wave buffer exchange barriers), 4 (fast-cleared depth), 5 (NaN guard): the
  gaps are correctness fixes that apply on NVIDIA too (32-wide waves) and are built shared.
- **Special cases:**
  - 8, deferred image readback: Windows runs the guest in a separate runner process, and its
    write watch has no read-arming. Gated to the single-process (Mac) path; a shared form
    would leave Windows reading stale images.
  - 6, framebuffer fetch: the translator's lowering is gated on a device capability (a subpass
    input with a by-region self-dependency, `VK_KHR_dynamic_rendering_local_read`, or the
    attachment feedback loop, whichever fits psxrs's pass recording), not on the shader alone.
    On MoltenVK, the patched framebuffer fetch. Its own commit.

Also from the lead (8b, after item 8): the pier's drain is one lane-path dispatch a frame
waiting for about 985 draws (3.9 ms of 7.3 ms bind-waits). The lane-path dispatch is made
later, behind the binding stages, in stream order: lane modules held shareable across threads
(`Arc`), the checks against the last compile split from the run, the store order known without
the device (FEED-FL.md step 3).

And from the owner, for every item: start from the reference's code. Its MoltenVK patches are
applied as they are (adapted only where the SDK version needs it); its C++ is translated to
Rust line by line into psxrs's structure. Each item's record names the reference file and
function ported, and which parts are new because the reference has nothing there or psxrs's
structure has no counterpart.

## 10. The work and its walks

Every walk: `scripts/play.py firstlight-walk` under the machine lock, this worktree's image
(`games/FirstLight`, built once), `--env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_GPU_PSTATE=1`,
stopped by PID once window 41 is written. Pier: windows 22 to 40, median of the windows' median
frame times (range). Per frame over the same windows: queue submits, device busy and idle (the
gap line), the GPU's mean performance state (the clock line, of 15). Picture: `016-pier.png`
against the base's.

| walk | commit | driver | pier ms | submits | busy ms | idle ms | GPU state |
|---|---|---|---|---|---|---|---|
| base | `fb94df9a` (macos `4adb6671` + item 0's line) | SDK | 44.9 (43.4 to 46.8) | 21.7 | 27.8 | 17.2 | 7.6 (6.4 to 8.0) |
| item4-prefill | `40283279` | SDK | 43.7 (42.5 to 44.0) | 22.1 | 27.8 | 15.6 | 8.0 |
| fill | `712bfaaf` | SDK | 43.8 (42.7 to 44.2) | 22.1 | 27.9 | 15.7 | 8.0 |
| fill-patched | `712bfaaf` | psxrs's, nothing switched on | 42.0 (41.5 to 43.8) | 22.1 | 27.4 | 14.6 | 8.0 |
| item2 | `b5d0f2f2` | psxrs's, concurrent dispatch | 41.6 (40.9 to 41.9) | 23.0 | 23.5 | 17.9 | 8.0 (7.7 to 8.0) |
| item3 | `c2b48b50` (image re-lifted) | psxrs's | 40.9 (40.3 to 41.6) | 22.8 | 23.2 | 17.5 | 8.0 (7.7 to 8.0) |
| item3-fill2 | `c2b48b50`, `PSXRS_GPU_KEEPALIVE=2` | psxrs's | 41.9 (41.7 to 42.7) | 22.4 | 24.5 | 17.1 | 8.0 |
| item5 | `785c19bf` (filler reverted, `c857972c`) | psxrs's | 40.1 (39.9 to 40.5) | 22.7 | 23.0 | 16.7 | 8.0 |
| item1 | `5ee9a4f0` (driver with `chain-render`) | psxrs's | 39.6 (38.8 to 40.2) | 23.1 | 23.1 | 16.3 | 8.0 |
| item8b | `d4b41c06` | psxrs's | 50.5 (46.4 to 51.6) | 22.4 | 26.8 | 24.1 | 5.0 (5.0 to 8.0) |
| item8b2 | `c1c1a96b` | psxrs's | 47.3 (43.9 to 47.5) | 22.4 | 26.5 | 20.9 | 5.0 (5.0 to 8.0) |
| item8b3 | `312418e5` | psxrs's | 48.6 (45.1 to 49.1) | 22.4 | 26.7 | 22.0 | 5.0 (5.0 to 8.0) |
| item8b3-off | `312418e5`, `PSXRS_LATE_DISPATCH=0` | psxrs's | 38.9 (38.7 to 39.1) | 21.8 | 22.7 | 16.1 | 8.0 |

### Item 0, the clock (`faf69f5e`)

Ported: `tools/gpu_probes/gpu_pstate.c` `main`'s IOReport reading (`IOReportCopyChannelsIn
Group("GPU Stats", "GPU Performance States")`, the subscription, `IOReportCreateSamplesDelta`,
the `GPUPH` channel's residency) into `platform/gpu_pstate_reader.rs`; its per-second line
(active share, mean state) into `gpu_pstate.rs` as a progress line. New: the line per progress
window, the share at the top state and in the lower half.

Finding (base walk): at the pier the GPU is 99 to 100% active and its mean state is 6.4 to 8.0
of 15, never at the top. The clock drops, so the filler follows (below).

### Step M, psxrs's own MoltenVK (`85fb8640`)

The reference's 22 patches, applied as they are to MoltenVK v1.4.2 (the reference's name taken
out of their comments, nothing else), and one of psxrs's own (`psxrs-driver-info`: the
`driverInfo` ends in " psxrs"). `scripts/build/moltenvk_mac.sh` (from the reference's
`build_moltenvk.sh`; new: the output under `build/moltenvk/`, an ICD json, a stamp of the patch
set). Built with Xcode; every patch applies in order. Its behaviours are off until psxrs turns
one on (`platform/patched_driver.rs`, from item 2).

Walk (`fill-patched`: the filler's binary on this driver, nothing switched on, against `fill` on
the SDK's): pier 43.8 to 42.0 ms, idle 15.7 to 14.6 ms a frame, busy 27.9 to 27.4. The patches
that act without a setting (autorelease pools, merged locks, reused pass descriptors, the
shader-cache ones) are worth 1.8 ms at the pier. Every later walk is on this driver.

### Item 0's filler (`712bfaaf`)

Ported: the reference's `port/host/gpu_keepalive.m` (`keepalive_submit`, `keepalive_set`, the
setup in `tlg_gpu_keepalive_start`) into `os` `services/platform/gpu_fill_macos.m` (Objective-C,
as the reference's; Rust has no Metal); `keepalive_active` and `keepalive_thread`'s controller
into `gpu` `platform/gpu_keepalive.rs` (`activity`, `Controller::tick`, `start`). New: the
controller as a type with tests, the frame-rate cap read from psxrs's pacer, the filler's state
on the clock line.

Walk (`fill`, SDK): pier 43.8 ms against item 4's 43.7, flat. Diagnosis: the filler never
started at the pier. The controller (as the reference's) fills while the GPU is powered 50 to
98% of the time, or fully powered below state 8 without a frame cap. At the pier the GPU is
powered 100% of the time at a mean state of 8.0, so neither holds. The residency counts powered
time, not work (the gap line has the device busy 27.9 of 43.8 ms), so a busy share of 64% reads
as 100%. The walk's clock lines say "1 starts": it filled once while loading, when the GPU was
powered less than 98% of the time; at the pier the mean state is exactly 8.0 in every window,
so `state < 8` (the reference's threshold, from a GPU that fell to state 1) is never true.
Whether 8 is a lowered state on this GPU or its working point for this load is what a walk
with the filler forced on (`PSXRS_GPU_KEEPALIVE=2`) decides.

Forced walk (`item3-fill2`: item 3's binary and image, the patched driver, filler forced on):
pier 41.9 ms (41.7 to 42.7) against item 3's 40.9; the filler ran ("filler on") and the mean
state stayed 8.0 in every window; busy 23.2 to 24.5 ms a frame, idle 17.5 to 17.1. Filling the gaps does not raise
the clock: state 8 is this GPU's working point for this load, not a lowered one, and the
filled work only competes with the frame's. So the filler is not what this machine needs; its
start condition (never at the pier) is right, and forcing it costs 1 ms.

### Item 4, prefill for PS4 titles (`40283279`), kept

New code (the reference has no kept tables to turn off, and sets prefill in `run_macos.sh`):
a PS4 title's device on MoltenVK leaves update-after-bind off (`driver_settings::keeps_tables`)
and asks for `MVK_CONFIG_PREFILL_METAL_COMMAND_BUFFERS=2` (`driver_settings::values`); a PS5
title's, and every other driver's, are as before. The title's console comes from its package
(`lift_run::execute`, `memory.any_direct_type`) to `HostOptions::ps4`. Tests: both values forms;
device test: a PS4 device's prefilled one-time buffers write their words sent at once, reserved
(joined and apart) and held.

Walk: pier 44.9 to 43.7 ms (range 43.4-46.8 to 42.5-44.0); idle 17.2 to 15.6 ms a frame, busy
the same: batches reach the device sooner. Picture: the same frame and lighting (signature
distance 0.024 / 4.5; the character's idle pose differs).

### Item 2, concurrent dispatch (`b5d0f2f2`, format `730526f6`), kept

Ported: `patches/moltenvk-1.4.2-concurrent-dispatch.patch`, as it is (step M), switched on by
psxrs's own driver (`platform/patched_driver.rs`: `MVK_TLG_CONCURRENT_DISPATCH=1` set once
before the device is made, only when `driverInfo` ends in " psxrs"). New: the reference skips
hazard barriers between its sync packets (`vk_rasterizer.cpp` `AcbUnordered`); psxrs has no
such runs, so its counterpart is its own: a lane dispatch waits only where its ranges meet one
still pending (`platform/wave_order.rs`), behind `driver_settings::orders_by_range` (MoltenVK);
elsewhere the barrier after every lane dispatch stays. Tests: both forms (`tests/wave_order.rs`),
the patched-driver check (`tests/patched_driver.rs`). Device tests on both drivers: the same 9
failures as before this work (feature expectations of other GPUs and a timing bound), none new.

Walk (`item2`, against `fill-patched`): pier 42.0 to 41.6 ms; device busy 27.4 to 23.5 ms a
frame, idle 14.6 to 17.9. The device does the frame's work 3.9 ms sooner and then waits for the
next frame's: the frame is serial, which item 3 is for. Picture: the same scene (signature
distance 0.026 / 3.9 against the base).

### Item 3, two frames in flight for First Light (`c2b48b50`), kept

Ported, line by line: the reference's `port/native/hooks.c` `native_frames_init` (the sites'
bytes checked, now in guest memory at the first hook), `hook_frames_wait`, `hook_frames_rotate`
(the third slots from the game's pools, the copy mode and the pool's free ring as options, off
as in the reference's final `run_native.sh`), `frames_free_held`, `hook_frames_free`,
`hook_frames_particles` (modes 2, the default, and 1), `hook_particle_join` (mode 1, the
reference's run setting), into `cli/lift_run/frames_ahead.rs` and its `rotate.rs` and
`particles.rs`; the sites of `port/native/tables/hooks.txt` into the patch table
(`lift/title_hooks/table.rs`). First Light's addresses (CUSA00575 01.04) were found by the
reference's bytes and by the same calls and rip-relative references around them, each listed
beside the reference's in the table: wait `0x239177`, rotate `0x2392a8`, free `0x1c5c41`, late
particle read `0x480c10`, label wait `0x18de64`; pools `0xf10f00`/`0xf10fc0`, labels `0xf2e0b0`,
particle manager `0x7f9a3a0`.

New, where psxrs has no counterpart: the hook at a guest instruction in the translator
(`emit_hook.rs`; the reference patches x86 code in memory, psxrs lifts ahead of time), the
per-title table checked at lift (refused by name on a mismatch), the image's `lx_hook` and the
player's callback; the wait stays N-1's if the third slots could not be made (the reference
would wait N-2 with two slots). Not ported: the reference's compute frame sync
(`TLG_ACB_FRAME_SYNC`) and particle modes 3 to 6, which are for its second compute queue; psxrs
runs compute rings in the one command order with the draws. The `TLG_DCB_DIFF`/`WHERE`
diagnostics. Tests: the table both ways (the bytes, a changed byte, another title, a site
outside the lifted code), the hooks over a fake guest memory, the hook's C compiled and run.

Walk (`item3`, the re-lifted image, against `item2`): "third slots ready (56.2 MB)". Pier 41.6
to 40.9 ms; busy 23.2, idle 17.5 ms a frame. Pictures: the pier, the cutscene and the boat
have their particles, haze and bokeh (signature distances 0.012 to 0.032 at the same shots;
the boat shot's camera is elsewhere in time, 0.116). Why the gain is small: the device's idle
now waits for psxrs's own command thread, which waits for the device about 18 ms a frame
("batch times ... waited": end of pipe 1.4 s, full 1.1 s, live read 0.8 s, wave dispatches
0.7 s in each 10 s). Not the flight's depth: `SLOTS` is 6, five batches in flight (the
header of `render/flight.rs`, "never a third allocation", was stale; fixed in item 5). The
command thread, with nothing queued, waited for every label's batch (`Host::land` as its idle
work), and a label's proof is its batch's fence, signalled after MoltenVK's completion
handlers. The game's own wait is gone; the renderer's is item 5's.

### Item 5, labels landed by event (`785c19bf`), kept

Ported from the reference's `vk_rasterizer.cpp`: `AcbFlush` (an event set at the flush, after
the fences since the last one: here a batch sent for an end-of-pipe or end-of-shader label ends
with `vkCmdSetEvent`, `render/label_event.rs`), `AcbFenceThread` (the label's proof is done
once the event is set; the landing thread, `executor/lander.rs`, looks at such a proof as the
reference's thread does, 64 yields and then 20 µs sleeps, against its own 200 µs), `AcbIdle`
(with nothing to record, the thread sends and does not wait: here the command thread's idle
work lands only the labels already done, `Executor::land_idle`, and leaves the rest to the
landing thread). New: an event is its batch slot's, reset and reused only after the slot is
retired (after its fence), and a proof holds its event; the proof stays the fence's for every
other batch. Gated from the driver at device creation (`driver_settings::lands_by_event`,
MoltenVK); elsewhere as before. Not ported: `DeferUnifiedFence`'s grouping
(`TLG_GFX_FENCE_BATCH`), which needs a label's proof before its batch is sent. Tests: both
forms of the setting; a proof done by its event before its fence, after a reset by its fence,
failed by its fence; the idle command thread waits for no batch by event and for every one
otherwise.

Walk (`item5`, against `item3`): pier 40.9 to 40.1 ms; the command thread's waits on label
batches went to nothing ("waited": end of pipe 1401 to 0 ms, end of shader 283 to 0, live read
805 to 208, each 10 s); busy 23.2 to 23.0, idle 17.5 to 16.7 ms a frame. Picture: the same
pier, its particles and bokeh (the camera a little elsewhere in the idle animation). What is
left: the recorder's batch waits, 2.0 s in 10 s (full batches 1.15 s and wave dispatches
0.94 s), and the device idle before full batches: the recording thread, at about 9 s busy in
10 s, sets the frame.

### Item 1, the encoder chain in place of the timeline wait (`5ee9a4f0`), kept

Ported: the reference's MoltenVK patch `compute-queue` as it is (`MVKCommandBuffer.mm`
`tlgChainFence`, `MVKQueue.mm` `initMTLCommandQueue`: every compute and blit encoder of
`MVK_TLG_CHAIN_QUEUE_FAMILY`'s queue waits for the one before it through one `MTLFence`), in
psxrs's build since step M and now switched on, for psxrs's queue family
(`patched_driver::switch_on`). New: the patch `chain-render` (`MVK_TLG_CHAIN_RENDER=1`), by
which render encoders join the chain (wait before the vertex, object and mesh stages, update
after the fragments): the reference chained only its compute queue, its render encoders left to
Metal's hazard tracking, and psxrs's draws and wave runs reach guest memory by address. With
both on, `Queue::chained`: a stream submission signals the timeline (the host's looks read it)
and no longer waits for it on the device (`command_chain.rs` `Parts::of`); elsewhere, or with
either variable set off, as before. Tests: both forms of `Parts` and of the switch; the device
test of the submit thread's order runs both forms on psxrs's driver.

Walk (`item1`, against `item5`): pier 40.1 to 39.6 ms (38.8 to 40.2); idle 16.7 to 16.3 ms a
frame, busy 23.0 to 23.1. Smaller than the reference's 0.4 ms a command buffer: psxrs's
submissions are joined (WAIT-FL), about 23 a frame, so the waits it removed were few. Picture:
the pier and the boat, particles and haze present (the boat shot's flashlight elsewhere, as the
walk's timing moved).

### Item 8, image readbacks deferred to their reader: skipped, moved to the end

Not built. The renderer row's read-backs in the pier windows of `item5` and `item1`: 0 or 1 in
10 s, at most 2 ms (lead's reading: "0 read-back 0 ms" in every pier window). There is nothing
at the pier to put off. The reference's gain (34 to 43) came in an interior, so the item goes
back at the end of the list, for a cutscene or interior that shows read-backs.

### Item 8b, dispatches made later behind the binding threads (`d4b41c06`, `c1c1a96b`, `312418e5`): reverted

Reverted on `macos` after the merge: it lost on Windows too (bus 04, on against off: pier 31.8
against 33.3 fps, late window 41.2 against 43.3, cutscene 25.7 against 26.1; bind waits per draw
11.1 against 3.2 µs). The record below is kept. Making it pay needs a dispatch thread of its own,
which the looks wait for only when a dispatch writes what they read.

New code: the reference has no binding threads. A dispatch's program and words are found at its
packet (`compute.rs`). The dispatch is handed to the binding threads as a barrier job
(`Lender::lend_barrier`, `Binds::hand_off_late`, `compute_late.rs`). It runs on the looking
thread once the binding thread has made every draw before it, and before any later draw is
looked at. Until the next drain, only direct draws and state packets go behind it
(`reads_order::behind_dispatches`, `Renderer::dispatches_before_draw`). Shared code, on every
driver.

Walks (against `item1`, 39.6):
- **`d4b41c06`: 50.5 ms.** The executor still drained at every `DISPATCH_DIRECT` packet (35461
  drains in 10 s). Each drain now waited for the dispatch before it, so every dispatch became
  a round trip between threads. Fix `c1c1a96b` (`Renderer::orders_dispatches`): a renderer
  that orders dispatches itself is not drained there.
- **`c1c1a96b`: 47.3 ms.** The dispatch drains were gone, but labels waited 5.2 s in 10 s
  (10 a frame, about 120 draws each; at `item1`, 0.1 s). One shared lock remained: the program
  lookup at each dispatch's packet took the compute state's lock. Fix `312418e5`: the program
  numbers belong to the command thread, and `queued_word` answers "can't say" while a later
  dispatch has yet to run.
- **`312418e5`: 48.6 ms on, 38.9 ms off (`PSXRS_LATE_DISPATCH=0`).** A 3 s `sample` at
  window 30 put the cause on the looking thread (`gpu-looks`), busy 85% of the time:
  - looks 33%;
  - the dispatches' runs 28%, including waits for the recorder's thread (`Recorder::device`,
    `Completion::sent`), for labels (`Ordered::through`) and for wave fences, about 13%;
  - the barrier's wait for the binding thread 10%.

  On the command thread these waits overlapped the binding threads' work. On the looking
  thread they come in series with the looks. The binding threads, not the command thread,
  become the frame's path. The GPU's clock fell to state 5 (from 8), with busy 22.7 to 26.7 ms
  and idle 16.1 to 22.0 ms a frame.

Kept in the tree, off by default (`PSXRS_LATE_DISPATCH=1` turns it on) for the Windows A/B the
lead ordered. To revert if Windows also loses. Making it pay would need a thread of its own for
the dispatches that the looks wait for only when a dispatch writes what they read. That is not
built.

### Item 6, framebuffer fetch: unfinished, on branch `issref-item6-wip` (`53bd15bf`), not here

Counts first (both existing diagnostics, against `0d6b50c9`):
- **`PSXRS_DIAG_PASS_LIST=300:3000`:** of 321 passes begun in 3000 pier draws (about two
  frames), 65 were begun by a draw that samples its own colour target (56 of them "a part
  copy"), about 32 a frame. The pier's pass causes over windows 22 to 40 had about 36 part
  copies a frame.
- **A count of the translator's own-pixel flag on render-target reads:** 29% of them
  (183k of 620k) are own-pixel loads, so the item applies at the pier. Walk `item6diag2`,
  pier 39.4 ms.

Ported from the reference:
- `resource_patching_pass.cpp` `IsOwnPixelLoad`: shader `model/own_pixel.rs`,
  `ImageResource::own_pixel`.
- `specialization.h` `FbFetchTarget`, the target match: gpu `renderer/stage_fetched.rs`.
- `spirv_emit_context.cpp` and `emit_spirv_image.cpp`, the subpass type and the read at
  (0, 0): shader `backend/spirv/fetched.rs`, `ShaderRegisters::fetched`.

New: `Bound::Attachment` (an input-attachment descriptor, no copy, the pass left open) and
the gate `patched_driver::reads_attachments` (psxrs's MoltenVK on an Apple GPU). The
translator's tests pass, spirv-val included.

The first walk (`item6`) failed at once. MoltenVK refused the pipelines: "Shaders reads from a
color attachment whose pixel format is MTLPixelFormatInvalid". The input attachment index (the
export index) names no colour format in the pipeline's rendering info. The draws were refused
and the walk was stopped by PID. Next: give the index of the pipeline's colour format list
(the pipeline key's colour places), or a `VkRenderingInputAttachmentIndexInfoKHR`. Not on
`issref`, by the owner's wrap-up.

## 11. Not done, at the wrap-up (owner, 2026-12-12)

- **Gap 3, `OpArrayLength` on MoltenVK:** not started. The plan stands: a device test that
  compares `OpArrayLength` with the bound range for every buffer form the translator emits,
  on the patched driver.
- **Gap 6, the vertex-loop cap:** not started. It is tied to the intro's intermittent Metal
  hang, which no walk here met.
- **Gap 1, targetless draws:** not started. A census of First Light's targetless draws comes
  first.
- **Gap 2, in-wave buffer exchange barriers:** not started. Shared; it needs a Windows A/B.
- **Gap 4, a fast-cleared depth in a colour pass:** not started. A check that a colour-only
  draw never clears a sampled depth.
- **Gap 5, the NaN guard:** not started. The pier pictures showed no black squares.
- **Item 7, the lighting kernel's barriers:** not started. It needs a bench first and must be
  exact.
- **Item 10, push descriptors by template:** not started.
- **Item 9, fast pixel math:** not started. Off unless the captures show no difference.
- **Item 8, deferred readback:** skipped at the pier (above). It waits for a cutscene or
  interior that shows read-backs.
- **Item 6:** unfinished, as above.
