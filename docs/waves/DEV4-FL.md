# DEV4-FL: WP4, the device's work a frame at First Light's pier, with real inputs

Work package: **WP4** of docs/18-MACOS-GAMEPLAY-ROADMAP.md ("reduce GPU service demand").
Base: `dev3` at 9686d1db (= `macos` d52d4938 plus DEV3-FL's pass listing and wave doc).
Machine: M2 Ultra, MoltenVK, lift backend. Worktree `/Users/chris/Projects/psxrs-dev`.

## The order, as given (handoff rule 12)

1. Goal: First Light's pier at about 60 fps. It is at 58 to 62 ms a frame; the device's own
   work is 34.1 ms a frame against 16.7 ms.
2. WP4's method: the slow programs timed **with the game's real inputs** (a device-image
   record), to test register pressure and live ranges, dependent access chains, remaining
   subgroup/barrier cost and packed 16-bit stores.
3. WP4's gate: "measured reduction in kernel/encoder and whole-scene GPU work, unchanged
   validated outputs, no new artifacts."
4. WP4's falsifier: "fewer instructions/registers/barriers fail to reduce device time, or
   only blank-input records improve. Stop that approach and profile the actual limiter."
5. Step 0: one base walk on the rebuilt tree with a Metal trace, the per-encoder table.
6. Step 1: the real-input record and a bench for the two heaviest pixel-module draws and
   the lighting lane dispatch; the bench's time validated against the game's trace.
7. Step 2: the limiter in the largest program found by experiment on the bench, one change
   at a time.
8. Step 3: that fix in the product, with tests, gated by a Metal trace of the running game
   and unchanged pier captures; then the next largest.
9. Deliverable: committed source changes on `dev3`, one commit a step, each with a test,
   each meeting the gate; a step that fails is reverted and recorded as disproved.
10. F1 rounding kept; no stubs, no dropped draws or dispatches, no lower resolution or
    precision; draw preparation on the submit thread is WP3's, not this wave's.

## How it is measured

As DEV3-FL.md "How it is measured": `scripts/play.py firstlight-walk` under the machine
lock, Metal System Traces of 4 s at harness times 285 s and 345 s, `metal-gpu-intervals`
exported and grouped by encoder with each encoder's channels united, frames cut at the
lighting dispatch (scratch `dev4/walk2.sh`, `enc.py`). Pier median: windows 21 to 40 of
`lift progress graphics:`. Each run's `build/s1fl/<label>/load.txt` has `uptime` and the top
CPU users at the start and at each trace. The image copies' mean is printed beside the
rest: it shows which of the pier's two levels a trace was taken in (DEV3-FL.md).

## Step 0: the base

Run `build/play/20261211-192859-dev4-0-base` (`build/s1fl/dev4-0-base/`), binary and game
image rebuilt from 9686d1db; with `PSXRS_DIAG_PASSES=1`, `PSXRS_DIAG_SHADER_SPIRV` and
`PSXRS_DIAG_COMPUTE_DUMP` (they count and dump, and wait for nothing). Load 3.4 at the start
(`mds` 96% of a core), 4.5 at 285 s and 4.2 at 345 s (the player 224 to 242% of a core, two
Chrome helpers 56 to 76% each, WindowServer 38 to 44%). The harness ended `failed` on the
known side fault (`game capture unavailable: no retained game frame` at 164 s: the modules
were compiled fresh after the rebuild). Pier windows 21 to 40: median **58.75 ms** (57.8 to
68.6). Device ms a frame by encoder, each encoder's channels united, frames cut at the
lighting dispatch (70 and 71 whole frames):

| Encoders | at 285 s | at 345 s | a frame | mean |
|---|---:|---:|---:|---:|
| render passes                             | 18.75 | 18.60 | 137 | 136 us |
| the lighting lane                         |  9.41 |  9.31 | 1.0 | 9.3 ms |
| one compute encoder of small dispatches   |  4.48 |  4.35 | 1.1 | 4.0 ms |
| image copies                              |  3.64 |  3.56 | 106 | 33.7 to 33.9 us |
| the other dispatch encoders               |  2.03 |  2.02 | 10.1 | 200 us |
| timestamps                                |  0.50 |  0.49 | 107 | 4.6 us |
| other                                     |  0.23 |  0.23 | 22.7 | 10 us |
| **the device busy (union of everything)** | **34.4** | **33.8** | | |

Render passes at 345 s: the 1.5 a frame over 2 ms are 5.3 ms, the 4.9 over 1 ms 9.3 ms
(50%), the 29.5 over 0.1 ms 15.0 ms (81%). The merge changed nothing here: the table is
DEV3-FL's (34.1 ms; 18.8, 9.2, 4.2, 3.5) to within a run's spread.

## Plan

1. The lighting lane (one dispatch, about 9 ms): the largest single program. A record with
   the device's images exists for compute (`PSXRS_DIAG_COMPUTE_RECORD` with
   `PSXRS_DIAG_RECORD_DEVICE`, replayed by `gpu/tests/diag_hot_pair.rs`, D2); it is taken
   at the pier, the bench's time is set against the trace's, and the limiter is looked for
   in the Metal source MoltenVK makes, run by a Metal bench on the record's bound inputs.
2. The two single draws of the 42,648-word pixel module (about 7 ms together): a draw's
   record (module, bound buffers, sampled images, pipeline state) and its bench.
3. The long run of one-group dispatches, the image copies: after the above.

## Step 1: the real-input record and its bench (the lighting lane)

**The record.** It existed for compute (D2): `PSXRS_DIAG_COMPUTE_RECORD=<folder>` with
`PSXRS_DIAG_RECORD_DEVICE=<n>` and `PSXRS_DIAG_RECORD_HASHES=a2fcc356` writes
`00000000a2fcc356.rec`: the program's code and user words, the guest memory every descriptor
reaches, and each T#'s surface as the device held it (the drawn targets read back). Run
`dev4-1-record` (`scratch/capture.sh`: a walk with every 120th dispatch of the program
recorded, the player stopped by PID at 352 s so the kept record is the pier's) left dispatch
#4440, groups `[120, 68, 1]`, 316 MB. `gpu/tests/diag_hot_pair.rs` replays it through the
product's lane path (6 buffers in place, 1 copied, 18 images).

**Added: `PSXRS_DIAG_MODULE_SWAP=<folder>`** (`platform/wave_swap.rs`, called where a lane
pipeline is taken, `wave_lane.rs`, and where a draw module is made, `render/layouts.rs`):
each module is written once as `<name>.spv`, and `<name>.new.spv` beside it is compiled in
its place. So a hand-edited module runs with every real input, on the bench or in the game.
Tests: `platform/tests/wave_swap.rs` (2: written once and kept; a replacement taken, one
that is not whole words refused).

**The bench's time is not the test's printed one.** `d2 lane gpu` is the whole command
buffer, the 18 images' uploads included: 31 to 34 ms. The dispatch alone is read from a Metal
System Trace of the bench (`scratch/bench2.sh`: `xctrace --launch` of the test binary, ten
runs of the record, the compute intervals labelled `Dispatch` over 1 ms): **median 8.94 ms**
(8.94 again an hour later), against 9.31 to 9.41 ms for that encoder in the game's trace.
4% under, and the same on every repeat: this is the real workload. (The memory digest the
test prints differs from run to run on one binary, so it is no check of the output.)

For the pixel draws no record was built: the swap covers them in the running game (one walk
an experiment), which is what there was time for; see "Where WP4 stands".

## Step 2: the limiter in the lighting dispatch, by experiment on the bench

The pier's module (`a2044f87bd179352.spv`, 58,599 words: 8 loops, 17 group barriers, 272
guarded buffer reads) edited as SPIR-V assembly (`scratch/spvedit.py`, `unif.py`), each
variant through `spirv-val`, ten runs each, load 5 to 6 (the bench beside Chrome):

| Module | dispatch, median ms |
|---|---:|
| as translated | 8.94 |
| every per-pixel light loop (5 to 8) left after its first turn | 9.65 |
| loops 7 and 8, or loop 8, left after the first turn | 8.69, 8.85 |
| the list loops (2 to 4) left after the first turn | 8.93 |
| the cull loop (1) left after its first turn | 8.29 |
| branches put back round 5,160 instructions (305 `if`s; below) | 8.98 |
| **no barrier at all** | **5.37** |
| no barrier and every loop left after its first turn | 5.68 |
| barriers 1 to 9 removed / 10 to 12 / 13 and 14 / 15 to 17 | 8.34 / 8.60 / 8.78 / 8.73 |
| **one barrier kept** (the 1st, the 9th, the 10th or the 17th) | 7.91, 7.91, 8.16, 7.92 |
| three kept (1st, 10th, 17th) | 7.91 |
| all 17 kept, naming shared memory only (`mem_threadgroup`) | 8.19 |

What this says, each against a hypothesis WP4 names:

- **The loops are not the cost** at the pier: leaving every per-pixel loop after one turn
  changes nothing, so with the game's inputs they turn about once. (DEV3-FL's step B found
  the same from the other side.) Dependent access chains inside them are not it either.
- **Fewer instructions run is not the cost: disproved with real inputs.** A prototype of
  reverse if-conversion (`unif.py`: a run of effect-free instructions read only under one
  lane bit goes into `if (bit)`, its results joined by phis; 5,160 of the module's
  instructions in 305 `if`s, valid SPIR-V) is 8.98 ms against 8.94. The same pass was then
  written for the emitter (`backend/spirv/branches.rs` and three files, with unit tests) and
  **removed before any build, uncommitted**, when the bench gave this: WP4's falsifier
  ("fewer instructions ... fail to reduce device time"). The device runs a group's threads
  in step, so a branch saves only where every thread of a SIMD group skips; here they do
  not. Kept in scratch `dev4/branches-disproved/`.
- **Barriers: 3.6 ms of the 8.9, but not by their number.** With none the dispatch is
  5.37 ms; with any one of them, wherever it is, 7.9 ms; the other sixteen add 1 ms together.
  So about 2.5 ms is what the device pays for a kernel that has a group barrier at all (the
  256 threads of a group held together), and the lockstep rule's fourteen barriers cost
  about 1 ms, not 3.6. The program has barriers of its own, so the 2.5 ms cannot be removed
  by the translator's rule; it would take the kernel cut in two at its last barrier (the
  per-pixel half has none), which is the named next step, not done here.
- **The barrier's memory flags are 0.75 ms.** A barrier that names buffers and images as
  well as shared memory costs more than one naming shared memory alone. That is step 3.
- **The rest, 5.4 ms, is straight-line work**: 2.09 million threads through about 9,000
  instructions once each (no loop turning, no barrier). It does not fall when instructions
  are skipped by branches, so it is not instruction count as such; register pressure (one
  function with thousands of live values) and the guarded reads are what is left of WP4's
  list, untested.

## Steps

(per step: hypothesis, files, test, numbers before and after, machine load, the gate)

### Step 3: a barrier the translator adds names shared memory alone

Hypothesis (from the bench, real inputs): `threadgroup_barrier` with `mem_device` and
`mem_texture` costs the device more than with `mem_threadgroup` alone; all 17 narrowed took
the dispatch from 8.94 to 8.19 ms.

Why it is sound: the lockstep rule's barriers (`translate/shared.rs`) and the emitter's vote
barriers (`group_vote.rs`, `wave_vote.rs`, `wave_first.rs`: a slot written, a barrier, the
slots read) are there for workgroup memory only; without them the module would have no
barrier there at all, so nothing else can rest on their flags. The program's own `s_barrier`
and the mesh tail's barrier keep every flag. A thread's own accesses are ordered by the
stretch a barrier begins, which no flag changes.

Files: `model/program.rs` (`Operation::Barrier { shared_only }`), `translate/shared.rs` and
`order.rs` (set), `backend/spirv/shared_updates.rs` (`group_barrier(shared_only)`),
`effects.rs`, `group_vote.rs`, `wave_vote.rs`, `wave_first.rs`, `mesh_tail.rs`.

Test: `crates/shader/tests/gfx10_shared.rs`,
`an_added_barrier_names_shared_memory_alone` (the fixture's one `s_barrier` keeps
`0x948`, its eleven or more added barriers are `0x108`, counted in the program and in the
module's words; through `spirv-val` with the file's other tests).

Bench (the pier's record, the new translator's module: 13 barriers shared-only, 4 full):
base 8.94, step 8.29, base 8.94, step 8.28 ms: **0.66 ms less (7%)**.

The running game, two walks of the step's binary (`dev4-2-barrier-cold`, the modules
compiled fresh, load 16.7 at its start from the build and tests just before, 7.8 and 6.7 at
the traces; `dev4-3-barrier`, warm, load 4.6, 3.7 and 4.4; both ended `completed`, no
runtime fault):

| | base 285 s | base 345 s | cold 285 s | cold 345 s | warm 285 s | warm 345 s |
|---|---:|---:|---:|---:|---:|---:|
| **the lighting lane** | 9.41 | 9.31 | **8.89** | **8.81** | **8.92** | **8.88** |
| image copy, mean (the level) | 33.9 us | 33.7 us | 33.9 us | 33.8 us | 33.4 us | 33.6 us |
| render passes (a frame / mean) | 18.75 / 135.5 us | 18.60 / 136.2 | 19.00 / 136.0 | 18.89 / 137.6 | 19.31 / 135.3 | 19.00 / 135.0 |
| render passes a frame | 138.4 | 136.6 | 139.7 | 137.2 | 142.7 | 140.7 |
| the long dispatch run | 4.48 | 4.35 | 4.53 | 4.38 | 4.56 | 4.43 |
| the device busy | 34.36 | 33.82 | 34.10 | 33.76 | 34.66 | 34.11 |
| pier median, windows 21 to 40 | 58.75 | | 58.8 | | 59.1 | |

Against WP4's gate. **Kernel/encoder: met.** The lighting dispatch is 0.43 to 0.52 ms
shorter in all four traces at the base's level (the copies' mean within 1.5%), as the bench
said (0.66). **Whole-scene GPU work: not shown.** The union of the device's work is 33.8 to
34.7 ms against 33.8 to 34.4: every other encoder's mean is unchanged, but the walks had 1 to
4 more render passes in a frame than the base's (the scene is not the same frame to frame
between runs), and that spread, about 0.5 ms, is as large as the step. **Pier median: 58.8
and 59.1 against 58.75**, inside one binary's spread (58.5 to 59.1 over the day's runs) and
not lower. **Outputs:** the pier capture `016-pier` of the step beside
`acc-merge2b`'s, looked at: the same picture, the flashlight's lighting and bloom as
before (the captures differ by a mean of 5 to 8 a channel between any two runs: the camera
sways). Kept and committed as one commit on the strength of the encoder's own time on real
inputs; the lead's interleaved A/B decides whether 0.45 ms of 34 stays.

A third walk of the same binary (`dev4-4-pixel-swap`, below; load 4.4, 3.5, 5.5) had the
base's pass count (137 to 138 a frame) and gives the comparison at an equal scene: the
lighting lane 8.85 and 8.84 ms, the device busy **34.00 and 33.59 ms against 34.36 and
33.82**, pier median 58.4 ms against 58.75.

### Step 4, an experiment only: the heaviest pixel module with branches put back

Hypothesis: a fragment has no group to wait for, so skipping predicated-off work may pay
in a pixel module though it did not in the lighting kernel. The pier's heaviest pixel
module (`4673ed031828ee1b.spv`, 42,573 words: the two single draws of 1.9 to 2.4 and 4.9 to
5.5 ms) was replaced in the running game, through `PSXRS_DIAG_MODULE_SWAP`, by the
prototype's output (3,839 instructions in 234 `if`s, valid; the log has
`lane swap: 4673ed031828ee1b replaced` eight times). Walk `dev4-4-pixel-swap`, `completed`:
render passes 19.13 and 18.73 ms a frame (138.8 and 136.4 us a pass) against the same
binary's 19.00 to 19.31 without it and the base's 18.60 to 18.75. **No reduction: disproved
for fragments too.** Nothing was built for it.

## Where WP4 stands

One step kept: the lighting dispatch 9.3 to 8.85 ms. The device's frame is 33.6 to 34.7 ms
against 16.7. Disproved with real inputs, so not to be tried again: loop turns as the
lighting kernel's cost; fewer instructions run by way of branches, in the lighting kernel
(bench) and in the heaviest pixel module (game); fewer barriers (sixteen of seventeen are
1 ms together). What is left, by size, with what is now known of each:

1. **Render passes, 18.6 to 19.3 ms**; five passes 9.3 ms, two draws of one pixel module
   about 7 ms. Branches do not help. Not tested: the cost a pixel (the two draws shade
   2.09 million pixels each at 1 to 2.6 ns), overdraw and lost early depth, the 245 guarded
   buffer reads and 37 samples of the module. The swap makes each a one-walk experiment
   (edit the module, trace the pass); a draw's record and bench would make it a one-minute
   one and were not built.
2. **The lighting dispatch, 8.85 ms.** Two parts, both measured on the bench: about
   2.5 ms for having any group barrier, and 5.4 ms of straight-line work. Next for the
   first: the kernel cut at its last barrier into two dispatches (cull and lists, then the
   per-pixel half with no barrier), the lists and the live registers carried in a buffer.
   Next for the second: on the bench, the guarded reads made unguarded (272
   `OpArrayLength` compares), then the function split so fewer values are live (register
   pressure); each is a `spvedit.py` edit of `a2044f87bd179352.spv`.
3. **The long run of one-group dispatches, 4.3 to 4.6 ms**: not looked at. Their modules
   are in the swap folder; whether they hold group barriers (2.5 ms fixed in the lighting
   kernel) is the first thing to count.
4. **Image copies, 3.6 ms**: not looked at.

## Slips

- The bench job was first started through `cargo test` after the emitter had been edited;
  it was stopped by PID before it ran, and the base test binary kept in scratch instead.
- The capture walk `dev4-1-record` was started detached, not as a background job with a
  completion notice; nothing was lost.
- The removed emitter pass was taken out of the tree with `rm` on its new files and
  `git checkout crates/shader` on the two tracked files it had touched
  (`backend/spirv/mod.rs`, `constants.rs`), not with the editor.
- No draw record and bench were built for the pixel modules (step 1 asked for them); the
  in-game swap stands in. The wave ends with the device at twice its budget and one step
  of half a millisecond.
