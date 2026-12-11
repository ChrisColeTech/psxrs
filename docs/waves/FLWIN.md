# W-FLWIN: inFAMOUS First Light on Windows

Worktree `D:\Projects\psxrs-flwin`, branch `wave-flwin`, from `gameplay-60fps` at `cc9c005a`.
Title CUSA00575 (`D:\Projects\psxrs\games\FirstLight`), `lift` backend, two-process lift peer,
Vulkan on an RTX 5090 (bus 02 for correctness runs, bus 04 for speed runs). Host: Core Ultra 9
285K, 2x RTX 5090, Windows 10.

Owner's goal (2026-12-11): no crash, no stutter, as near 60 fps as this machine gets, a correct
picture. The deliverable is `firstlight-play` reaching controllable gameplay with those four
properties, not a diagnosis.

References, read-only (docs/00 §2: GPL-2 ones are studied and reimplemented, never copied; a
value taken from one is `reference-matched` with file:line): `D:\Projects\PS4Recomp` (GPL-2),
`D:\Projects\rps5e` (GPL-2), `D:\Projects\rpcsx` (GPL-2), `D:\Projects\Kyty` (MIT).

## Plan, by blocker

Each item: the evidence that names it, the fix, the test, the run that verifies it. An item is
entered in "Results" below with its commit when it lands.

### A. Crash and guest stop (first)

A1. **The stop at about 6.3 s**: `draw command buffer 6 ... PM4 packet at word 2343: guest
memory: a draw reads 0x21dfe000 bytes at 0x848022000` (`renderer/stages.rs::within_limit`, a
read over the 256 MiB limit). First step: the whole message and the draw's registers from a
run with `PSXRS_DIAG_DRAW_TRACE`, to name which read it is (index bytes, a V#, a T#, a table).
Hypothesis: the range is derived from index data that is stale or not the draw's (the lead's
brief); disproved if the index bytes in guest memory at the draw are sane and the arithmetic
is right. The fix follows what the read turns out to be. Reference for the extent of a V# and
of an index buffer: PS4Recomp `3rdparty/gcn-recompiler/src/shader_recompiler/ir/passes/
resource_patching_pass.cpp:310-317, 425-428, 459-467` (already recorded in
`renderer/vertex_range.rs`), and each reference's draw-index packet handling (lines recorded
with the fix).

A2. **The access violation about 7.6 s in, no log.** A stack with cdb attached by PID to the
harness-started player (`sxd av`, second-chance `kn`), in the lift peer and in the host.
Compare the Windows-only paths (two-process peer, F6 in-image sync, GuestView section mirrors,
page-protection write watch) with the Mac's single-process path where the stack points.

A3. **`wave_f64` crashes** (`PSXRS_VULKAN=1 PSXRS_GPU_BUS=02 cargo test -p gpu --test
wave_f64`): a stack for it too; program `a8b68717` (exposure) takes the wave model on
`v_cvt_f64_i32`. Fix the crash; then translate `v_cvt_f64_i32` on the lane path if the title
still needs the wave model only for it (docs/20 §8.2). References: rps5e
`crates/ps5shader/src/translate/float.rs`, rpcsx `rpcsx/gpu/lib/gcn-shader/shaders/rdna.glsl`,
Kyty `source/emulator/src/Graphics/ShaderParse.cpp` (lines recorded with the fix).

A4. Whatever stops the route after these, in the order the runs show it: `firstlight-smoke`
(60 s), `firstlight-title` (120 s), then `firstlight-play` (660 s).

### B. Stutter

Only once the route runs. `py scripts/play.py stalls <run> <from> <to>` and the frame rows
name the multi-second stalls; `PSXRS_DIAG_RETIRES`, `PSXRS_DIAG_PASSES` and the measured
timers name their cause (shader and pipeline compiles on first use, wave settles, write-watch
first passes). Candidates from the references: a pipeline and module cache kept across runs
and compiled off the command thread (rpcsx `rpcsx/gpu/Cache.cpp`, PS4Recomp's shader cache;
lines recorded with the fix).

### C. Frame rate

On bus 04 alone (`firstlight-bench`, then the play route), with CPU load recorded. The Mac
lane's split of the pier's frame (docs/20 §15.1: packet runs, wave settles, device time) is
the starting list; this machine's own split decides the order. docs/20 §8.1 (deferred image
write-back) and §8.4 (packet-run cost) are the known candidates.

### D. Picture

The four GFX-FL fixes are in the base. What the Windows contact sheets still show wrong is
listed here from the first clean route, then traced with `PSXRS_DIAG_PASS_DUMP`. Known open
from the Mac lane: pale upright bands (GFX-FL "still open"), one bright-pink frame in a camera
turn, a compute dispatch's samples not reading `FORCE_DEGAMMA`. Not redone: what docs/20 §6
ruled out (the lighting dispatch, the presenter, an unbound texture).

## Expected files

`crates/gpu/src/services/renderer/*` (the draw's reads), `crates/gpu/src/services/platform/*`
(wave model, section views), `crates/shader/src/{lane,wave,translate}` (the f64 opcode),
`crates/os` (Windows-only sync or memory gaps), tests beside each, this document.

## Verification

Per fix a unit test that fails before and passes after; device tests opt-in. Gates at each
commit: `cargo fmt -p <crate> -- --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace` (with `PSXRS_SPIRV_VAL`), `cargo test -p cli --test style`.
Real runs from `D:\Projects\psxrs` with this worktree's host relinked into
`games\FirstLight`: frames, fps mean, frame-time median/p95/p99, stalls, how the run ended, and
the picture as read from the contact sheets.

## Results (2026-12-11)

Commits on `wave-flwin`: `563445a7` (A1, A3), `62954bf0` (A4, C1, C2), `3262aaa9` (C2, C3),
then this document. Runs are `py scripts/play.py <scenario> --exe games/FirstLight/FirstLight.exe`
from `D:\Projects\psxrs`, the host relinked from this worktree; every run folder was deleted
after its numbers were taken.

### A. Crash and stop

**A3, and the 7.6 s access violation (they were one).** Diagnosis: cdb on `wave_f64` shows the
fault inside `nvgpucomp64` under `vkCreateComputePipelines`
(`WaveBank::create` <- `WaveRunner::run`). Masking the program's f64 instructions one at a time
(a scratch copy of the test, deleted) showed every one of them alone kills the compiler, and
`spirv-val` on the dumped module names it: `GLSL.std.450 FindUMsb: expected all operands to
have the same bit width as Result Type`. The wave model's binary64 asked for the highest bit
of a `u64`; MoltenVK took it, the NVIDIA compiler dereferences null. A second fault in the
same module: an `OpSelect` typed `u64` over two booleans (`binary64_shift.rs`). In the title it
is program `a8b68717` (exposure), the one program the lane path refuses.
Fix: `wave/emit/binary64_msb.rs` finds the bit from the two 32-bit halves; the select is typed
bool. Tests: `crates/shader/tests/wave_binary64.rs` (the module validates; no extended
instruction has a 64-bit operand; both failed before), device `wave_f64` passes on the RTX
5090 (bus 02; all 64 lanes of every operation equal to the host's `f64`).
Not done: `v_cvt_f64_i32` on the lane path. The wave model now runs it, 0.14 ms a dispatch.

**A1, the stop at 6.3 s.** Diagnosis: the read is not index data (the hypothesis is
disproved: the draw's indices and vertex range are sane). It is a storage buffer, binding 7
of the pixel program: V# at 0x848022000, stride 2, 284,160,000 records, 542 MiB, a pool the
title describes whole. The title mapped that pool in two calls, so on Windows it is two
sections (0x848020000 + 0x20000000, 0x868020000 + 0xb7ff0000), and `HostSpans::range` asked
for one section to hold a range; with none, the draw fell to the copying path and its 256 MiB
limit. The Mac's single window is one section, which is why it never showed there.
Fix: the device's views are placed at their guest addresses inside one 16 TiB reservation
(`guest_import_views.rs::Window`, placeholders as the runner's own views use), so sections
that are neighbours in the guest are neighbours in the host, and a range is held by a run of
sections (`host_span_runs.rs`). A view whose place is taken is mapped anywhere, as before,
and a run that is not contiguous is not a span. Tests:
`platform/tests/host_span_runs.rs` (the run arithmetic with the title's own numbers; on
Windows, two real neighbouring sections read as one run of host memory, and two apart are
not). The errors now name the binding and the V# or T#.

**A4, the driver dying in a thread of its own** (2 of 6 smoke runs after A1/A3, 24 to 29 s in:
null dereference at `nvoglv64+0x1b920d` on a driver worker thread). Every module of the title
was dumped (`PSXRS_DIAG_SHADER_SPIRV`, now also the lane modules) and validated: 25 of 216
were invalid, of two kinds. (1) `gl_FrontFacing`'s variable was declared inside the function
(`backend/spirv/inputs.rs`), once per read. (2) A float view of a value, made inside a block
entered only where a lane runs (`guarded.rs`, `updates.rs`), stayed in the emitter's table and
was used after the block, which it does not dominate (the FXAA pixel program 9c75f6a3, the
tiled lighting lane, others). Fix: the face is declared with the other inputs; the views made
in a guarded block are forgotten at its end. Tests: `crates/shader/tests/module_scopes.rs`
(both failed before). After: all 216 modules validate, and no run since has died that way
(8 smoke runs, 3 play runs).

**One device loss, not explained.** The first play run after A4, on bus 02, ended at 194 s
with `VkResult -4` at a queue submit, in the intro's text crawl, at 3 fps (before C1 to C3).
Per the grant nothing more was run on bus 02; every later run was on bus 04, where the same
route ran to its end three times. Candidates not tested: the watchdog on a long submission
(the frame then spent 200 ms in dispatches storing across the bus), or a fault of ours that
C1 hides.

### C. Frame rate (title screen, `firstlight-smoke`, 60 s, bus 04 alone, load 9 to 13 %)

| State | fps | median ms | p95 | p99 |
|---|---|---|---|---|
| base `cc9c005a` | no frame after 6.3 s (stop) or 9 s (crash) | | | |
| A1 + A3 + A4 | 3.9 | 271 | 282 | 289 |
| C1 lane ranges copied | 14.3 | 69.6 | 73.0 | 79.3 |
| C2 image memory kept | 22.7 | 41.8 | 42.9 | 46.0 |
| C2 images kept whole, C3 | 26.7 | 35.1 | 35.9 | 38.4 |
| C1 with the 8 MiB limit | 31.8 | 29.1 | 30.1 | 33.5 |

(The fps column is the harness's per-frame figure over the whole minute, boot included; the
steady title is 3.9, 14.5, 23.9, 28.6 and 34 fps.)

**C1. A lane dispatch's stores crossed the bus one by one.** `PSXRS_DIAG_DISPATCH_TIMES`: the
skinning program 929b8015 over 198 groups took 15.7 ms, about 100 dispatches of it a frame
195 ms. Its ranges are small (seven read, about 100 KiB each; three stored, 152 KiB each),
bound in place in imported host memory, which a card with memory of its own reaches across
PCIe. With the read ranges copied into device memory: 13.4 ms. With the stored ones too:
0.2 ms. Fix: `wave_lane_copy_plan.rs`; the scratch ring is device-local
(`resources/local_buffer.rs`), 256 MiB on such a card. A range another range of the dispatch
overlaps (one of them stored) stays in place, as does one over 8 MiB or past 32 MiB a
dispatch, and every range on a device that shares the host's memory (the Mac is unchanged).
A stored range is copied back whole: reference-matched, rpcsx `rpcsx/gpu/Cache.cpp:718-730,
739-754`. `PSXRS_DIAG_LANE_IN_PLACE=1` turns the choice off for an A/B.
Tests: `platform/tests/lane_copy_plan.rs`.

**C2. Images made and destroyed every frame.** Sampling the command thread with cdb (24
non-invasive stack dumps): a third of its working samples were in `D3DKMTCreateAllocation` /
`DestroyAllocation2` under `Image::create` and `Allocation::drop`: the title replaces five or
six targets a frame at the same addresses, and each dispatch that reads part of a target makes
an image for it (3.9 GB of them every 10 s). Fix: `resources/memory_pool.rs` (an image's own
memory, by type and size) and `resources/image_pool.rs` (the image with its view, by
everything it was made with); both bounded, both emptied by the context before its device.
Tests beside each.

**C3. Environment reads at every draw.** The same samples: `GetEnvironmentVariableW` under
`stream_trace::described`, `draw_trace::skipped` and `batch_draws`, `compute_dump::dump`,
`programs::dump`. Each now reads its variable once.

### B. Stutter, and the pier

`firstlight-play` on bus 04, twice to its end: at `62954bf0` 175 of 175 steps, 321 s, exit 0
(reported failed only for the module store's line, side findings); at `3262aaa9` 175 of 175
steps, 330 s, exit 0, **completed**, 2,682 frames. The route is title, NEW GAME, the boat
cutscene, the "two years earlier" card, the pier with the HUD (from about 230 s in the first
run, 190 s in the second), then stick and Cross presses that turn the camera.

Pier at `3262aaa9` (`play.py frames`, cdb sampling stopped the player now and then between
250 and 290 s): 200 to 245 s 235 frames, 5.2 fps, median 202 ms, p95 264, p99 270, worst
284; 295 to 325 s 157 frames, 5.3 fps, median 205 ms, p95 255, p99 259, worst 261; load 12
to 13 %.
Pier at `62954bf0`, 230 to 319 s: 426 frames, 4.79 fps, median 223 ms, p95 287, p99 309,
worst 1,369 ms; load 12 to 42 %, player 130 % of a core. `play.py stalls` puts the time in
the write watch's looks: 19.9 s of looks in the 290 frames it calls "reads" (69 ms a frame),
then descriptor reads (11 ms a frame). The pier draws about 2,600 draws a frame, and each
look walks its range's pages; a V# over the 542 MiB pool is 138,000 pages. The Mac's tracker
answers a range found clean without walking it (`single_process/access/track_clean.rs`); the
Windows tracker (`lift_protocol/write_watch*.rs`) has no such answer. cdb samples of the
command thread at the pier agree: 12 of its 44 working samples are in
`write_watch::harvest::harvest` (the word-by-word walk of a look's pages under the stripe
locks) under `Push::report` <- `Tracker::query` <- `watch_many` <- `LookBatch::batch` <-
`draw_looks::look_once`; the device shows 0 to 3 % use there. That is the next cut at the
pier, and it was not started: the `Block` trait already gives the runner's fault count
(`faults()`), so a range a look found wholly armed can be remembered with that count, the
host's own disarming writes and the layout's generation, and answered without the walk while
all three stand. It is the part of the watch a wrong answer of which shows a stale texture,
and it needs its own tests.

Stalls over 1 s: five in every run's first 12 s (boot: 2.1 s at most, pipelines made at
their first draw), and the cutscenes' first frames (804 ms median over 8 frames, 2.3 s at
most, 91 pipelines). No pipeline is compiled ahead of its first use on this path.

### D. Picture (read from the sheets of the play run)

Right: the title (logo, warm city lights, the two figures), the menu, the loading card, the
boat cutscene (the brother's face and jacket lit, the boat, the dock), Fetch's face in close-up
(skin, eye make-up, piercings, dark hair with pink strands), the pier (boat, railings, city
lights, the guard's torch beam, HUD ring and minimap).
Open:
- One capture of the `62954bf0` run (the last, in a fast camera turn with motion blur) has a
  second face drawn away from the head, low and to the left. None of the twelve sheet frames
  of the `3262aaa9` run has it; the captures between them were not all read. docs/16 §5.1
  has see-through faces on the Mac before this wave; whether C1 moves anything here was not
  separated (`PSXRS_DIAG_LANE_IN_PLACE=1` on the pier route would say).
- The hair at the pier is pale pink all over under the torch. GFX-FL judged the same picture
  right against the console's; not rechecked here.
- Not looked for: GFX-FL's pale upright bands and the bright-pink frame.

### Device tests (opt-in, RTX 5090, bus 04, `--test-threads=1`)

`wave_f64` 1, `wave_model` 8, `lane_path` 8, `lane_path_images` 6, `lane_aliases` 2,
`lane_lowering` 6, `store_channel_order` 2, `device_textures` 5, `device_degamma` 1,
`device_draw` 1: all pass. `lane_path`, `lane_path_images`, `lane_aliases` and
`lane_lowering` pass again with `PSXRS_DIAG_LANE_IN_PLACE=1`, so both bindings of a range
are run on this card. Two tests of `lane_path` asserted two ranges bound in place; on a card
that copies by choice they now accept either binding, and in place with the variable. The
whole device suite was not run.

### The other titles (shared code)

- **Tetris Forever** (`target/packages/tetris-slots` relinked with this host, `tetris-smoke`,
  bus 04): completed, exit 0, 566 frames in 27 s, median 16.7 ms, p95 17.3, p99 17.6; the
  capture at 27 s is the Gold Master Series card.
- **Neptunia** (`target/packages/neptunia-slots` relinked): not run. The package's manifest
  names its dump on `P:`, which this machine does not have (the dump is under
  `E:\Games\PS4\DUMPS`); the player ends in 1.2 s with "not a PlayStation source this build
  reads", before the host does anything of this wave's.

### What was taken from the references

- rpcsx `rpcsx/gpu/Cache.cpp:718-730, 739-754` (GPL-2, studied, not copied): a buffer the GPU
  wrote is written back to guest memory over its whole range. reference-matched in
  `wave_lane_copy_plan.rs` (C1).
- Nothing else of this wave's fixes came from a reference: A1, A3 and A4 were faults of ours
  that the validator and the debugger named, C2 and C3 were found by sampling. The plan's
  other reference items (a pipeline cache filled ahead of use, the f64 opcode on the lane
  path) were not reached. Kyty: nothing ported, so no `PROVENANCE.tsv` row.

### Not done

- 60 fps. The title is at 34 fps (29 ms: the device's draws 14 ms and dispatches 6 ms a
  frame, the command thread's packet runs the rest), the pier at 5 fps (the write watch's
  looks, above).
- Draws still bind guest buffers in place in imported memory (`renderer/bound.rs`), which
  this card reads across the bus as the lane dispatches did; a draw's small ranges could be
  copied the way C1 copies a dispatch's. Not measured apart.
- Pipelines are still made at their first draw (the boot's and each new scene's stalls).

### Side findings

- At quit the lift image sometimes ends with exit code 1 (`DONE 1 ...` in `lift-run.log`),
  which the harness reports as a runtime fault of a run that completed: 1 of 4 smoke runs.
- The module store's closing line said "0 refused", which the harness reads as a fault, so
  every completed run was reported failed. The line now names refusals only when there are
  some (`module_store.rs::line`, tested).
- The workspace gate (clippy, then tests) beside a game run starves the player: a title
  that had stood at 4 fps showed no frame for 25 s under it.

## Round 2: plan (phase 1, 2026-12-11)

Base `f930686b` on `gameplay-60fps`, worktree `D:\Projects\psxrs-flwin`, branch `wave-flwin`.
The deliverable of this phase is this plan and the measurements under it; no product code
changed. Order of the work: crashes and device loss, then stutter, then frame rate, then
picture. Every number below is from a run listed in §R2.1 unless it cites round 1 above.

### R2.1 Runs and tools

Host: `cargo build --release -p cli` in this worktree, then `target\release\psxrs-build.exe
relink --outdir D:\Projects\psxrs\games\FirstLight -o FirstLight --priority below` with
`PSXRS_LLVM_MINGW=D:\Projects\psxrs\dist\psxrs\toolchain\llvm-mingw` (7 s; "lift-image.exe:
unchanged"). All runs on bus 04, alone on that card, harness load 9 to 14 %, from
`D:\Projects\psxrs`: `py scripts/play.py <scenario> --exe games/FirstLight/FirstLight.exe
--bus 04 --seconds N [--env ...]`.

| Run | Scenario, seconds | Env | Purpose |
|---|---|---|---|
| p1 | firstlight-play, 310 | - | cold module store (the relink's first run); cdb at the pier |
| p2 | firstlight-play, 240 | `PSXRS_DIAG_RETIRES=1`, `PSXRS_WATCH_GAPS=1` | warm; cdb on title |
| eA..eD | firstlight-smoke, 32 | experiment toggles (§R2.4) | title A/B, interleaved |
| pD | firstlight-play, 240 | `PSXRS_EXP_COPY_CB=65536` | pier with constant buffers copied |
| pC | firstlight-play, 235 | eC's toggles, `PSXRS_DIAG_DISPATCH_TIMES=1` | pier GPU split |

Tools: the per-10 s `lift progress measured timers`, `renderer`, `graphics` and `draw path`
lines of `player.out.txt`, divided by that bucket's frame count (a scratch parser); `play.py
frames` and `play.py stalls`; `nvidia-smi --query-gpu=utilization.gpu -lms 250` on bus 04 and
the harness's own `gpu1 ... %` column; non-invasive cdb stack samples
(`cdb -pv -p <pid> -c "~*kc 40;qd"` with this worktree's PDBs, 50 at the pier, 8 on the
title, every 0.2 s). The session is not elevated, so ETW sampling (`xperf`, `wpr`) was not
available. cdb stops the process for about 0.7 s a sample: frames in a sampled window are
not used for timings (the pier window 245 to 300 s of p1 is excluded for that reason).
After the experiments `games\FirstLight` was relinked again from the clean tree at
`f930686b`, so the build holds no experiment.

### R2.2 Where the frame goes (measured)

**Title** (p1, 8 to 20 s, warm or cold alike): 403 frames, 33.9 fps, median 29.0 ms, p95
29.9, p99 30.8. GPU busy 72 % (harness, eA) = about 21 ms of the 29 ms frame. The command
thread is busy in 9 of 16 cdb samples and waits on fences in 4: the title is GPU-bound
first. Command-thread work a frame (p1 bucket 10 to 20 s, 345 frames): packet runs 11.6 ms,
renderer reads 6.2, programs 2.8, draws 1.9, wave settles 2.5, batches 1.2.

**Pier** (gameplay with the HUD, from about 171 s; window 175 to 235 s):

| | p1 (cold) | p2 (warm) | pD (copies) |
|---|---|---|---|
| frames, fps | 706, 11.8 | 724, 12.1 | 684, 11.4 |
| median / p95 / p99 ms | 76.6 / 101.9 / 131.1 | 75.7 / 99.4 / 135.4 | 78.3 / 105.9 / 159.3 |
| GPU busy (harness / nvidia-smi) | 53 to 58 % / 37 % with cdb | 52 to 56 % / 55 % | 39 to 41 % |

Round 1's pier (5.2 fps, median 202 ms, 69 ms a frame of looks) **is not reproduced on
this base**: at the same place the pier runs at 11.8 to 12.1 fps, and the write watch's
looks cost 3.3 to 4.5 ms a frame. Why round 1 saw 202 ms is not known (its run folders are
deleted; its window may have overlapped cdb sampling, which stalls the player).

The pier's command thread (p2, bucket 211 s, 129 frames, mean frame 77.5 ms) spends
66.3 ms in timers, 7.8 ms in renderer phases and 1.7 ms in tracking a frame: 75.8 ms, so
the frame is the command thread. cdb on it (p1, 50 samples): 36 busy, 12 waiting on fences,
2 idle; the guest process (`lift-image`, 15 samples of all threads) is waiting in every
sample. Per frame:

| Cost (exclusive timers, p2 211 s) | ms | count |
|---|---|---|
| wave settles (waits for wave-model runs, `wave_batch.rs`) | 23.9 | 8 |
| packet runs (PM4 parsing and register writes, outside the timers inside) | 15.7 | 51 |
| draw packets | 4.8 | 959 |
| pool takes | 3.9 | 1,266 |
| bindings | 3.5 | 2,096 |
| watch looks | 3.3 | 990 |
| first passes | 2.4 | 1,048 |
| program checks, streams, descriptor words, DMA, texture set-ups | 6.0 | |
| renderer phases (reads, programs, draws, batches; inclusive of some above) | 7.8 | |

The draws (about 1,050 a frame) cost about 30 µs each on this thread. Of the 47 working
cdb samples, 28 are under `execution::draw`, 9 in recording (`record_overlapped`), 7 in lane
dispatches (`DispatchState::lane`), 8 in `draw_looks::look_once`, and 5 to 7 in the timers
themselves (`RtlQueryPerformanceCounter`, `Instant::now`: 2.1 million `hazard-lock` spans in
10 s at the title).

**Boat cutscene** (60 to 175 s, the part a player sees first after NEW GAME; p2, warm):
558 frames, 4.9 fps, median 135 ms, p95 399, max 2,489. Per frame in its worst buckets:
watch looks 29 to 100 ms (1,800 to 6,300 looks, 16 µs each), wave settles 21 to 96 ms (to
303 ms in p1), packet runs 15 to 59 ms. Over the whole of p2 the watch was asked 13.1
million looks covering 13.4 billion pages (`watch batches` line): about 1,000 pages a look
on average, while 94 % of single looks are one to four pages (`watch gaps`). A few looks
over very large ranges carry the cost.

**Stalls over 1 s with a warm module store** (p2): 1,836 ms at 3.4 s and 2,042 ms at
6.5 s (boot), 2,489 ms at 66.9 s (loading), 1,092 and 2,064 ms at 91.6 and 93.7 s and
1,125 ms at 134.2 s (cutscene). The store gave 2,683 records (1,796 modules, 873 pipelines
and 77 wave pipelines queued in 269 ms at boot) and only 2 modules were made in a frame in
the whole run. **So round 1's "pipelines made at their first draw" holds only for a cold
store**: p1, the first run after the relink, made 1,777 modules, 72 wave pipelines and 23
pipelines in frames. The warm stalls have another cause, not yet named.

**Wave settles by cause** (p2, whole run, `PSXRS_DIAG_RETIRES`): runs all in flight 6,027,
label landing 4,368, GDS 4,284, wave alone 2,491, lane parts full 329, lane alone 1.

### R2.3 Hypotheses tested

1. *The pier is CPU-bound in the Windows write watch.* **Disproved on this base**: the
   pier is CPU-bound in the command thread, but the watch is 3.3 to 4.5 ms of its 76 ms.
   The watch does dominate the boat cutscene (to 100 ms a frame), so a clean-range answer
   is still on the list (C4), ranked by what it saves there.
2. *The rest is spread across the command thread.* **Holds**, with two large single items:
   wave settles (24 ms at the pier, to 300 ms in the cutscene) and packet runs (16 ms).
3. Not in the brief, found: **the GPU is a second bound.** The title's device work is about
   21 ms a frame, the pier's about 42 ms (55 % of 77 ms). Draws read their constant and
   storage buffers in place in imported host memory, and draw memory itself is allocated
   from a host-memory type, so both cross PCIe (§R2.4).

### R2.4 Experiments (throwaway, reverted, never committed)

Two toggles were added for these runs only and reverted (`git checkout` of both files):
`PSXRS_EXP_LOCAL_DRAW=1` made `HostBuffer::create` (`platform/resources/buffer.rs`) take a
`DEVICE_LOCAL | HOST_VISIBLE | HOST_COHERENT` type when one exists (type 4 on this card,
heap 0, 31.4 GiB: resizable BAR) instead of the first `HOST_VISIBLE | HOST_COHERENT` type
(type 2, heap 1: system memory); `PSXRS_EXP_COPY_CB=<bytes>` made `renderer/bound.rs` copy a
draw's read-only buffer of at most that many bytes through the existing copy path instead of
binding it in place. Title, 10 to 30 s, interleaved A, B, C, D:

| Run | Toggles | fps | median ms | p95 | GPU busy |
|---|---|---|---|---|---|
| eA | none | 34.4 | 29.1 | 29.8 | 72 % |
| eB | local draw memory | 35.2 | 28.1 | 28.8 | 69 to 71 % |
| eC | local + copy ≤ 64 KiB | 38.2 | 25.6 | 26.5 | 44 % |
| eD | copy ≤ 64 KiB | 38.9 | 25.6 | 26.5 | 47 % |

The title's last capture of eA and eD is the same picture. Copying small read-only buffers
takes the title's device time from about 21 ms to about 12 ms, and the title becomes
CPU-bound at 25.6 ms. At the pier (pD) the device's share fell from 55 % to 40 % (about
42 to 31 ms) and the frame did not move (78.3 ms median; the command thread bounds it; pool
takes rose 3.9 to 4.6 ms and batch waits fell 1.8 to 0.7 ms).

pC adds `PSXRS_DIAG_DISPATCH_TIMES=1`, which waits for every dispatch alone, so its frame
times (6.8 fps) are not a speed result; its device times are the pier's compute split. A
block of 2,000 dispatches (about six pier frames: the tiled lighting program `a024efc6`, groups
120×68, runs 6 times in it) took 175 ms of device time, about 29 ms a frame measured one by
one. Of it, single-group lane dispatches of six programs (`bce6a7d4`, `c0b7f5cf`,
`c64d37a1`, `3896f5e9`, `13c4f97c`, `52553819`) are 924 dispatches and 89 ms of the block,
about 15 ms a frame at about 0.1 ms each; the lighting pass is about 0.9 ms a frame; the
skinning program `b25ba5f7` (round 1's C1) 0.9 ms. The Mac counted about 200 one-group
dispatches a frame at about 8 ms together (docs/20 §15.1).

### R2.5 The plan, ranked

Each item: cause and evidence; fix and the reference design it follows; files; the test
that fails before and passes after; the run that proves it; expected saving; risk.

**A. Crashes and device loss**

A1. *Device loss, `VkResult -4`, bus 02, once (round 1, 194 s, at 3 fps before C1).* Not
reproduced on bus 04 in seven route runs since (round 1's three, p1, p2, pD, pC). Nothing in
the host reports what the device was doing: no `VK_EXT_device_fault` or
`VK_NV_device_diagnostic_checkpoints` use exists (`rg` over `crates/gpu`). Fix: enable both
when the device has them; on `ERROR_DEVICE_LOST` print the fault's address and kind and the
last checkpoint (the submission's label and its first draw or dispatch), then stop as now.
Files: `platform/device.rs` (extensions), `platform/queue.rs` (the loss path), a new
`platform/device_fault.rs`. Test: the report's text from a fake fault record names the
address, the kind and the checkpoint (fails before: no report). Run: `firstlight-play`
on bus 02 under the grant, twice, stopping at the first loss; with a loss the report names
the work, without one the item stays open with two clean runs recorded. Saving: none. Risk:
none to the picture; the extensions are only enabled, never relied on.

A2. *The lift image exits 1 at quit.* Reproduced in p1: `lift-image exited exit code: 1:
DONE 1 0 0 0 0 0 7fff000000000048 140a6a6a0 3` at the time limit. Cause (from the runner's
text, `lift/runner_transport_c/ending.rs`, `runner.rs:87-99`): when the host stops the run,
main's pending host call fails, `lx_ending` sets `halted=1`, and main returns
`c.halted?1:0`, the same code as a guest fault. Whether it happens depends on main being in a
host call at the stop. Fix: a host-requested stop sets a halt of its own (3) and main returns
0 for it; `lift_protocol/run.rs` reads `DONE 3` at its own stop as a clean end. The runner is
generated and compiled at relink, so this is a relink, not a rebuild. Test: the generated
runner text returns 0 for halt 3 and 1 for halt 1 (`lift/tests/runner_self.rs`), and
`run.rs` reports a stopped run as completed (fails before). Run: `firstlight-smoke` four
times: every `DONE` is `DONE 3` or `DONE 0`, harness exit 0. Saving: none. Risk: a real
fault reported as a stop; the test holds that `lx_ending` from a failed call while the host
is **not** stopping still sets 1.

**B. Stutter**

B1. *Warm boot and loading stalls of 1.8 to 2.5 s* (p2: 3.4 s, 6.5 s, 66.9 s), with no
module or pipeline work in their frames. Cause not named. First step: cdb samples of every
host thread from 2 to 8 s of a smoke run (the stalls are in the first 8 s every run), plus
`PSXRS_DIAG_IMPORTS=1` (86 imports, 7.0 GB live at the title: an import of a large section
is a candidate) and the `new targets` line. The fix follows what the samples show; the plan
row is reopened with it. Run: `firstlight-smoke` ×2, no frame over 250 ms after the first
frame. Saving: about 4 s of boot stall, 2.5 s at loading.

B2. *Cutscene stalls of 1 to 2 s and 4.9 fps* (p2, 60 to 175 s): the frames are wave settles
(21 to 300 ms), watch looks (to 100 ms) and packet runs (to 59 ms). They are fixed by C1
and C4 below; B2 is the run that proves them: `firstlight-play`, window 60 to 175 s, no frame
over 250 ms, median under 50 ms.

B3. *Cold module store.* Any change to the inputs of `crates/gpu/build.rs` (the whole
`shader` crate, `Cargo.lock`, six `gpu` files) empties the store, and the next run makes
every module in a frame (p1: 1,777 modules, 2.25 s at boot). This is by design and costs the
owner one slow run after such an update; no change planned. A build that the owner plays is
warmed by one smoke run before it is handed over.

**C. Frame rate** (ordered by measured saving)

C1. *Wave settles: 24 ms a frame at the pier, 21 to 300 ms in the cutscene.* The command
thread waits on fences in 24 % of its pier samples. Causes as counted (§R2.2): "runs all in
flight" (the stream's fixed set of runs is used up, so the oldest is waited for), "label
landing" and "GDS" (a host read of a label or the GDS that a run will write), "wave alone".
Fix, in this order, each measured alone: (a) more runs in flight, sized from the count of
runs a pier frame uses; (b) GDS kept on the device between dispatches and read back only
when the guest reads it (rps5e's GPU-dirty pages that fault in their download,
`crates/ps5gpu/src/memory/region.rs:5-44`, GPL-2, design only; docs/20 §8.1 is the same
idea for images); (c) a label write that waits only for its own run. Files:
`platform/wave_stream*.rs`, `platform/wave_flight.rs`, `renderer/compute_state_gds.rs`.
Tests: device tests (opt-in) that two runs' stores both land after a later read, and that a
GDS value read after N dispatches equals the last one's; unit test that a full set of runs
grows instead of waiting (fails before). Run: pier and cutscene windows with
`PSXRS_DIAG_RETIRES=1`: "runs all in flight" near 0, wave settles under 5 ms a frame at the
pier. Saving: about 19 ms at the pier, 60 to 250 ms in the cutscene. Risk: a host read of
stale GPU output (black or old picture); the device tests and a capture comparison of the
pier hold it.

C2. *Draws read constant and storage buffers across PCIe* (§R2.4): copy every read-only
buffer of at most 64 KiB into draw memory, and allocate draw memory from a device-local,
host-visible type where the device has one with a large heap. rpcsx re-uploads objects under
a page at every use and watches only larger ones (`rpcsx/gpu/Cache.cpp:709-716`, GPL-2,
design only). Files: `renderer/bound.rs`, `platform/resources/buffer.rs`,
`platform/render/draw_memory.rs`, `constants` (the limit). Coherence: the copy path already
serves buffers no section holds; a pending device write to the range is finished first
(`DeviceRenderer::live_reads`) for in-place reads, and the copy path must do the same: test
that a draw reading a range a dispatch wrote one draw earlier gets the dispatch's value
(device, opt-in), and the unit test of the choice (≤ 64 KiB copied, larger or stored in
place). Run: title (eA vs the build) and pier with the harness's GPU column. Saving: title
3.5 ms (29.1 to 25.6, measured), pier device time about 11 ms (measured), pier frame time
nothing until C1, C3, C5 land. Risk: a stale constant (a frame of wrong lighting or
positions); the device test and the pier captures hold it.

C3. *Per-draw command-thread cost, about 30 µs a draw, 1,050 draws.* Measured parts: draw
packets 4.8, pool takes 3.9 (cdb: `memmove` in `Pool::taken`), bindings 3.5, first passes 2.4,
program checks 1.5, streams 1.4, descriptor words 1.3, texture set-ups 0.7 ms; the timers
themselves 5 to 7 of 47 busy samples. Fixes: (a) the fine timers (`hazard-lock`, the draw
path's inclusive spans, per-read `spent`) on only with `PSXRS_LIFT_PROGRESS=2`; the 10 s
lines keep their coarse timers; (b) `Pool::taken` hands out shared bytes instead of
copying; (c) a draw whose stage's user data, program and descriptor words equal the
previous draw's reuses its decoded bindings and descriptor set (Kyty's descriptor cache by
hash, `source/emulator/src/Graphics/GraphicsRender.cpp:181-200, 3107-3410`, MIT: portable
with a `PROVENANCE.tsv` row and `LICENSES/Kyty-MIT.txt`, if the code is taken rather than
the idea). Files: `services/measured/*`, `renderer/pool*.rs`, `renderer/bound.rs`,
`renderer/draw_words.rs`. Tests: unit tests per change (the reused set equals a fresh one
for equal inputs and differs when one word differs). Run: pier, timers line per frame.
Saving: 8 to 15 ms at the pier (estimate from the parts above).

C4. *Write-watch looks: to 100 ms a frame in the cutscene, 3.3 to 4.5 ms at the pier.* A
look walks every 64-page word of its range under its 512-page stripes' locks
(`write_watch_harvest.rs`) and then every 64-page block of its record (`Pages::unchanged`),
so a look costs its range, not its change; a few looks cover very large ranges (13.4 G pages
in 13.1 M looks). Fix, following rps5e's dirty summary and epoch
(`crates/ps5gpu/src/memory/region.rs:121-151`, `tracker.rs:220-247`; GPL-2, design only) and
the Mac's `single_process/access/track_clean.rs` (ours): (a) the runner's fault handler, and
the host's own disarming writes, bump a per-stripe generation word in the tracking block
(a new region after `LX_TRACK_PLAIN`; runner and host constants change together, a relink);
(b) the tracker keeps, per (address, length) found clean, the generations of its stripes'
summary and the newest report that listed a page of it; a look whose stripes all hold their
generations, with the layout unchanged, is answered from that without a walk; any miss walks
as now. Files: `lift/runner_c/track.rs`, `constants/track.rs`,
`lift_protocol/write_watch*.rs` (a new `write_watch_clean.rs`). Tests: (1) a randomized test
on the fake `Block` (`tests/write_watch_harvest_fake.rs`): random writes, host writes, layout
changes and looks, every answer from the memo equal to a walk's on a twin tracker (fails
before only in the sense that the memo does not exist; it is the guard against stale
answers); (2) a write between two looks of the same range makes the second "changed"; (3) a
host disarming write does too. Run: p2's route; the cutscene's watch looks under 5 ms a frame,
the runtime cross-check (`lift progress watch check`) 0 disagreements, and the pier's captures
read for stale textures. Saving: up to 95 ms a frame in the cutscene, about 3 ms at the pier.
Risk: **a stale texture from a wrong "unchanged"**. Mitigations: the generation is bumped
under the stripe lock before the page becomes writable, so a write after the look's read of
the generations is always seen by the next look; the memo is dropped on any layout change;
the cross-check stays on in the verifying run.

C5. *Packet runs: 15.7 ms a frame exclusive at the pier* (51 command buffers; 11.6 ms at the
title). Not split yet. Step: the existing `spent` spans inside `executor/pair.rs` /
`run_pair` until the largest exclusive piece is named (docs/20 §8.4), then change that
piece. Saving unknown; it is the title's largest CPU item after C2.

C6. *One command thread does both PM4 interpretation and Vulkan recording.* rps5e runs PM4 on
a `gpu-cmd` thread feeding a `gpu-record` thread through a bounded queue
(`crates/ps5gpu/src/backend.rs:5023-5030, 5266-5290`; GPL-2, design only); Kyty runs a
submission's draw and constant command buffers on two job threads
(`source/emulator/src/Graphics/GraphicsRun.cpp:166-221`). psxrs already queues recording
(`recorder-queue`, `recorder-drain`), so this item is to measure first how much of the pier's
76 ms is recording (cdb: 9 of 47) and move only that if it pays. Done after C1 to C5.

C7. *One-group lane dispatches: about 150 a pier frame, about 0.1 ms of device time each*
(pC, §R2.4; about 15 ms a frame measured alone). A one-group program should take
microseconds; 0.1 ms each points at what round 1's C1 found for the skinning program: ranges
left in place in imported host memory (over 8 MiB, past 32 MiB a dispatch, or overlapping a
stored range, `wave_lane_copy_plan.rs`) read across PCIe. Step: log, for these six programs,
which ranges stay in place and why (one pier run with the copy plan's choices printed); then
copy the read-only ones as C1 of round 1 does, or bind a device-local copy kept while the
write watch says the range is unchanged (C4's answer makes that cheap). Files:
`platform/wave_lane_copy_plan.rs`, `renderer/compute_lane_run.rs`. Test: the plan's unit
tests (`platform/tests/lane_copy_plan.rs`) extended with the ranges these programs bind
(fails before). Run: pier with `PSXRS_DIAG_DISPATCH_TIMES=1` (device times only), then without
it for the frame and the harness's GPU column. Saving: up to about 14 ms of device time at the
pier. Risk: a stale range read by the GPU; the same device tests as round 1's C1
(`lane_path`, `lane_aliases`) with and without `PSXRS_DIAG_LANE_IN_PLACE=1`.

**D. Picture**

D1. *"Textures not loading"* (owner). No run of this phase read every capture for it; the
risk of C2 and C4 is exactly this. Step: `firstlight-faces` and the pier route with a capture
every 5 s before and after each of C2 and C4, read side by side; anything wrong is traced
with `PSXRS_DIAG_PASS_DUMP` as in round 1.

D2. *Pink hair under the torch.* Seen again in p1 (capture `038-play`, the pier, 2026-12-11).
GFX-FL judged the same picture right against the console's; this phase did not recheck it.
Step: after C1 (which changes write-back timing, docs/20 §7), one `PSXRS_X6_FRAME_DUMP` at the
pier names the draw that first writes it (docs/20 §8.3).

D3. *A face drawn away from its head* (round 1, one capture). Step: `firstlight-faces` with
and without `PSXRS_DIAG_LANE_IN_PLACE=1`.

### R2.6 Is 60 fps reachable on this machine?

- **Title: likely.** After C2 the device needs about 12 ms a frame (measured), and the
  command thread 25.6 ms; C3 and C5 have to take about 9 ms off it.
- **Pier: not shown.** The frame is 76 ms of command thread and about 31 ms of device
  after C2. The measured items above (C1 about 19 ms, C3 8 to 15, C4 3, C5 unknown) bring the
  thread to about 40 to 45 ms, about 23 fps, with C5 and C6 unknown. 60 fps needs the device
  under 16.7 ms too: after C2 the next device cut is C7's one-group dispatches (about 15 ms
  measured one by one, §R2.4), which would bring the pier's device time near 16 ms if the
  measured-alone times hold when the dispatches run together.
- **What would disprove the plan:** C1 (a) and (b) leaving wave settles above 15 ms a frame at
  the pier (the waits are reads the guest really makes); C3 leaving the per-draw cost above
  20 µs; or the pier's device time staying above 25 ms after C2 with no named pass to cut.
  Any of these moves the plan to C6 (two threads) before more single cuts.

### R2.7 Phase 2 order

A2, A1 (small, no speed effect), then C2 (measured, largest device cut), C7, C1, C4 (with B2
as its run), C3, C5, B1, C6 if R2.6's test says so, and D1 to D3 read on the captures of each
speed run. Each lands as its own
commit with its tests; each speed claim is an interleaved bus 04 A/B against the previous
commit.

### R2.8 Lead review (2026-12-11)

Approved with changes, which replace R2.7's order. Order: A2, A1; the B1 diagnosis (samples
from 2 to 8 s of a smoke run, fixed if the cause is small); a D1 baseline before any speed
change (one `firstlight-play` on bus 02 with a capture every 5 s, every surface that looks
missing, placeholder or black listed); then C2, C7, C1, C4 (with B2), C3, C5, C6 if R2.6's
test calls for it, then D2 and D3. C1 (a): the runs in flight grow only to a named constant
in `constants/`, with the memory each extra run costs recorded. C2: the code and this
document state when the copy is taken relative to the guest's submit and show it is no later
than the point where an in-place read would have seen the data; the test covers a guest CPU
write to the buffer after an earlier draw of the same submission read it. C4: whatever is
Windows-only is behind `cfg`, the Mac's `track_clean.rs` behaviour does not change, and CI's
macOS job is the check. Before the final report Tetris is relinked and `tetris-smoke` run
once. Bus 04 for speed and profile runs, bus 02 for correctness runs; every speed claim is
an interleaved A, B, A, B on bus 04 against the previous commit.

## Round 2: results (phase 2, 2026-12-11)

Runs as in R2.1. A speed A/B is `firstlight-play --seconds 240` four times on bus 04, the host
relinked before each (A, B, A, B), read over the title (8 to 20 s), the boat cutscene (60 to
175 s) and the pier (175 to 235 s), with the harness's GPU column over the same windows.

**The pier has two states.** At the same route and timings a run's pier is either the light
one of R2.2 (about 1,050 draws a frame, 11 to 12 fps) or a heavy one (2,500 to 3,000 draws a
frame, 5 fps, median about 200 ms, round 1's figure): the heavy pier spends 39 to 64 ms a frame
in watch looks at about 20 µs a look (run c2-a1, buckets 191 to 221 s), so R2.3's "disproved" is
true only of the light pier. Which state a run lands in is not chosen by the route; of the nine
pier windows of this phase so far, three were light. Pier numbers are given per run with their
state.

### A2, A1 (crash)

A2 `ceec35bb`: three `firstlight-smoke` runs end with player exit 0 and no `lift-image exited`
line (p1 had one). A1 `fed38afd`: the RTX 5090 lists `VK_EXT_device_fault`
(`deviceFault = true`), so it is on; device test `lane_path` (bus 02) passes with it; no loss
was seen in this phase, so no record has been printed yet.

### B1 diagnosis (boot stall)

cdb samples of every thread, 0 to 8 s of a smoke run (12 samples, 0.7 s apart): from 3.5 to
6.2 s the command thread is in `NtGdiDdDDICreateAllocation` under
`guest_import_calls::import_now` in four samples in a row, the device importing guest memory
(`VK_EXT_external_memory_host`, 256 MiB pieces; 86 imports, 7.0 GB live at the title). The
boot stall is the import of the title's memory at its first draws. Not a small fix (imports
ahead of use on a worker, or smaller pieces, change the span code all draws and dispatches
bind through), so it is left as an open item with this cause named.

### D1 baseline (before any speed change)

`firstlight-play` on bus 02 at `fed38afd` (A1 + A2), 33 captures from 22 to 248 s; the run was
cut at 248 s when the player stopped answering its status while a workspace gate ran beside
it (load to 69 %: round 1's side finding again; not a game fault, the window closed with exit
0). Every surface read on the captures:
- 001 to 003 title, menu, intro text: right.
- 004 to 006 (loading, start): black frames. Loading screens; not judged wrong.
- 007 to 014 dock and boat cutscene: boat, dock, buoys, jackets, faces textured.
- 017 (Fetch's close-up, "TWO YEARS EARLIER"): a round eye-like ring on her cheek below the
  eye, possibly a piercing, possibly a misplaced eye (D3's detached face). Suspect.
- 019 nearly black, 020 almost all white (a wash over the frame as the camera turns into the
  torch). Suspect.
- 021 to 033 pier with HUD and minimap: planks, boat ("LIGHTSPEED"), buoys, railings textured;
  hair pink under the torch (D2); bloom discs and a sun wash in 024 to 026.
- No surface was seen missing or drawn with a placeholder.

### C2 (copied constant buffers) `b86bc486`

| Run | Host | Title fps, med, p95, p99, worst; GPU | Cutscene fps, med, p95, worst | Pier |
|---|---|---|---|---|
| a1 | A1 | 34.4, 29.1, 29.8, 30.5, 34; 74 % | 4.9, 131.9, 389.8, 2,122 | 5.4, 197.4, 257.5 (h) |
| b1 | C2 | 39.0, 25.6, 26.3, 26.7, 30; 44 % | 4.8, 132.4, 404.1, 2,436 | 11.6, 77.2, 106.2 (l) |
| a2 | A1 | 34.4, 29.0, 29.8, 30.1, 34; 73 % | 4.9, 130.1, 397.6, 2,448 | 5.1, 211.1, 263.1 (h) |
| b2 | C2 | 38.8, 25.7, 26.6, 27.0, 28; 45 % | 4.7, 159.3, 406.6, 2,421 | 5.2, 194.4, 262.8 (h) |

(h) heavy pier, (l) light pier.

The title is 3.4 ms faster and its device time falls from about 21 to about 11.5 ms a frame;
the cutscene and the pier are bound by the command thread and do not move (heavy pier GPU 30 to
33 % either way).

### C7 (lane ranges across the import grid) `45984886`

Diagnosis (one run with a throwaway, uncommitted print of each lane program's ranges and
`PSXRS_DIAG_DISPATCH_TIMES=1`): the six one-group programs each store into a 1 MiB range at
`0x86ff78100`, which crosses the 256 MiB import grid at `0x870000000`, so no one piece held it
and it was copied in and back whole at every dispatch (about 2 MiB across the bus, about 0.1 ms
of device time; 166 to 174 dispatches of each of three programs per 2,000). A 12 MiB stored
range of the same dispatches is bound in place and cheap. Fix: such a range gets a piece of
its own when the two grid pieces are one view (`wave_memory_straddle.rs`, at most
`LANE_STRADDLES` kept), and a stored range is copied by choice only when it is at most 64 KiB
a group (`STORED_COPY_PER_GROUP`; the skinning dispatch, 198 groups, 152 KiB, is still copied).
Tests: `a_few_groups_bind_a_large_stored_range_in_place` (new); device tests `lane_path` (8),
`lane_aliases` (2) and `lane_path_images` (6) pass on bus 02.

| Run | Host | Title fps, med, p95, p99, worst; GPU | Cutscene fps, med, p95, worst | Pier |
|---|---|---|---|---|
| a1 | C2 | 39.0, 25.6, 26.3, 26.7, 27; 45 % | 7.8, 39.5, 373.9, 2,090 | 9.9, 78.0, 291.6 (l) |
| b1 | C7 | 42.1, 24.3, 25.6, 26.3, 26; 46 % | 5.0, 121.1, 393.2, 2,450 | 13.2, 66.9, 95.5 (l) |
| a2 | C2 | 38.8, 25.7, 26.6, 27.1, 28; 45 % | 4.7, 130.8, 421.6, 2,562 | 10.8, 86.1, 118.7 (l) |
| b2 | C7 | discarded: it overlapped the lead's workspace gate (14:44 to 14:48) | | |

The title gains 1.3 ms (one clean B), the light pier 11 to 19 ms of median with the GPU column
at the pier 43 to 44 % to 36 %. The cutscene's a1 window was faster than both others (median
39.5 ms), an outlier not explained; the cutscene is otherwise unchanged. This A/B has one clean
B; the base after the merge below is measured with C7 in it.

### C1 (a) dropped: FPS-FL does it

`gameplay-60fps` at `c768e52b` (the lead's merge of `macos`: FPS-FL, GFX2-FL) was merged into
`wave-flwin` as `4ee8c286`, before the next A/B. FPS-FL raises the wave runs to 16 and, with
every run in flight, waits for the oldest run alone instead of retiring them all
(`wave_stream_retire.rs::oldest`, docs/waves/FPS-FL.md step 12). That is C1 (a) and more, so
this wave's own change (the same 16 runs, from a named constant) was dropped before commit.
The merge put `renderer/bound.rs` at 201 lines; `0943c6b9` shortens a comment.

### C4 (stripe summary) `bfc989fd`, against the merged base `0943c6b9`

A bit per 512-page stripe in the tracking block (`constants::track::CLEAN`, 64 KiB after the
view log; the runner's `LX_TRACK_CLEAN`) says every page of the stripe is armed. A look sets it
under the stripe's lock when that holds (`write_watch_summary.rs::settle`); the runner's fault
handler clears it before it makes an armed page writable, its commits and protections clear
it with the stripe held (`track_mark`), and a host write clears it before it disarms
(`summary::disarmed`). A look passes a set stripe with one bit read, without its lock. The
record of reports keeps the newest report per 16 MiB span too (`WATCH_SPAN_BLOCKS`), so
"unchanged" passes spans before blocks. Windows only: the macOS tracker
(`single_process/access/track*.rs`) is not touched. A first build left the hot-page streaks
of skipped stripes standing, and the diagnosis run showed 390,248 hot pages left unarmed
(about 15,000 before); a stripe that settles now ends its pages' streaks, and the A/B runs show
20,847 to 21,184 (base 19,411 to 25,682).
Tests: `no_look_misses_a_write_and_clean_stripes_are_passed` (4,000 random guest writes, host
writes and looks over four stripes; every page written since its last report is in the next
look's report; quiet stripes are passed), `a_stripe_that_settles_ends_its_pages_streaks`, the
layout check (`LX_TRACK_CLEAN`), and the opt-in real-runner probe
(`PSXRS_LIFT_PROBE=1`: the runner's fault clears the stripe's bit; passes).

| Run | Host | Title fps, med, p95, p99; GPU | Cutscene fps, med, p95, worst | Pier fps, med, p95 |
|---|---|---|---|---|
| a1 | base | 42.1, 23.0, 23.8, 24.4; 47 % | 5.5, 108.6, 364.9, 2,886 | 18.8, 47.7, 73.6 (l) |
| b1 | C4 | 44.1, 22.0, 22.9, 23.5; 47 % | 5.8, 97.5, 351.7, 3,110 | 8.1, 134.4, 176.2 (h) |
| a2 | base | 42.4, 23.3, 24.1, 24.4; 43 % | 5.4, 106.7, 371.7, 3,267 | 6.5, 155.0, 242.9 (h) |
| b2 | C4 | 44.2, 22.0, 23.0, 25.1; 46 % | 5.8, 99.4, 351.1, 2,943 | 7.8, 141.3, 177.3 (h) |

Heavy pier against heavy pier (a2, b1, b2): median 155 to 134 to 141 ms, p95 243 to 177; its
watch looks fall from 35 to 62 ms a frame (about 19 µs a look) to 7 to 10 ms (about 3 µs), and
the reads phase from 67 to 121 to 48 to 72 ms. The cutscene's median falls about 9 ms and the
title's 1.1 ms. The merged base itself (FPS-FL, GFX2-FL, with C2 and C7) runs the title at 23.0
ms and the light pier at 47.7 ms (18.8 fps).

What the heavy pier is made of now (b1, 201 to 221 s, about 2,300 to 3,100 draws a frame): draw
packets 10.6 to 15.1 ms, bindings 10.5 to 14.6, pool takes 6.6 to 11.2 (23,000 to 31,000 takes
a frame: C2's copies come out of the pool one by one), first passes 7 to 10, wave settles 5.7
to 12.5, watch looks 7 to 10; the per-draw cost (C3) is now the pier's frame.

**Why C4 cannot hand back a stale texture.** A clean bit is set only when every page of the
stripe is armed, and every path that un-arms a page clears it first: the runner's three
(`track_fault`, `track_mark` from `commit_guest`, `decommit_guest`, `protect_guest`) and the
host's one (`disarmed`). So a look that passes a clean stripe answers what the walk would have
answered at that moment. Writes the old walk could not see (the device's own stores, writes
through the host's view of a section) are no more and no less visible than before.

### D1 after (picture), at `bfc989fd`

`firstlight-play --seconds 300` on bus 02 (merged base with C2, C7, C4): 42 captures, the
route got further than the baseline (to the guard's shed), player exit 0, no device loss, the
watch-check lines 0 disagreements (they compared no bytes in this run). Against the baseline:
- Brighter, no pale bands (GFX2-FL from the merge); the pier's planks, boat, buoys, shed,
  railings and the city behind are textured. No surface missing or drawn with a placeholder.
- **Face apart from its head (D3), seen often now:** captures 028, 032, 035, 041, 042 show
  Fetch's face drawn below and to the left of her hair, and 042 the hair twice. The baseline's
  029 to 030 have the same shape, so it predates this phase's changes; now that the pier runs
  faster the route shows it more. Open, D3.
- **A face drawn black but for its eyes and teeth:** 015 (Shane, "TWO YEARS EARLIER") and, in
  the C4 A/B's b1 run, 014. The A1 host (before C2) drew Fetch there with black eye sockets
  and mouth once (run c2-a2, 017), so a dark-face defect predates C2; whether C2, C7 or C4 made
  it more frequent is not separated (three runs each side are not enough). Open, D1.
- Pink hair under the torch (D2) and the torch's bloom wash (017 to 019, 022) as before.

### Shared code: Tetris, the workspace

- `target/packages/tetris-slots` relinked with this branch's host (146 objects compiled again:
  a header item changed, from the merge), `tetris-smoke --exe <this host>` on bus 04:
  completed, exit 0, 697 frames from 5 to 27 s, median 16.7 ms, p95 17.3, p99 17.7; the
  capture is the Gold Master Series card.
- **Side finding:** a package relinked by this branch has a runner that maps the larger
  tracking block (`LX_TRACK_BYTES` 0x6e11000). Played by an older host (the harness's default,
  `dist/psxrs/psxrs-build.exe`), it stops at once ("lift peer exited before DONE with exit code:
  2"). A relinked package must be played by its own host until `dist` is rebuilt.
- `cargo test --workspace` at `bfc989fd` plus the doc: 7,714 passed, 0 failed. `cargo fmt` per
  changed crate, workspace clippy with `-D warnings` and the style test pass at each commit.
- `games\FirstLight` is relinked with the host built from `bfc989fd` (SHA-256 `bc914531…`).

### Not done in this phase

- C3 (per-draw cost) and C5 (packet runs): not started. The heavy pier now spends about 11 ms
  a frame in pool takes for C2's copies (30,000 a frame; `READ_POOL_BUFFERS` keeps 256, so most
  takes allocate), draw packets 11 to 15 and bindings 11 to 15; those are C3's first cuts.
- B1 (start-up import stall), D1's black face, D2, D3: diagnosed or listed above, not fixed.
- C6: not reached.
