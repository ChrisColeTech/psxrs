# 16 — macOS M7 diagnosis: what stands between the port and 60 fps with correct pictures

> Historical diagnosis. Its causal claims and projected speedups were subsequently
> tested and several corrected; see `18-MACOS-GAMEPLAY-ROADMAP.md` §3. In particular,
> stencil binding did not establish the face fault's cause, the 1–3 ms lighting
> prediction was not achieved, and the proposed wave timeline is not an outcome.
> Current results and next steps are in `20-MACOS-HANDOFF.md`.

A diagnosis wave, not a fix wave (branch `m7-diagnosis`, from `macos` at `80c6e6f9`). Every
number names its run. Run folders are `build/play/<stamp>-<label>` in the `psxrs-diag` worktree;
traces, samples and per-thread logs are in the session scratch folder under the same label
(`fl1.trace`, `fl1-432.sample`, ...). Machine: M2 Ultra (60-core GPU), MoltenVK 1.4.2, the
release build of `80c6e6f9` plus the diagnostic switches committed with this document (§7).

Goal (docs/11 §1): each title past its intro into controllable gameplay, a few minutes of real
movement at **60 fps (16.7 ms)**, a correct picture, no crash.

**Verdict in one paragraph.** First Light's pier runs at 306-464 ms a frame (2.2-3.3 fps).
Three things own that time, in this order: (1) one wave-model compute kernel (`a2fcc356`, the
tiled deferred-lighting pass) takes **132 ms of GPU time every frame**, about 10 times the PS4's
own cost for it and about 100 times what this GPU should need; (2) the GPU command thread
waits for the GPU on the CPU for every 16-draw batch and every wave dispatch, so CPU and GPU
never overlap (9.4 s of every 10 s are fence waits); (3) everything else on the GPU path (re-reading guest memory per draw, binding
18 images by byte compare, per-batch command buffers) is 60-110 ms a frame. 60 fps is **not
reachable with the wave model as the main compute path**: its interpreter-style superstep
skeleton runs at 18% compute occupancy and 13% ALU use. The fix is a per-invocation (lane =
invocation) structured translation with wave64 cross-lane ops lowered onto subgroups and
workgroup memory only where needed (the design shadPS4 uses; psxrs already has half of it in
the checked path), plus a single asynchronous command stream with no CPU settles. Second Son
(195 ms) is the same story with less GPU work: it is latency-bound (GPU busy 31%), 95 CPU-waited
submissions a frame. The see-through faces and scalps are not missing geometry: the head and
hair draws land (`fl3`, `fl5`); they are **lit wrong**. The lighting kernel classifies every
pixel by the depth target's stencil plane, which psxrs never puts in guest memory on gfx7: it
reads **all zeros** (`fl6`), while the head draw writes 59 (§5.2). A second, separate fault
lights hair in 16-pixel tile blocks (§5.1, open, with its settling experiment).

## 0. Issue inventory

| id | symptom | evidence | root cause | fix (§) | expected gain | gate |
|---|---|---|---|---|---|---|
| P1 | lighting kernel 132 ms (FL), 32 ms (SS) a frame | `fl1.trace`, `fl2`/`ss1` wave time, `fl2` counters | **proven**: wave-model code shape, 18% occupancy, 13% ALU (§3) | lane path (§6.1) | FL -175 ms, SS -55 ms a frame | kernel ≤ 3 ms |
| P2 | CPU waits on the GPU 286-330 ms (FL), 128 ms (SS) a frame | `batch times`, samples `fl1-432`, `ss1-425/445` | **proven**: per-batch and per-dispatch fence waits, synchronous image dispatches, GDS drain (§2) | one stream (§6.2) | the waits, and CPU/GPU overlap | waits < 2 ms a frame |
| P3 | per-draw guest reads and hashing 26-141 ms a frame | `renderer` reads, `watch check` | **proven**: data re-read and compared per draw, texel `memcmp` per image dispatch | bind in place, dirty bits (§6.3) | describe < 3 ms | as W4 |
| P4 | wave image write-back 13% of SS's executor | `ss1-425` | **proven**: stored non-target images detiled to guest memory on the CPU per dispatch | goes with P2/P3 (GPU-resident, written back only for a CPU read) | ~25 ms a frame (SS) | in W3 |
| P5 | multi-second frames at loads (32.3 s cold, 1-6 s warm) | `frames.csv` of `fl1`-`fl3`, `ss1` | **proven**: pipelines created serially in the frame (83 ms cold, 7-9 warm); GCN translation never cached (12.7-13.3 s a warm run); 2.2 s MSL compile of a 114 k-word wave module | §6.4; lane modules are 3x smaller | load frames from 30 s to ~1 s | no frame > 100 ms after first load (warm) |
| P6 | guest float helpers | samples, `lx_fp32` leaves | **probable** future limiter only (§2.3) | NEON float path (W4c) | if needed | ≤ 12 ms a frame |
| C1 | faces and scalps see-through, rips and calves wrong colour | `001-face`, `fl1` 013, `fl2` 022 | **proven** mechanism (kernel reads a zero stencil plane, output depends on it, `fl3`/`fl6`); **probable** that it is the whole symptom | stencil-aspect binding (§5.2) | correct character lighting | W1 |
| C2 | hair lit in 16 px blocks | `fl1`/`fl3`/`fl5`/`fl6` 014 | **open**, two candidates (§5.1) | settle with W1c's harness | correct hair | W2 |
| C3 | white halos at depth edges, both titles | `fl1` 013, `ss1` 001 | **open**, first suspect C1 (§5.3) | after W1 | — | W1/W5 |
| — | input, audio, presentation | §2.3 | no issue: pad and keys move the player; audio at rate, underruns only at load hitches; present 0.5 ms | — | — | — |

## 1. Runs

| run | scenario | what | NFS13 (other GPU user) |
|---|---|---|---|
| `20261210-042524-fl1` | `firstlight-walk` | baseline: compute + SPIR-V dumps, Metal System Trace at 420 s (6.4 s), samples at 150/300/432/470 s | present at 150 s and 300 s, absent at 420-442 s (trace window) |
| `20261210-043942-fl2` | `firstlight-faces` | head/hair draws `nocull+nostencil+depthalways`; `PSXRS_DIAG_WAVE_TIME=20`; Metal GPU Counters at 385 s | absent at launch |
| `20261210-045537-fl3` | `firstlight-walk` | `PSXRS_DIAG_WAVE_TSHARPS`; head/hair `nocull+nostencil+depthalways` | absent |
| `20261210-050528-fl4` | `firstlight-walk` | every draw `equal_lequal` (and a census of every draw's depth state) | present at launch |
| `20261210-051414-fl5` | `firstlight-walk` | head/hair `nostencil` only | absent |
| `20261210-052307-ss1` | `secondson-load` | Second Son baseline: compute dumps, wave time, trace at 420 s (6 s), samples at 425/445 s | absent at launch, **present during the trace** |
| `20261210-053123-fl6` | `firstlight-walk` | `PSXRS_DIAG_STENCIL_FILL=59` | absent |

All runs: the watchdog (`preparedBytes` / `GPU Restart` from `psxrs-build`, wired memory) never
fired; the most wired memory over start was 6.0-8.8 GB; after every run `pgrep -fl
"psxrs-build|lldb|debugserver|xctrace"` showed nothing of this session's.

## 2. Frame budget

### 2.1 First Light, the pier (`fl1`, 10-second progress blocks 35 and 42)

Block 35 is standing at the pier (33 frames, median **306 ms**); block 42 is walking (22 frames,
median **464 ms**, p95 472 ms). Times are per frame (block total / frames).

| part | standing (b35) | walking (b42) | source |
|---|---|---|---|
| frame | 306 ms | 464 ms | `graphics` progress line |
| draws a frame | 1,424 | 3,561 | `renderer` (draws / frames) |
| **GPU: wave-model compute** | **177 ms** (408 dispatches, 5,837 ms) | **201 ms** (289, 4,427 ms) | `batch times` |
| of which `a2fcc356` | 131.8 ms, every frame | (scene-dependent) | `fl1.trace`; key `3c16a158…` named by `fl2` wave time |
| GPU: draws (batches) | 73 ms (2,399 ms) | 112 ms (2,458 ms) | `batch times` |
| **CPU waits for that GPU work** | **286 ms** (wave 5,976 + batch 3,450 ms) | **330 ms** (4,530 + 2,714) | `batch times`, `renderer` |
| command thread: packet runs (parse, describe) | 59 ms | 76 ms | `measured times` phases |
| reads of guest memory for draws | 41 ms (1,341 ms) | 141 ms (3,107 ms) | `renderer` reads |
| watch looks (write tracking) | 2 ms | 6 ms (+ 75 ms watch checks counted in reads) | `track`, `watch check` |
| translate programs | 6.5 ms | 18 ms | `renderer` programs |
| pipelines (warm) | 1.2 ms | 4 ms | `renderer` pipelines |
| record + submit batches | 8 ms | 15 ms | `renderer` batches |
| present (acquire, submit, queue present) | 0.5 ms | 0.6 ms | `present split` |
| guest CPU | not on the critical path (§2.3) | | samples |

The Metal System Trace of the same scene (`fl1.trace`, 6.36 s, 420-426 s, no NFS13) agrees:
compute 3,276 ms (515 ms/s), vertex 978 ms (154 ms/s), fragment 302 ms (48 ms/s); the GPU is busy
68% of wall time. One compute kernel takes 131.8-132.0 ms in each of its 21 frames (2,768 ms);
the other 8,931 compute intervals together are 508 ms, 7,143 of them under 10 µs (one-group
dispatches and copies whose cost is the encoder, not the work). Vertex work is 3x fragment
work (47 vs 14 ms a frame); it is not broken down further here, and is small next to compute.

**The structure of the frame.** The command thread does: describe a draw (reading its buffers,
textures and descriptors from guest memory and hashing them) → put it in a batch → every 16
draws, end the batch, submit, and **wait on the fence** before the next memory read can be
trusted; a wave dispatch settles the batch ring and waits too; a dispatch with images runs
synchronously (`compute_wave_images.rs`, `runner.run(..., false)`) and writes stored images back.
The pier sample (`fl1-432.sample`, executor thread): 40% in `dispatches_done → settle_now →
vkWaitForFences`, 13% in `run_wave → settle → wait`, 10% in `bound::add → Ordered::through →
Completion::wait` (a draw's read waiting for an earlier write), 4.5% in `gds_write →
Recorder::finish → drain`, 6% binding the 18 images of `a2fcc356` by `memcmp` of their texels
(`kept::texels_for`; 11.8 ms per dispatch in `fl2`'s wave time). The recorder thread spends 18%
in `retire_sent → vkWaitForFences`. No thread is CPU-bound: the busiest host thread is 40-50%.

**Cold work (stutter).** `fl1` (cold pipeline cache) spent 70.8 s in 850 pipeline creations
(83 ms each: MoltenVK compiles MSL through `MTLCompilerService` on the recorder thread, inside
the frame) and 9.3 s translating 1,826 modules; 25 frames over 1 s, together 135 s, the longest
32.3 s (333 s, 324 pipelines). Warm runs `fl2`/`fl3`: pipelines 5.8-7.8 s (7-9 ms each), but
modules still 12.7-13.3 s (psxrs's own GCN→SPIR-V translation is not cached across runs), and
10 frames over 1 s (24-31 s).

### 2.2 Second Son, the tutorial (`ss1`)

`20261210-052307-ss1`, `secondson-load` to the billboard tutorial ("Hold Wireless Controller
Sideways"). 350-420 s: 344 frames, median **194.7 ms**, p95 222 ms. Block 36 (51 frames in
10.07 s, 197 ms a frame; NFS13 absent at launch, **present during the trace**):

| part | per frame | source |
|---|---|---|
| draws | 910 | `renderer` |
| GPU: wave-model compute | 60 ms (1,086 dispatches, 3,069 ms) | `batch times` |
| of which `ce1675e0` (key `51020b4c…`, 120 x 68 groups, the same engine's tiled lighting pass, 1,423 instructions) | 32 ms mean wait; its first run compiled for 2,231 ms | `PSXRS_DIAG_WAVE_TIME` |
| GPU: draws | 42 ms (2,137 ms over 4,827 batches) | `batch times` |
| **CPU waits for that GPU work** | **128 ms** (wave 3,454 + batch 3,094 ms) | `batch times`, `renderer` |
| packet runs (parse, describe) | 15 ms | `measured times` phases |
| reads of guest memory for draws | 26 ms | `renderer` reads |
| present | 0.6 ms | `present split` |

The trace (`ss1.trace`, 6.36 s at 420 s) shows the GPU busy only **31%** of wall time: compute
179 ms/s, vertex 121 ms/s, fragment 38 ms/s; the hot kernel's intervals are 10-21 ms. Second
Son is not GPU-bound but **latency-bound**: 95 submissions a frame, each waited for on the CPU,
each a MoltenVK submit-to-signal round trip, with CPU work (describe, image binding, image
write-back) in between that the GPU never overlaps. The executor thread is in `run_buffers`
99% of both samples (`ss1-425`, `ss1-445`): fence waits 24%, the wave dispatch's image
write-back 13% (`compute_wave_images::written::write_back`, detiling stored images into guest
memory on the CPU), `Recorder::finish` drains 8%, image binding 7%, draw describe 7%; at 445 s,
34% was one in-frame `vkCreateComputePipelines` (a 114 k-word wave module). It never waits for
the guest, so the guest is not the limiter (§2.3).

Cold work: 323 pipelines 19.9 s (62 ms each, first Second Son run in this worktree), 793 modules
8.6 s; 17 frames over 1 s (87 s together).

Compute census (`ss1/cdump`, 88 programs): the wave model takes all; the per-invocation path
takes 65 (3.0x fewer SPIR-V words). Refusals: `v_writelane_b32` 8, a read of another lane in a
loop 7, format from the V# 5, `ds_write_b64` 1 (`ce1675e0`), `v_cvt_f64_i32` 1, and one new
kind, an SGPR lane mask used as an integer (`s_mul_i32`) 1.

### 2.3 Guest CPU, audio, input

- **Guest CPU.** In every sample one guest thread is 65-85% busy (`fl1-300`: 718/902,
  `fl1-432`: 710/842, `fl1-470`: 674/815, `fl3-450`: 529/747) at both a 300 ms and a 460 ms
  frame; its leaves are float helpers (`lx_fp32`, `lx_mul_ss`, `lx_round_mode`,
  `lx_mul_ps128`). Its load does not follow the frame rate (the same share at 306 and 464 ms
  frames), so it is not fixed work per frame. Every other guest thread is under 10%. Second Son
  has the same pattern, one guest thread 97% busy (`ss1-445`), but its GPU executor thread is in
  `run_buffers` 99% of both samples and never waits for guest work: **the guest is not the
  limiter of either title now.** **Probable** risk at 60 fps: the float helpers emulate each
  SSE lane with DAZ/FTZ/NaN fix-ups and `memcpy` (`translator/src/c_simd.rs` `lx_vec_fp`,
  `lx_fp32`), a per-lane out-of-line path. Settling experiment: after W3 (§7), the guest
  threads' busy time per frame at the faster frame; if a frame-paced guest thread needs more
  than ~12 ms a frame, lane C takes SSE float ops to NEON with FPCR set from MXCSR once per
  block (W4c).
- **Audio.** Device 1 plays at rate: 0 underruns in every gameplay block; the 11 then 25
  underruns since open all fall at the load hitches (blocks 20, 33). Drift steps -143.7 →
  -213.9 → -259.0 ms, each step at a long frame. Stutter, not audio, is the issue.
- **Input.** Pad and keyboard reach the game and move Delsin (M7.md §28.9, runs `walk1`-
  `walk3`); `fl1` logs every press and release (`input: control key 0x57 down`/`up`). No issue.
- **Streaming and loading.** Level load: 18.5 s, 21.8 s and 32.3 s frames, all cold module and
  pipeline work plus texture reads (823 MB in one frame at 218 s); no I/O stall in samples.

## 3. The wave model, measured

`a2fcc356` (`dumps/00000000a2fcc356.txt`): 1,427 GCN instructions, group 16 x 16 (4 waves),
120 x 68 groups (1920 x 1088), 18 images (2 stored), 198 `v_mul_f32`, 181 `v_mac_f32`,
102 `s_waitcnt`, 25 `s_cbranch_execz`, 17 `s_and_saveexec`, 7 `v_readfirstlane`, no f64.
Its wave-model module is 114,569 SPIR-V words (80 per instruction); SPIRV-Cross's MSL has a
195-case `switch(pc)` inside the superstep loop.

**What it should cost.** 32,640 groups x 4 waves x 1,427 instructions = 186 M wave-instructions.
The PS4 (18 CUs x 4 SIMDs, 800 MHz, a wave-instruction every 4 cycles) issues 14.4 G
wave-instructions a second: **at most ~13 ms** (every instruction issued, early-outs ignored;
the game fits it in a 33 ms console frame). The M2 Ultra has ~11.7x the PS4's FP32 throughput,
so a direct translation should take **~1 ms**. Measured: **131.8 ms** at the pier
(`fl1.trace`), 35 ms mean (max 57)
in `fl2`'s cutscene (905 dispatches, `PSXRS_DIAG_WAVE_TIME`), 30 ms on the title (M7.md §29.4).

**Why.** Metal GPU Counters (`fl2.trace`, 4 s at 385 s, 94,635 samples where only compute ran):

| counter | compute-only mean |
|---|---|
| Compute Occupancy | **18.5%** |
| ALU Utilization / Limiter | **13.0% / 15.1%** |
| F32 Utilization | 0.1% |
| Texture Sample Limiter | 2.3% |
| Texture Write Limiter | 4.5% |
| Threadgroup Store Limiter | 3.0% |
| Buffer Read Limiter | 1.0% |
| Last-level cache, MMU | 0% |

No unit is busy: the kernel is latency-bound at low occupancy. That is the signature of the
superstep skeleton: ~240 registers as Function variables live across the whole loop (Metal
reports `maxTotalThreadsPerThreadgroup` 384-512, M7.md §29.3; `fl1.trace` records 6,964
register-spill events, 16-416 bytes), every register write a select (`x = active ? new : x`),
every compare and lane read an exchange through workgroup memory and a barrier, every memory
access three dependent page-table loads, and the `switch(pc)` dispatch on every segment. The
cost is structural: M7.md §29.3 already moved SGPRs to workgroup memory (56-59 → 30 ms on the
title) and the next steps of that kind are worth tens of percent, not the 60-100x needed.

**The checked (per-invocation) path, census.** `crates/shader/tests/diag_checked_census.rs`
(opt-in, `PSXRS_DIAG_CENSUS_DIR`) compiles every First Light compute program `fl1` dumped with
both translators. 69 programs; the wave model takes all 69; the per-invocation translation
takes **42** and its modules are **3.2x smaller** (34.6 vs 108 SPIR-V words per instruction).
Its 27 refusals are five operations:

| refusal | programs | lowering (shadPS4's design) |
|---|---|---|
| format conversion from the V# on load | 8 | typed buffer view or a decode in the shader |
| `v_writelane_b32` | 10 | write the lane's slot in workgroup memory, barrier only if read across halves |
| a read of another lane in a loop | 7 | subgroup shuffle / broadcast; wave64 = two subgroups through workgroup memory |
| `ds_write_b64` | 1 (`a2fcc356`) | two `ds_write_b32` |
| `v_cvt_f64_i32` | 1 | f64 → f32 lowering (shadPS4 `lower_fp64_to_fp32`) |

None is a design obstacle. The checked path today also copies every buffer in and out per
dispatch and takes no images: those are the two things the new path must add (§6.1).

## 4. The rest of the GPU path against shadPS4 (design study only, no code)

| area | psxrs now (measured) | shadPS4 | psxrs needs |
|---|---|---|---|
| compute | wave model: workgroup = wave, superstep state machine (§3) | structured IR, SSA, lanes are invocations; `LowerWave64Pass` adds shared-memory lowering only for ballot/readlane/elect in uniform flow | per-invocation structured translation, wave model kept as fallback for programs it refuses |
| submission | batch of 16 draws, submit, CPU fence wait; wave dispatches settle the ring and wait; image dispatches run synchronously; GDS write drains the recorder (§2.1: 286-330 ms of waits a frame) | one command buffer per stretch, `FlushPeriodically` submits with no CPU wait; labels and events written by the GPU at CP time | one stream: draws and dispatches recorded in order into one command buffer, submitted at a flip or every N, never waited on by the CPU except for a guest CPU read of GPU-written memory |
| memory reads per draw | re-read and hash buffers/textures/descriptors every draw (41-141 ms a frame) | buffer and texture caches keyed by address; page protection marks CPU-dirty ranges; only dirty ranges re-uploaded | psxrs already arms page protection (`track`: 96 k armed, 30 k write faults per 10 s); make the armed state the *only* check: an unwritten page is never re-read or compared |
| image binding of a wave dispatch | `memcmp` of every image's texels each dispatch (11.8 ms for `a2fcc356`) | `ImageFlagBits::CpuDirty`/`GpuModified` per image | the same dirty bits from the write watch |
| pipelines | `VkPipelineCache` on disk; synchronous creation on the recorder thread; 83 ms cold, 7-9 ms warm | persistent storage DB (shader binaries, pipeline keys), preloaded at boot; compiles synchronously | keep the disk cache; add a persistent cache of psxrs's own GCN→SPIR-V modules (12.7 s a warm run); preload and create every known pipeline on worker threads at boot; create unknown ones on a worker pool while the frame records others |
| stencil/depth as memory | gfx10 path reads stencil back (`gfx10/stencil_back.rs`); gfx7 path does not (§5.2) | texture cache resolves a T# at a depth target's address to the depth image (its depth or stencil aspect) | bind the depth image's stencil aspect view when a T# names the stencil plane |

## 5. Correctness issues

### 5.1 See-through faces, scalps and holed hair

**Symptom.** Faces and scalps look see-through (M7.md §29.2, `001-face.png`: Brent's eyes,
teeth and ear rims lit, the face skin the dark blue of his hood); Fetch's hair has dark holes
with 16 px staircase edges (`fl1` 014 @401 s, the pier).

**The draws land; the lighting is wrong.** Bisected with `PSXRS_DIAG_DRAW_OVERRIDE` on the head
(`a23c03ec`) and hair (`b1b4610c`) vertex programs, every pixel program they pair with:

| run | head/hair state | Fetch's hair at 014 |
|---|---|---|
| `fl1` | as the game sets it | dark mass, pink lit patches with 16 px block edges |
| `fl3` | `nocull+nostencil+depthalways` | the same |
| `fl5` | `nostencil` | the same |

The hair covers the same pixels in all three, so neither its stencil test, its cull nor its
depth test removes it; what differs from the console is the light on it. The depth census
(`fl4`, every draw's state printed once per program pair) shows the game uses reversed Z: the
head and hair draws are GEQUAL with depth write and stencil (reference 59, write mask 191, M7.md
§29.2); only 3 program pairs use EQUAL, so a depth-equal pass failing on position
non-invariance is **ruled out**. Rereading §29.2's capture with this in mind: the face is
there, lit like cloth in shadow.

**Faces and scalps: root cause §5.2** (the stencil plane). **Hair blocks: a second cause, open.**
Filling the stencil plane with 59 (`fl6`) changed the whole scene's lighting but left the hair's
16 px blocks. The tile size is `a2fcc356`'s group (16 x 16). The kernel builds per-tile depth
bounds with `ds_min_i32`/`ds_max_i32`, appends lights with `ds_add_rtn_u32`, and picks
tile-uniform values with 7 `v_readfirstlane_b32`. A tile that loses a light would light its
hair pixels in a block. **Probable:** a wave-model error in the group-wide LDS atomics or
readfirstlane across its 4 waves, or tile bounds that leave out the alpha-tested hair.
**Settling experiment:** run `a2fcc356` on one recorded input (W1c's comparison harness, §7)
on both translators and diff the per-tile light counts; or dump the light-list buffer
(`buffer_store_format_x` targets) and recompute the counts on the CPU from the depth image.
**Fix:** whichever the diff names; if it is the wave model, the lane path (§6.1) replaces it
for this kernel. **Gate:** `firstlight-walk` 014/016, hair lit without block edges.

### 5.2 The lighting kernel reads a stencil plane that is never in memory

**Evidence.** `fl3` (`PSXRS_DIAG_WAVE_TSHARPS`) prints each image a wave dispatch binds. The
main depth target is at `0x86b218000` with its stencil plane at `0x86bb18000` (`DB_STENCIL_READ_
BASE`). `a2fcc356` binds `0x86b218000` as a 32-bit float image (binding 4, `target true`: psxrs
binds the depth image) **and `0x86bb18000` as a 1920x1080 8-bit unsigned image (binding 14,
`target false`)**: psxrs reads it from guest memory. In the program (`a2fcc356.lst` 0x0a7c-
0x0af4) the texel loaded from that T# (table offset 0) is tested `v_and_b32 1, v7` and
`v_and_b32 4, v7`: per-pixel material bits. The head draw writes stencil reference 59 with write
mask 191 (M7.md §29.2). On gfx7 nothing ever copies the device's stencil to guest memory
(`gfx10/stencil_back.rs` does it only for gfx10), so the kernel sees stale bytes.

**Experiment** (`fl6`, `PSXRS_DIAG_STENCIL_FILL=59`). The plane's memory held **2,228,224
bytes, every one 0**, the first time the kernel read it. Filled with 59, the kernel's output
changed across the whole frame (the lit dock went flat grey, 014 @401 s against `fl1`'s), so
the kernel's lighting depends on this plane, and psxrs feeds it zeros: every character pixel is
lit as world material.

**Root cause: proven** that the kernel reads a plane psxrs leaves zero and that its output
depends on it; **probable** that this is the whole of the face and scalp symptom (a face lit as
cloth, as the capture shows). Settles in W1's gate. **Fix design:** in
`compute_wave_images`, a T# whose address is a known depth target's stencil plane binds a view
of that depth image's stencil aspect (`STENCIL` aspect, `R8_UINT` semantics), the same way the
depth plane already binds; no read-back. Second Son's `ce1675e0` is the same engine's pass and
gets the same binding. **Gate:** `firstlight-faces` shows faces and scalps skin-lit; the
`fl6`-style count shows the kernel reading the drawn stencil (non-zero where characters are); a
unit test that a T# at a stencil-plane address binds the stencil aspect.

### 5.3 Other picture faults

| symptom | evidence | cause | settling / fix | gate |
|---|---|---|---|---|
| flat saturated green on Fetch's calf and shoes | `fl1` 013 @371 s, `fl2` 022 @380 s | no placeholder colour exists in psxrs (searched); **probable**: a material class lit by the wrong branch, §5.2 | rerun after W1 | no unshaded green in `firstlight-walk`/`-faces` |
| Fetch's leggings' rips pale blue-grey | `fl2` 022 | skin seen through the rips lit as cloth: §5.2 (**probable**) | after W1 | rips show skin |
| white one-pixel halos along depth edges (boat rails, dock, Delsin's outline) | `fl1` 013, `ss1` 001 (both titles) | **open**: a pass that reads depth or stencil at edges; the stencil plane (§5.2) is the first suspect, since both lighting kernels read it | after W1, if left: `PSXRS_DIAG_SKIP_PIXEL` over the post passes after the lighting kernel, one at a time | no halos in `ss1`-style tutorial capture |
| heavy grain and blue cast in a dark scene | `fl1` 020 | grain is the game's film grain; cast **probable** §5.2 | recheck after W1 | captures match the PS4 reference look |
| missing textures | none found beyond the above in `fl1`-`fl6` and `ss1`: world, clothes, HUD and the billboard are textured | — | — | — |

Second Son's tutorial picture (`ss1` 001) is right apart from the halos.

## 6. Architecture verdict and design

**Verdict.** 60 fps is not reachable with the wave model as the main compute path. Its cost is
the shape of the generated code (state machine, selects, exchanges, page-table walks, ~240 live
Function registers), measured at 18% occupancy and 13% ALU use on the one kernel that owns the
frame; incremental work inside D1 (M7.md §29.3) halved it once and cannot find another 60-100x.
Even at zero compute cost the frame would still be 100+ ms, because the command stream waits on
the CPU for every batch. Both must change. The wave model stays as the fallback for programs
the new path refuses, so no title regresses.

Work units below are agent waves in the docs/04 sense: one focused change with its tests and
gate, sized for one implementer. They are not hours.

### 6.1 Compute: the lane path (per-invocation structured translation)

- **Lanes are invocations.** A GCN wave64 is 64 invocations of a workgroup (two Apple 32-wide
  SIMD groups); a 256-lane group is 4 waves. VGPRs are SSA values per invocation; SGPRs are
  uniform values every invocation computes (no workgroup words, no exchanges); EXEC becomes
  structured control flow.
- **Structurize the CFG.** `s_and_saveexec`/`s_cbranch_execz`/`s_or_b64 exec` become `if`/
  `else`; `s_cbranch_vccnz`/`scc` back-edges become loops. psxrs's checked path already
  translates straight-line and structured programs this way (42 of 69 First Light programs).
- **Cross-lane ops lowered only where they occur.** `v_readfirstlane`, `v_readlane`,
  `v_writelane`, a compare whose mask scalar code reads (ballot), `ds_swizzle`/DPP: subgroup
  operations inside a 32-lane half; across the two halves of a wave64 a workgroup-memory slot
  and one barrier, legal only in uniform control flow (shadPS4's `LowerWave64Pass` rule). A
  program that needs one in divergent flow goes to the wave model.
- **Bind, don't walk.** V#s and T#s are resolved at bind time into descriptors (the draw path
  already does this); a buffer access is a direct load from its binding, not three dependent
  page-table loads. Guest memory is already imported into the device (`host imports`: 17 live,
  6.66 GB), so a binding is an offset into an imported buffer, with no copy in or out.
- **Images** as the draw path binds them (sampled, storage, target aliases).
- **f64** lowered to f32 where the census shows it only converts (shadPS4's
  `lower_fp64_to_fp32`); software binary64 only in the wave model.
- **The five refusals of §3** get their lowerings; the gate is the census: every First Light
  and Second Son compute program compiles on the lane path, or is named with its reason.

Expected: `a2fcc356` from 132 ms to 1-3 ms, all compute together from 177-201 ms to under 10 ms
a frame. Cost: **8 units** (lane translation with images 3, cross-lane lowering 2, direct
bindings 2, fallback routing and census gate 1).

### 6.2 One command stream, no CPU settles

- Draws and dispatches are recorded in guest order into one command buffer per stretch, with
  pipeline barriers the tracker derives (a dispatch's stored range read by a later draw).
  Submitted at a flip, at a guest CPU wait, or every ~1 ms of recording; the CPU never waits on
  a fence except for (a) a guest CPU read of a page the GPU wrote (the write watch already arms
  pages; a GPU-written page faults on CPU read and waits for its submission) and (b) the flight
  limit of 2-3 frames.
- This removes `dispatches_done` settles, the synchronous image dispatch, the per-16-draw
  `retire_sent` wait and the GDS `Recorder::finish` drain. GDS and labels are written by the
  GPU (`vkCmdFillBuffer`/`vkCmdUpdateBuffer` into imported memory), as the queue already does
  for labels (M7.md §27.3).
- Why psxrs waits today: the describing thread reads guest memory on the CPU per draw, so any
  GPU write must land first. With bindings into imported memory (§6.1, §6.3) the CPU no longer
  reads draw data, so the reason goes away.

Expected: the 286-330 ms of waits a frame disappear; the frame becomes max(CPU describe, GPU).
Cost: **5 units**.

### 6.3 Per-draw CPU work

- Buffers bound in place in imported guest memory: no per-draw read, copy or hash (41-141 ms a
  frame now).
- Textures: a cache keyed by (address, layout), invalidated by the write watch's dirty pages
  (CPU writes) and by the tracker (GPU writes), like shadPS4's `CpuDirty`/`GpuModified` flags; no
  `memcmp` of texels (`kept::texels_for`, 11.8 ms per `a2fcc356` dispatch).
- Environment switches read once (`batch_draws`, `skipped` read `std::env::var` per draw).

Expected: describe under 3 ms a frame at 3,500 draws. Cost: **3 units**.

### 6.4 Programs and pipelines

- Persistent cache of psxrs's own translations (GCN hash + resources → SPIR-V), next to the
  `VkPipelineCache` (12.7-13.3 s a warm run today).
- At boot, create every pipeline the cache knows on a worker pool (MoltenVK compiles MSL in
  parallel through `MTLCompilerService`).
- In a frame, a missing pipeline is created on the pool while the recorder records the draws
  that do not depend on it; the draw itself waits (a correct picture first). Cold hitches then
  shrink to the one pipeline's compile instead of a frame's worth serially (850 x 83 ms cold).

Cost: **2 units**.

### 6.5 What stays

The write watch by page protection (M7.md §28.2), the presenter (0.5 ms a frame), audio, input
and the guest CPU path are not on the critical path and stay as they are.

## 7. Fix plan

Two lanes run side by side: **lane G** (one GPU-using implementer, since GPU runs go one at a
time) and **lane C** (CPU-only work: translation, caches, unit tests, offline census; no game
runs). Each wave closes on its gate, measured on `firstlight-walk` (pier, standing and walking)
and `secondson-load` (tutorial), with NFS13 absent or named.

| wave | lane | work (§) | units | gate |
|---|---|---|---|---|
| **W1** stencil plane | G | bind the depth image's stencil aspect for a T# at a stencil plane (§5.2); rerun the §5.3 rows | 1 | faces, scalps and rips skin-lit; no unshaded green; unit test; §5.3 rows re-judged |
| **W1c** lane path core | C | structured per-invocation translation with images and direct bindings, behind `PSXRS_DIAG_LANE_PATH`, wave model untouched (§6.1) | 4 | offline census: every program the checked path took, plus image programs, compiles; `cargo test` compares lane and wave outputs on recorded dispatches (`PSXRS_DIAG_COMPUTE_DUMP` inputs) |
| **W2** lane path live | G | route compute to the lane path first, wave model as fallback; time `a2fcc356`; settle §5.1's hair blocks with W1c's harness | 1 | `a2fcc356` and `ce1675e0` ≤ 3 ms (`PSXRS_DIAG_WAVE_TIME`, `fl1`-style trace); hair lit without block edges; pier frame ≤ 130 ms |
| **W2c** cross-lane lowering | C | the five refusals of §3, wave64 lowering in uniform flow | 3 | census: 69/69 First Light and every Second Son compute program on the lane path or named |
| **W3** one stream | G | single command stream, GPU-side labels and GDS, waits only for guest CPU reads (§6.2) | 5 | fence waits < 2 ms a frame (`batch times`); pier frame ≤ 40 ms; no new picture difference against W2 (`play.py frames` distances) |
| **W3c** module cache | C | persistent translation cache; boot preload and worker-pool pipelines (§6.4) | 2 | warm run: programs < 0.5 s total, no frame over 100 ms after the first scene's load |
| **W4** describe in place | G | buffers bound in imported memory; texture cache invalidated by the watch (§6.3) | 3 | describe < 3 ms a frame at 3,500 draws; **pier walking ≤ 16.7 ms median, p95 ≤ 20 ms**; Second Son tutorial the same |
| **W4c** guest float path (only if W3's settling read says so, §2.3) | C | SSE float ops to NEON, FPCR from MXCSR per block, x86 min/max and NaN rules kept | 2 | translator tests on the MXCSR modes; the busy guest thread's per-frame time ≤ 12 ms |
| **W5** stutter and residue | G | whatever W4's trace names above 1 ms a frame; the §5.3 faults still open | 1-2 | docs/11 §1: a few minutes of movement at 60 fps with correct pictures on both titles |

**Where it lands.** Correct pictures at W1 (the faults of §5.3 that W1's gate does not clear
are bisected in W5 with the switches below). The frame drops from ~300-460 ms to ~130 ms at W2
(compute gone, waits left), to ~30-40 ms at W3 (waits gone, per-draw describe left), and to
**60 fps at W4**. Total: 20-21 units (22-23 if W4c is needed), 11-12 on the critical lane G
path (W1 → W2 → W3 → W4 → W5), with lane C's 9-11 alongside. W2 waits on W1c; W3 needs W1c's
direct bindings; everything else in lane C is independent of lane G.

Second Son follows the same waves: its hot kernel is the same pass, and its 128 ms of waits
go at W3, so it reaches 60 fps no later than First Light.

**Diagnostic switches committed with this document** (`PSXRS_DIAG_*`, never for play):

- `PSXRS_DIAG_DRAW_OVERRIDE=<hash>[,<hash>]|*:<flag>[+<flag>]` (`renderer/draw_override.rs`):
  `nocull`, `nostencil`, `depthalways`, `nodepthwrite`, `flip`, `equal_lequal`,
  `equal_gequal`; prints each matched program pair's depth compare, depth write and stencil
  once.
- `PSXRS_DIAG_WAVE_TSHARPS` (`renderer/wave_tsharps.rs`): each distinct image a wave dispatch
  binds and each depth target's Z and stencil bases.
- `PSXRS_DIAG_STENCIL_FILL=<byte>` (same file): fills the stencil plane's memory before a wave
  dispatch reads it, and counts what it held (§5.2's settling run).
- `crates/shader/tests/diag_checked_census.rs` (`PSXRS_DIAG_CENSUS_DIR`): the §3 census.
