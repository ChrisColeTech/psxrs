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
