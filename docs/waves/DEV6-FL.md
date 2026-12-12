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

**The dispatch's output is not the same from run to run on one binary.** Two runs of the
base module on `dev6-0-rec2` with `PSXRS_DIAG_D2_DUMP`: the two images it writes
(`0x8fc9e0000`, `0x8fd9d0000`: 7.47 million dwords changed by the dispatch) differ between
the runs in 2 dwords, and the buffer it updates atomically (`0x8edc0c000`, 25,687 dwords
changed) in 3,221. So "bit-equal to the base's" cannot be shown for this kernel beyond
"no further apart than two runs of the base"; the lists are built by atomic counters in
the order the device runs the threads.
