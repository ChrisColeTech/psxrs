# DEV6-FL: WP4, the device time of the pier frame's compute work

Work package: **WP4** of docs/18-MACOS-GAMEPLAY-ROADMAP.md ("reduce GPU service demand").
Base: `dev6` from `macos` at 89b0c747. Machine: M2 Ultra, MoltenVK, lift backend. Worktree
`/Users/chris/Projects/psxrs-dev`. Title: inFAMOUS First Light (CUSA00575).

## The order, as given

1. Goal: reduce the device time of the pier frame's compute work: the lighting lane (about
   7.7 ms) and the small dispatches (about 4.5 ms plus 2 ms), in a device frame of about
   29.3 ms against a 16.7 ms budget.
2. WP4's gate: "measured reduction in kernel/encoder and whole-scene GPU work, unchanged
   validated outputs, no new artifacts."
3. WP4's falsifier: "fewer instructions/registers/barriers fail to reduce device time, or
   only blank-input records improve. Stop that approach and profile the actual limiter. The
   full GPU frame must ultimately fit the 16.7 ms throughput budget; CPU overlap cannot
   substitute for this."
4. Step 1, the base: rebuild, one walk, the Metal trace and the compute record of the
   lighting dispatch on this base; the compute bench's agreement with the game's trace.
5. Step 2: the guards on stores, atomic updates, guest and shared words (the two-select
   forms DEV5-FL left), candidate forms measured on the bench with real inputs, values kept
   exactly (D4); the faster form with bit-equal outputs kept, then checked in the game.
6. Step 3: the small dispatches (about 300 one-group dispatches, 4.5 ms): what their modules
   hold and where their time goes; what step 2 and DEV4's barrier finding support.
7. Step 4: the lighting kernel cut at its last barrier, if the 2.5 ms is still there on
   this base and time is left; design written here before code.
8. Step 5, DEV5-FL's leftovers: (a) the draws behind the 17 passes a frame its
   pass-continuation step joined; (b) the five `platform::render` device tests that fail on
   MoltenVK: what each asserts, whether DEV5-FL touched it, the messages on this base;
   (c) `PSXRS_DIAG_DRAW_BURST` removed.
9. Not to be tried again (disproved with real inputs): grouping lane dispatches; early loop
   exits; branches put back round predicated-off work; fewer barriers; a mask in place of
   the load's select.
10. Out of scope: CPU-side work, the render passes' own pixel cost (except where step 2's
    change reaches them), Second Son. F1 rounding kept; no stubs.

## How it is measured

As DEV5-FL.md: `scripts/play.py firstlight-walk` under the machine lock, two Metal System
Traces of 4 s at harness times 285 s and 345 s, `metal-gpu-intervals` grouped by encoder,
each encoder's channels united, frames cut at the lighting dispatch (scratch `dev6/walk2.sh`
and `enc.py`, copies of DEV5's). Pier median: windows 22 to 40 of `lift progress graphics:`.
The compute bench is DEV4-FL's: `gpu/tests/diag_hot_pair.rs` on a record taken at the pier
(`PSXRS_DIAG_COMPUTE_RECORD` with `PSXRS_DIAG_RECORD_DEVICE`), the dispatch's interval read
from a Metal System Trace of the bench (scratch `dev6/bench2.sh`).

## The base the wave starts from (DEV5-FL's last table, `5d498c35`, at 285 s and 345 s)

| Encoders | ms a frame |
|---|---:|
| render passes | 14.26, 14.53 |
| the lighting lane | 7.63, 7.61 |
| small dispatches (one encoder of about 4.5 ms and ten of 0.2 ms) | 6.30, 6.35 |
| image copies | 3.25, 3.31 |
| the device busy (union) | 29.14, 29.45 |
| pier frame, median, no diagnostics (three walks of the lead's) | 49.5 to 50.7 |

This wave's own base walk is step 1 below.

## Plan and expected files

1. **Step 1**: binary and image rebuilt from 89b0c747; a walk with two traces; a capture
   walk that leaves the lighting dispatch's record at the pier and one 4 s trace of the same
   seconds; the bench on that record against that trace. No source change.
2. **Step 2**: the forms, first as edits of the lighting module's SPIR-V through
   `PSXRS_DIAG_MODULE_SWAP` on the bench (no emitter change until a form measures), then in
   the emitter: `crates/shader/src/backend/spirv/draw.rs` (`store_dword`, `bounded`),
   `updates.rs` (`update_dword`), `shared.rs` (`shared_place`, `shared_word`,
   `shared_effect`), `guest_word.rs`; tests beside `crates/shader/tests/buffer_load_bounds.rs`.
3. **Step 3**: counts of the small dispatches' modules (scratch), then what they support.
4. **Step 4**: design here first.
5. **Step 5**: `crates/gpu/tests/diag_draw_record.rs` (the burst removed); the rest is
   reading and runs.

## Steps

(per step: hypothesis, files, test, numbers before and after, machine load, the gate)

### Step 1: the day's base

Binary and game image built from 89b0c747 in this worktree (`cargo build` found the
binary current; the image build had no cache miss, output sha256 `d3845338...`).

Run `build/play/20261212-011356-dev6-0-base` (`build/s1fl/dev6-0-base/`), no diagnostics.
Load 2.3 at the start (`mds` 95% of a core), 4.8 at 285 s (the player 272% of a core,
WindowServer 34%). The harness ended `completed`, `"success": true`, no runtime faults.
Pier windows 22 to 40: median **49.9 ms** (49.6 to 52.6). Device ms a frame by encoder
(85 and 75 whole frames):

| Encoders | at 285 s | at 345 s | a frame | mean |
|---|---:|---:|---:|---:|
| render passes                             | 14.20 | 14.52 | 126.4, 129.0 | 112 us |
| the lighting lane                         |  7.51 |  7.70 | 1.0 | 7.5, 7.7 ms |
| one compute encoder of small dispatches   |  4.35 |  4.50 | 1.1 | 4.0, 4.1 ms |
| image copies                              |  3.19 |  3.29 | 92.9, 95.1 | 34.3, 34.6 us |
| the other dispatch encoders               |  1.80 |  1.86 | 9.9, 10.1 | 182 us |
| timestamps                                |  0.48 |  0.50 | 108 | 4.5 us |
| other                                     |  0.22 |  0.22 | 23 | 10 us |
| **the device busy (union of everything)** | **28.90** | **29.67** | | |

The lighting lane's encoder, a frame: median 7.62 ms in both traces (7.59 to 8.52). The
long run of small dispatches is one encoder and one interval a frame: median 4.26 ms.

**The compute record held memory where the frame had its G-buffer.** The first record of
this base (`dev6-0-rec`: `PSXRS_DIAG_COMPUTE_RECORD` with `PSXRS_DIAG_RECORD_DEVICE=120`
and `PSXRS_DIAG_RECORD_HASHES=a2fcc356`, the player stopped by PID after a 4 s trace at
335 s) printed, for eight of the dispatch's nine drawn targets, `2088960 device texels for
a level of 2073600: kept as memory`: `compute_record_device.rs` refused a target with more
texels than the T#'s level, and a target is padded (1920x1088 for a T# of 1920x1080; the
depth target and its stencil plane 2048x1152). So that record held guest memory (which on
gfx7 a drawn target never reaches) for the depth, the stencil and five colour targets, and
DEV4-FL's record was made by the same code (inferred: its log is gone, the refusal and the
padded targets were both in its base), so its bench was not on the frame's inputs for
those images either. The bench on that record: 7.22 ms a dispatch against the game's 7.62
(5% under, as DEV4-FL's 4% under).

Fixed (diagnostic code only): a target's rows are read at the target's own width
(`RenderDevice::diag_target`) and the level takes their top left; a T# of several slices
shown by a one-layer target takes it as its first slice. Test:
`renderer/tests/compute_record_device.rs`, `a_padded_targets_rows_give_the_level_its_top_left`.
The second record (`dev6-0-rec2`, dispatch #5160, groups `[120, 68, 1]`, 316 MB) has all
nine targets from the device (`drawn target 1920x1088 into 1920x1080x1` and the like). The
game's lane encoder in that walk's trace: median **7.66 ms** (67 frames, 7.62 to 9.44).
A third (`dev6-0-rec3`, dispatch #5400) also reads every layer a target has
(`RenderDevice::diag_read_layers`: the T# at `0x908250000` is four slices shown by a
target of two layers); the game's lane encoder there: median **7.63 ms** (83 frames).

**The bench does not agree with the game on the frame's own inputs, so it decides nothing
here.** `gpu/tests/diag_hot_pair.rs` on the lane path, ten runs, the dispatch's interval
from a Metal System Trace of the bench (scratch `dev6/bench2.sh`), load 4.3 to 5.2:

| Record | bench, median | the game, same walk | |
|---|---:|---:|---:|
| `dev6-0-rec`: targets kept as memory | 7.22 ms | 7.62 ms | -5% |
| `dev6-0-rec2`: targets from the device | 9.33, 9.33 ms | 7.66 ms | +22% |
| `dev6-0-rec3`: and every layer | 9.35, 9.35 ms | 7.63 ms | +23% |

With the targets' texels the kernel does more work on the bench than the game's own
dispatch takes, and with memory in their place it does about the game's. Why is not found:
the bench uploads each T# as a stored image of the T#'s size where the game binds the
drawn target itself (a depth image, padded sides, and for `0x8fd9d0000` a new target of
zeros, `stored_larger.rs`; that one and `0x8fc9e0000` are only written by the module).
Until the two agree, differences are judged in the game through `PSXRS_DIAG_MODULE_SWAP`
(a walk an experiment) and the bench's numbers below are given as the bench's only.
(Step 4 found later that on `dev6-0-rec3` the bench is the game's time times 1.225 for
three modules of very different cost: its ratios hold, its milliseconds do not.)

**The dispatch's output is not the same from run to run on one binary.** Two runs of the
base module on `dev6-0-rec2` with `PSXRS_DIAG_D2_DUMP`: the two images it writes
(`0x8fc9e0000`, `0x8fd9d0000`: 7.47 million dwords changed by the dispatch) differ between
the runs in 2 dwords, and the buffer it updates atomically (`0x8edc0c000`, 25,687 dwords
changed) in 3,221. So "bit-equal to the base's" cannot be shown for this kernel beyond
"no further apart than two runs of the base"; the lists are built by atomic counters in
the order the device runs the threads.

### Step 2: the guards on stores, atomic updates and shared words

What the emitter writes today (`draw.rs`, `updates.rs`, `shared.rs`):

- a buffer store (`store_dword`) and a buffer's atomic update (`update_dword`): the index
  selected (the dword inside the range, else 0), then the store or update in a block
  entered where the guard and the bound hold. One select;
- a shared word (`shared_word`): the index selected, the load, the value selected (two
  selects, as a buffer load was before DEV5-FL); a shared store or update
  (`shared_effect`): the index selected, the access chain outside the block;
- a guest word (`guest_word.rs`): no module the pier's frame runs has one (no
  `PhysicalStorageBuffer` in any of the 74 compute modules or the draw modules of the
  walk's swap folder), so no form of it can be measured on real inputs here. Not touched.

The candidate forms keep D4 exactly (an access past the range touches nothing, a load
reads 0): **shared loads** in a block entered only inside the array, 0 by `OpPhi`, no
select; **stores and updates** with the index not selected and the access chain inside the
block the condition already guards. Both are edits of the module's SPIR-V (scratch
`dev6/guardedit.py`, each output through `spirv-val`), so nothing was built for them
before they measured.

What the modules hold. The lighting module (`cc8675341bf06826.spv`, 58,282 words: 8
loops, 17 barriers, 881 selects of which the forms above are 63): 20 shared loads, 17
shared stores, 6 shared updates, 20 buffer updates (`OpAtomicAnd`/`OpAtomicOr`), no buffer
store. Of the 881 modules of the walk's swap folder, 78 hold a store or update with a
selected index (3 to 91 each); only the two lighting modules and two others hold a shared
load of this form.

On the bench (lighting record `dev6-0-rec3`, ten runs each, the bench's own numbers):

| Module | dispatch, median ms |
|---|---:|
| as translated (two runs of ten) | 9.35, 9.35 |
| stores and updates without the select, shared loads in a block | 9.40 |

and on `dev6-0-rec2` (base 9.33, 9.33): shared loads in a block 9.40; shared loads with no
bound at all 9.19; stores and updates without the select 9.35; both forms 9.39. **No form
is faster on the bench**, and no bound at all on the 20 shared loads is 1.5% (inside two
runs' spread of one module here: 9.03 to 9.44).

In the game, which decides: `dev6-2-forms`, the base binary and image with both forms
swapped into all 78 modules (`PSXRS_DIAG_MODULE_SWAP`; the log has `lane swap: ...
replaced` for 78 distinct modules), two traces. Device ms a frame, base (`dev6-0-base`)
and the forms, at 285 s and 345 s:

| Encoders | base | both forms |
|---|---:|---:|
| the lighting lane (sum a frame) | 7.51, 7.70 | 7.75, 7.57 |
| the lighting lane (median encoder) | 7.61, 7.62 | 7.67, 7.64 |
| the long run of small dispatches (median encoder) | 4.24, 4.26 | 4.28, 4.31 |
| the other dispatch encoders | 1.80, 1.86 | 1.91, 1.88 |
| render passes | 14.20, 14.52 | 14.63, 14.12 |
| **the device busy** | 28.90, 29.67 | 29.81, 28.72 |

**Disproved: no encoder is shorter** (the lane and the long run are each 0.02 to 0.06 ms
longer by their medians, inside the traces' spread). By the wave's own falsifier nothing
was built: the emitter keeps its forms, and no image was made with them. The walk did its
49 steps and its pier median was 50.05 ms (base 49.9); it ended `failed` on `lift guest
halted (exit 1)` in `game/lift-run.log` at the close, which the base walk did not show
(not looked into: the swapped modules were an experiment's, not a build's).

Why the load's form helped DEV5-FL and these do not is not shown; what differs is that
DEV5-FL's gain needed the buffer's length asked once at entry as well as the branch (its
step 2: the branch alone 4.50 against 4.36 ms), and these accesses already use the entry
length or a constant one.

### Step 4 (measured before step 3's records were in): the lighting kernel and its barriers

Not built. What was measured, in the game and on the bench, and the design it supports.

The module edited as SPIR-V (scratch `dev6/spvedit.py`, each through `spirv-val`) and run
in the game by swap, one 4 s trace at 300 s each, the player stopped after it
(`dev6-x-nobar`, `dev6-x-trunc`: the picture of those walks is wrong by intent), beside
the bench on `dev6-0-rec3`:

| The lighting module | the game, median encoder | bench, median | bench / game |
|---|---:|---:|---:|
| as translated | 7.63 ms | 9.35 ms | 1.225 |
| no barrier at all | **4.79 ms** | 5.86 ms | 1.223 |
| nothing run after its last barrier (the cull and lists) | **1.32 ms** | 1.62 ms | 1.227 |
| that, with no barrier | | 1.21 ms | |
| one barrier kept (the 1st) | | 8.98 ms | |
| the per-pixel loops (5 to 8) left after one turn | | 7.33 ms | |
| every loop left after one turn | | 6.83 ms | |

- **The bench is the game's dispatch times 1.225**, the same factor for three modules
  whose times differ fivefold (1.223 to 1.227). So on a record that holds the frame's
  targets the bench is good for ratios to under 1%, and its 22% is the bench's own (not
  found; the device is idle between its runs, where the game keeps it busy 29 of 50 ms).
  The earlier 5% under was that factor and too little work together.
- **The barriers are 2.84 ms of the lane's 7.63 in the game** (DEV4-FL: 3.6 of 8.9 on its
  bench). Any one of them costs nearly all of it (bench: 8.98 with one, 9.35 with 17).
- **The cost is in the half that has no barrier.** The cull and lists, which hold all 17
  barriers, are 1.32 ms; without them 1.21 / 1.225 = 0.99 ms: their barriers cost them
  0.3 ms. The per-pixel half is 7.63 - 1.32 = 6.31 ms in the kernel as it is and
  4.79 - 0.99 = 3.80 ms in a kernel with no barrier: **2.5 ms is what the per-pixel half
  pays for sharing a kernel with a barrier**, as DEV4-FL inferred. It is not the live
  values kept across a barrier (the first barrier, 270 lines into the function, costs what
  the last does).
- **With the frame's targets the per-pixel loops do turn**: left after one turn the
  dispatch is 7.33 ms on the bench, 22% less. DEV4-FL's "leaving every per-pixel loop
  after one turn changes nothing" was the record without the G-buffer. (DEV3-FL's step B,
  early exits in the game, stands: it was measured in the game.)

So a kernel cut at the last barrier is worth, in the game's milliseconds: the first
dispatch 1.32, the second 3.80 if it starts from carried values (**5.1 ms against 7.6,
-2.5 ms**), or 4.79 if it runs the first half again without its effects (**6.1 ms,
-1.5 ms**), less what the carrying costs.

**What the cut has to carry** (the module's last barrier is at line 6,793 of 12,994 of
its listing; scratch `dev6/live.py`, `impure.py`):

- 111 values made before the cut are used after it, and 159 of the function's 189
  variables. Of the 111, 32 depend on nothing the kernel writes, 17 on loop phis alone,
  and **62 on a load of shared memory**. Carried as they are that is 62 dwords for each
  of 2.09 million threads, 518 MB a frame: not a buffer to write and read in a frame.
- The group's shared memory is 1,792 dwords (7 KiB a group, 58 MB for the 8,160 groups).
  Its accesses by barrier phase: counters at dwords 0, 123, 128, 255 (atomic adds in
  phases 9 and 10), depth bounds at 384 and 385 (atomic min and max, phases 6 and 7), 386,
  four lists at byte offsets 4, 496, 516 and 1,024 (stored in phases 9 and 11), and five
  runs of one dword a thread at 1,548, 2,572, 3,596, 4,620 and 5,644. After the cut the
  kernel loads the lists, a counter and its own thread's dwords, and stores only its own
  thread's dwords (5,644 and 4,620).
- Every load of shared memory before the cut is in a later phase than every store or
  update of the dwords it reads (phase 5 and 14 read the thread's dword stored in phase
  4; phase 9 reads 384 to 386, last written in phases 6 to 8; phase 12 reads the counters
  and lists of phase 9), and no value used after the cut depends on what an atomic update
  found. No barrier is inside a loop.

**The design this supports** (for the next wave; nothing of it is in the tree):

1. Two dispatches for a program whose last barrier is outside every loop and branch.
   The first is the program up to that barrier, then each thread copies its share of the
   group's shared memory into a scratch buffer (group index times the array's dwords).
2. The second is the whole program with no barrier, the first half's stores, updates and
   image writes left out, and every access of shared memory an access of that buffer at
   the group's base. Values the second half needs are computed again by the first half's
   own instructions; nothing a thread holds is carried.
3. It is sound only where each shared load before the cut that the second half depends on
   reads dwords no later or same-phase store or update can touch, and where no needed
   value depends on an update's result. That needs the barrier phase of every shared
   access (straight-line here), a slice of the first half by what the second needs, and
   a proof that two shared indices differ (constants; one dword a thread at different
   bases; a list index against a thread's dword cannot be told apart statically, so a
   load like that must be outside the slice or the program is not cut). A program that
   fails any of it stays one dispatch.
4. Cost by the table: 1.32 + 4.79 ms and the copy of 58 MB, against 7.63.

Why it was not built here: it is a translator pass (phases, slice, alias rule), a second
module and pipeline a program, a scratch binding in the lane path and the ordering of the
two dispatches, each with tests; the measurements above were what this wave's time
bought. The bench can now judge it (ratios to 1%), and its outputs can be compared with
the base's to within the base's own run-to-run difference (2 dwords of 7.47 million).

## Takeover (second agent, 2026-12-12)

The first agent was stopped after steps 1 to 5 above. Base: `dev6` at `4997dcaa`, which merges
`macos` `0d648f14` (draw reads on a binding thread; `fragmentStoresAndAtomics` and
`vertexPipelineStoresAndAtomics` on; device-kept lane copies). Gates on it: 7,837 passed,
0 failed; binary and image rebuilt from it (03:04). The stopped walk
`build/play/20261212-030452-dev6-m-base` is incomplete and not used.

WP4's gate, as the wave works to it: "measured reduction in kernel/encoder and whole-scene
GPU work, unchanged validated outputs, no new artifacts." Falsifier: "fewer
instructions/registers/barriers fail to reduce device time, or only blank-input records
improve. Stop that approach and profile the actual limiter. The full GPU frame must
ultimately fit the 16.7 ms throughput budget; CPU overlap cannot substitute for this."

Plan:

- **A, the merged base.** One walk with two traces (`walk2.sh`, as step 1; a second walk if
  the first ends on `game capture unavailable: no retained game frame`), the pier median and
  the per-encoder table against step 1's; whether the merge changed an encoder, the pass
  count or the picture (sheets beside `dev6-0-base`'s). The lead then cut the bench re-run
  (the merge did not touch the lighting kernel; step 4's ratios stand), so it was not run.

**A, measured.** `build/play/20261212-030900-dev6-m-base1` (`build/s1fl/dev6-m-base1/`), no
diagnostics, two traces; load 1.9 at the start, 4.1 and 3.7 at the traces (the player 300%
of a core). `completed`, `"success": true`. Pier windows 22 to 40: median **50.7 ms** (50.2
to 51.7; step 1: 49.9). Device ms a frame, at 285 s and 345 s (78 and 77 frames):

| Encoders | step 1 (`89b0c747`) | merged (`4997dcaa`) |
|---|---:|---:|
| render passes | 14.20, 14.52 | 14.11, 14.02 |
| render encoders a frame | 126.4, 129.0 | 128.1, 128.0 |
| the lighting lane | 7.51, 7.70 | 7.57, 7.56 |
| the long encoder of small dispatches | 4.35, 4.50 | 4.34, 4.38 |
| image copies | 3.19, 3.29 | 3.09, 3.08 |
| the other dispatch encoders | 1.80, 1.86 | 2.01, 1.92 |
| **the device busy** | **28.90, 29.67** | **28.94, 28.83** |

The merge changed no encoder beyond the traces' spread, nor the pass count (the render
encoders a frame). Sheets read beside `dev6-0-base`'s: title, loading, the pier frames 009
to 015 the same; frames 007 and 008 are other shots of the same cutscene (its timing, 2 s
apart in the harness). The pier median is 0.8 ms above step 1's with the same device frame.

The lead then added, after the cut, three changes in this branch, one commit and one trace
walk each, kept only if the device frame shortens: buffer bounds checks dropped where the
translator proves the access in range; a sampled colour target bound directly where its pass
does not write it; the small programs' cross-lane operations through shared memory as native
subgroup operations.
- **B, the cut (design above, items 1 to 4).** In the translator: a planner that finds the
  last group barrier outside every loop, builds the second half's program (the first half's
  effects and its loops no value needs left out), and checks the soundness rules (item 3)
  on what that program keeps live; the emitter's two forms (the first: the program to the
  barrier, then the group's shared memory copied to a buffer at the group's base; the second:
  no barrier, every shared access in that buffer). In the lane path: the module carries the
  two forms; a dispatch of a cut module is two dispatches over the same bindings and a
  group-memory buffer, one after the other in the run. Bench with real inputs first
  (`dev6-0-rec3`, against the base's 9.35 ms and the outputs' run-to-run difference), then a
  walk with traces; kept only if the gate holds.

Files expected: `crates/shader/src/passes/cut.rs` (planner, new), its rules in a second file
if it outgrows 200 lines, `crates/shader/src/backend/spirv/shared.rs` and a new
`group_memory.rs` beside it (the copy and the buffer form), `crates/shader/src/backend/spirv/
mod.rs`, `crates/shader/src/model/dispatch_module.rs` (the two forms), tests under
`crates/shader/tests/`; `crates/gpu/src/services/renderer/compute_lane_run.rs`,
`compute_lane.rs`, `platform/lane_entry.rs`, `platform/wave_lane.rs` and `wave_lane_record.rs`
(the second binding), the buffer beside the GDS's (`platform/gds.rs` or `compute_objects.rs`).

**B, built and measured (kept).** The design's item 2 (the second half computes the first
half's values again) is not sound for the lighting kernel: the values its second half needs
depend on what first-half updates found (the light lists' counters, `ds_add_rtn`, values 557,
573, 591 and 928 of its 4,953), which no second run gives again. A first form with snapshots
of shared memory at phase starts was refused there for that reason and dropped. What is
built instead (`passes/cut.rs`, `cut_rules.rs`): the second half computes again only what is
local and reads nothing the first dispatch changed (constants, arithmetic, compares and
selects, inputs, user data, descriptors, reads through a kind of resource the program never
writes, outside every loop); every other first-half value it needs is **carried**: the first
half stores it to the group-memory buffer as soon as it is made (a loop's each turn, so the
last turn's stays), the second loads it where it was made (`backend/spirv/group_carry.rs`).
Group `g` holds its shared memory at the barrier, then value `k` of thread `t` at
`dwords + k·threads + t`. That is sound for any program; the soundness rules on shared loads
are gone with the snapshots. The lighting kernel: 1,792 dwords of shared memory, **62
carried values** a thread, 256 threads a group, 8,160 groups: a 577 MB buffer (made once,
kept; a 1 GiB power of two).

Bench (`diag_hot_pair`, record `a2fcc356`, Metal trace, 4 runs each, lighting dispatches
alone): whole **8.93 to 9.37 ms** (median 9.34); cut, first half **2.00 to 2.17**, second
**3.63 to 4.37** (5.6 to 6.5 together). The bench's own GPU total per run rose from 32 to
66 ms: the fresh 1 GiB buffer's first touch in each new process (the game makes it once).
Outputs against the uncut run of the same binary: one buffer differs, 3,421 dwords in
2,300 of its 256-byte records, and **every one is a permutation of the uncut record** (the
16-bit light indices of a tile in another order: the order list appends land in, which the
console leaves to the hardware too); every image and every other buffer is the same. The
base's own run-to-run difference is 2 dwords, so this is outside it by order alone.

Game, `build/play/20261212-035646-dev6-b-cut` (`build/s1fl/dev6-b-cut/`), image rebuilt,
cold caches: ended `failed` on the known side fault after the pier (`game capture
unavailable: no retained game frame`, one, at 167 s); 49 of 49 steps. Pier windows 21 to 40:
median **49.9 ms** (48.8 to 52.4; A: 50.7). Device ms a frame at 285 s and 345 s:

| Encoders | A (`dev6-m-base1`) | cut |
|---|---:|---:|
| render passes | 14.11, 14.02 | 14.60, 14.60 |
| the lighting lane (now its first half) | 7.57, 7.56 | **3.80, 3.77** |
| the long dispatch encoders (`bigdisp`: now with the second half) | 4.34, 4.38 | 6.51, 6.49 |
| image copies | 3.09, 3.08 | 3.34, 3.31 |
| the other dispatch encoders | 2.01, 1.92 | 1.93, 1.86 |
| **the device busy** | **28.94, 28.83** | **27.81, 27.69** |

The lane and the encoder the second half joined: 11.91 and 11.94 ms before, 10.31 and
10.26 after (**-1.6 ms**); the device frame **-1.1 ms**. The render passes are 0.5 ms more
in both traces (the same modules; not looked into). Pictures: `016-pier.png` differs from
A's by a mean 9.2 of 255 a byte (A from `dev6-0-base`'s: 4.7; the cut from that: 7.3); read
side by side, the three show one scene, the swinging lamp's pool on the floor and the light
on the character's hair at another place in each; nothing new on screen. The look frames
(017 to 019) are other camera positions between any two walks (30 to 42 between the two
bases), so they are not compared.

**The lead's change 3, a sampled colour target bound without a new copy where its draws do
not write it (kept).** Why a sampled colour target is copied at all, from DEV5-FL's pass
list (`dev5-4-seapass`): a texture over a 1920 x 1088 target shows its 1920 x 1080 part,
so the part is copied for each draw that samples it (`parts.rs`), and a later draw of the
batch reuses the copy only while the target's draw count is unchanged (`shared_parts.rs`).
Every draw attached to a target counted as one, so the G-buffer's decal draws, attached to
all five targets, copied two to four of them again each draw. Built as the depth case was
(`f7a0af20`): a colour target the draw changes no texel of (every export into it masked
off, no start value, no stage storing to it; `DrawRequest::unchanged_colors`) no longer
counts (`render/record.rs`); test `only_a_masked_off_colour_target_is_unchanged`. A target
the decals do write keeps a copy a draw, as it must. (A part of a padded target cannot be
bound as the target itself: a view cannot crop, and the texture's coordinates span its own
size.)

Game, `build/play/20261212-041929-dev6-3-colour` (`PSXRS_DIAG_PASS_LIST=312:1500`, the
listed frame between the traces), image rebuilt, cold caches: the same side fault, 167 s.
Pier median **50.0 ms** (49.1 to 52.3). In the list, the decal draws' `8fb1f0000` is no
longer copied with each (they sample it and do not write it); `8f9a00000` and `86bd88000`
still are (they write them). Device ms a frame, at 285 s and 345 s:

| Encoders | cut (`3cb3da3d`) | this |
|---|---:|---:|
| render passes | 14.60, 14.60 (132.5, 130.1 a frame) | 14.11, 14.33 (127.1, 128.4) |
| image copies | 3.34, 3.31 | 3.05, 3.06 |
| lane + long dispatch encoders | 10.31, 10.26 | 10.05, 10.05 |
| **the device busy** | **27.81, 27.69** | **26.79, 27.12** |

The device frame **-1.0 and -0.6 ms**; the copies -0.3, the render passes -0.5 and -0.3 with
3 to 5 fewer passes a frame. The render passes are back to A's (14.11, 14.02), so part of
that is the spread between walks (A's pass count was 128); the copies are below both walks
before. `016-pier.png` differs from A's by 4.1 and from `dev6-0-base`'s by 4.6 (bases: 4.7):
the same picture. With the cut in this build too, the cut walk's 9.2 was that walk's
lamp timing, not the cut.

**The lead's change 2, a bound dropped where the access is proven in range (kept,
commit `3fcdf01e`).** What can be proven: a buffer's length is the V#'s, which a draw module
(translated ahead, for any V#) never knows; a lane module is compiled for its dispatch's
descriptors already (`LaneFor`), so it is the place. The lighting kernel's 272 guarded
loads, by what their dword is built from (IR of `a2fcc356`): 60 constants alone; 16
constants and a first-lane read; 24 constants, thread numbers and table words; 16 constants
and a group number; the rest through other loads, shared words, subgroup values or loop
values. Built for the first kind: `DispatchModule::constant_reach` gives, for each binding a
program loads constant dwords of, one past the highest; the lane dispatch compiles for the
dwords its binding holds, capped at that reach (`known_dwords`, so a dispatch whose ranges
cover the loads asks for the same module); a load at a constant dword below it is emitted
with no bound (`draw_lengths.rs` `in_range`), every other load keeps its guard. Test:
`shader/tests/buffer_reach.rs` (the reach, the load's branch gone when known, kept when the
binding is shorter; both modules through `spirv-val`). Thread and group numbers were not
taken: a group's count is not in the compile's key, and the table words are not known.

Outputs (bench, the record, against the cut alone): the tile lists' order as before, and 3
dwords in the packed data after them off by one in a 16-bit field; two runs of this build
differ from each other the same way (2 dwords there, and the lists), so that is the
run-to-run difference, not the change. Lighting dispatches on the bench: first half 2.00 to
2.05 ms, second 4.18 (the cut's: 2.00 to 2.17 and 3.63 to 4.37).

Game, `build/play/20261212-044219-dev6-2-reach`, image rebuilt: **`completed`, `"success":
true`, no runtime faults**. Pier median **49.5 ms** (40.8 to 50.7). Device ms a frame:

| Encoders | colour (`8d85bdc4`) | this |
|---|---:|---:|
| the lighting lane (first half) | 3.74, 3.78 | **3.56, 3.58** |
| the long dispatch encoders (second half among them) | 6.31, 6.27 | 6.27, 6.29 |
| render passes | 14.11, 14.33 (127.1, 128.4 a frame) | 14.32, 14.25 (130.1, 130.0) |
| image copies | 3.05, 3.06 | 3.09, 3.07 |
| **the device busy** | **26.79, 27.12** | **26.89, 26.78** |

The encoder it targets is 0.2 ms shorter in both traces; the device frame is 0.12 shorter on
the mean (+0.10 and -0.34), inside the spread the render passes give between walks (two more
passes a frame here). Kept on that, by the lead's rule, with the margin stated.
`016-pier.png`: 3.5 from `dev6-0-base`'s, 5.6 from A's, 4.8 from the colour walk's.

**Gates on `3fcdf01e`** (the last code commit): `cargo fmt --all --check` clean; `cargo
clippy --workspace --all-targets -- -D warnings` clean; `PSXRS_SPIRV_VAL=... cargo test
--workspace --no-fail-fast` under the lock: **7,856 passed, 0 failed**, 41 ignored (the
base: 7,837); `cargo test --release --locked -p cli --test style`: 2 passed. The final walk
is change 2's above (that binary and image).

**The lead's change 4, the small programs' wave operations as native subgroup operations:
not built, as it cannot be on this device.** The six of the eight most frequent small
modules that have wave operations (`sw-s-*-base`, read with `spirv-dis`) already make each
with native subgroup instructions: 8 to 14 `OpGroupNonUniform*` each (ballots, votes,
first-lane reads), and 4 to 10 `OpControlBarrier`; the other two have none. A gfx7 wave is 64
lanes, and the device's subgroup is 32 (`platform/subgroups.rs` requires exactly 32;
Apple's SIMD width): the barrier and the two `Workgroup` words around each operation are
the exchange between a wave's two subgroups (`backend/spirv/wave_vote.rs`, `wave_first.rs`),
without which a ballot, vote or first-lane read would answer for half a wave. No device
subgroup holds 64 lanes, so nothing remains to translate natively. What the exchange costs
was measured in step 3: those same modules with every barrier removed ran within their own
spread on the bench (-3.5 to +3.1 us of 44 to 57), and the small programs' time is their
bodies' length.

### Step 3: the small dispatches

Nothing built; the limiter was found and it is not the one expected.

**What a frame holds** (`dev6-0-disp`, `PSXRS_DIAG_DISPATCH_TIMES=1`, each dispatch
alone): about 400 dispatches a frame. Program `5b1e2375` 93 to 130 a frame (groups 1 to
11 by 1 by 1, 51 us alone); `e7705c9f`, `211503c1`, `53062fec`, `3b94cbd9` about 32 a
frame each (42 to 48 us alone); `929b8015`, `ed937c25`, `1418d3f2` and two more 15 to 18
each; one wave-model dispatch of 15 by 15 groups, 0.7 ms. All 73 small modules are
`LocalSize 64 1 1`. The long encoder of the trace is `vkCmdDispatch` alone.

**Each of the eight most frequent, recorded at the pier and run alone on the bench**
(`dev6-3-recsmall`, records `rec-small/`; 30 runs, median us; "trivial" is the module with
its body skipped after the entry's variables, so the dispatch, its bindings and the
pipeline are all still there):

| Program | module | words | barriers | loops | as translated | no barrier | loops left after one turn | trivial |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `5b1e2375` | `9284ccf4f6620fb8` | 10,345 | 0 | 1 | 56.5 | 57.6 | 26.7 | 4.3 |
| `e7705c9f` | `9a516d4f1a9f0b5c` | 23,589 | 6 | 3 | 56.5 | 55.5 | 52.7 | 9.5 |
| `211503c1` | `40aa99339ec293da` | 23,610 | 4 | 2 | 50.8 | 53.1 | | 10.4 |
| `53062fec` | `92ae92a8886122da` | 19,609 | 8 | 2 | 48.6 | 45.1 | | 6.7 |
| `3b94cbd9` | `3b3517c47e8c962e` | 19,592 | 8 | 2 | 44.3 | 45.0 | | 6.2 |
| `929b8015` | `2cb6084746a92ad9` | 13,673 | 0 | 0 | 30.7 | 30.0 | | 6.1 |
| `ed937c25` | `556ff5d9ffd00d5d` | 23,237 | 10 | 3 | 53.6 | 56.7 | | 6.5 |
| `1418d3f2` | `6994316c438d10ac` | 22,049 | 6 | 2 | 50.0 | 46.9 | | 10.2 |

(The bench's times alone are the game's times alone to about 10%: 56.5 against 51 us for
the first.)

- **The time is the body's**: a dispatch that binds the same and runs nothing is 4 to
  10 us, the body 25 to 50 us more. The fixed cost of a dispatch, which the summary of
  the dispatch times suggested (every program near 50 us whatever its size), is a fifth
  or less.
- **Barriers are not it here**: with none, each is within its own spread (-3.5 to
  +3.1 us). DEV4-FL's barrier finding belongs to the lighting kernel's 256-thread groups.
- **Loops are half of one program and little of another**: `5b1e2375` 56.5 to 26.7,
  `e7705c9f` 56.5 to 52.7.
- Without loops the time follows the module's size, 2.2 to 2.6 us for 1,000 words of
  SPIR-V (26.7 for 10,345; 30.7 for 13,673; 52.7 for 23,589), for one group of 64 threads
  as for eleven. That is what a thread running every instruction of a flattened body
  costs, or one cache miss a buffer load; which of the two was not separated.

**In the game** (`dev6-x-smalltriv`: 72 of the 73 modules given the trivial body by
swap, one trace at 300 s; the picture is wrong by intent): the long dispatch encoder is
gone (none over the threshold), all dispatch encoders but the lane are 0.95 ms a frame
against 4.3 + 1.8 = 6.1, and **the device is busy 23.82 ms a frame against 28.90 and
29.67**: the small programs' bodies are 5.2 to 5.5 ms of the device frame, and what is
left of them with no body, under 1 ms.

So for the 4.5 + 2 ms the limiter is neither the number of dispatches, their barriers,
nor the form of their guards (step 2 swapped these same modules): it is how long one
thread takes through a body of 10 to 24 thousand words. The next step is to cut what a
body executes: which half of a body is the cost (buffer loads against arithmetic) by
cutting one module at points along it on the bench, which now answers in a minute a
program, then the translator change that removes it. Not started here.

### Step 5: DEV5-FL's leftovers

**(a) The passes its pass-continuation step joined.** From the two pass lists DEV5-FL's
walks left (`PSXRS_DIAG_PASS_LIST=312:1500`, about one pier frame each:
`build/play/20261211-220150-dev5-0-base`, 143 passes listed, and
`20261212-001537-dev5-4-seapass`, 132). A pass that began for "a part copy" whose one
part is the draw's own depth target (`parts [(86b218000, 780, 438, n)]` with
`depth Some(86b218000)` and `86b218000` among the sampled targets) is a draw sampling a
copy of the depth it tests against. In the base's list those are, by the words of the
draw's vertex and pixel modules:

| Draws | colour targets | passes before | after | joined |
|---|---|---:|---:|---:|
| 1,319 with 2,125, 2,125, 1,269, 1,269 | the five G-buffer targets | 4 | 1 | 3 |
| 9,102 with 29,786 | `8fc9e0000` | 1 | 0 (in the pass before) | 1 |
| 3,096 with 25,916 (two draws) | `8fc9e0000` | 2 | 1 | 1 |
| the sea: 40,598 with 42,573 (two), 34,794 with 42,586 (eight) | `8fd9d0000` | 10 | 1 | 9 |

**14 named**, each of that kind by its list line, and in the base's list each copy's
write count is one more than the draw before's (`12d`, `12e`, `12f`, `130`: step 4's
defect, every attached draw counted as a write), so after step 4 they share one copy and
after step 5 one pass. The last walk's list has one such pass where the first group's
four were, none for the 29,786-word draw, one for the 25,916-word pair and none for the
sea (it is inside the pass before). Not joined, as they should not be: two draws of 2,396
with 3,387 and eight of 1,276 with 6,128, whose copies are of a target they also write
(a new count each), and the pair 5,610 with 2,454 (a depth write between them).
The traces' 17 (144.7 and 142.8 passes a frame before, 126.4 and 126.8 after) is 14 and
the difference between two walks' frames: the two listed frames differ by 11, with three
more passes for "other attachments" in the later one (68, 71), and DEV4-FL saw 1 to 4
passes between walks of one binary. No draw of another kind was joined.

**(b) The five `platform::render` device tests that fail on MoltenVK.** Run on this
base (`PSXRS_VULKAN=1 cargo test -p gpu --lib platform::render`, MoltenVK): 107 passed,
5 failed. Each read with `git log` and `git blame`; none was run on 4de3b2d3.

| Test | fails at | what it asserts | did DEV5-FL touch it |
|---|---|---|---|
| `depth_ranges::draws_that_differ_only_in_their_depth_range_have_their_own_pipelines` | `tests/depth_ranges.rs:68`, `assertion failed: first.context.supported.unrestricted_depth_range` | the device has `VK_EXT_depth_range_unrestricted` | no: MoltenVK does not offer it; test last changed a28f6d4c (12-10) |
| `depth_ranges::draws_that_differ_only_in_their_depth_clamp_have_their_own_pipelines` | `tests/depth_ranges.rs:78`, `...supported.depth_clamp_control` | the device has `VK_EXT_depth_clamp_control` | no: the same |
| `depth_bias::a_conservative_draw_is_made_and_covers_what_the_plain_one_does` | `tests/depth_bias.rs:55`, `...supported.extras.conservative_raster` | the device has conservative rasterisation | no: the same; test last changed a15a36c9 (a merge, 12-11) |
| `stored_surfaces::tests::a_store_through_the_srgb_view_is_refused_by_name` | `tests/stored_srgb.rs:224`, `refused: []` | a dispatch's store to an `R8G8B8A8_SRGB` target is an error | no: the dispatch is not refused on MoltenVK; `stored_surfaces.rs`, `storage_images.rs` and the test are the same files at 4de3b2d3 and here |
| `barriers::a_draw_samples_its_own_depth_only_read_only` | `tests/barriers.rs:46`, `sampling its own depth: [Recorded { ... layouts: [DEPTH_STENCIL_ATTACHMENT_OPTIMAL, TRANSFER_SRC_OPTIMAL] ...` | a draw sampling the depth it tests against moves the target to `DEPTH_STENCIL_READ_ONLY_OPTIMAL` | the test's 18 lines are b2d9f0e2's, unchanged; it fails because on Metal the plane is copied instead (`part_shown.rs`, M7, 8e92bf15), which is before DEV5-FL. DEV5-FL changed which draws share that copy and continue the pass (`attach.rs`, `depth_read.rs`, `pass.rs`), not that the first such draw copies: by reading, not by a run of the older tree |

Three assert a device feature MoltenVK lacks and would be skips, not failures, if the
tests asked first; two assert the path of a device that is not Metal's. None is DEV5-FL's.

**(c) `PSXRS_DIAG_DRAW_BURST` removed** (commit `4ff0769a`): `execute_draw_record` takes
the repeat count alone, a run is the one draw.
