# DEV5-FL: WP4, the device time of the pier frame's render passes

Work package: **WP4** of docs/18-MACOS-GAMEPLAY-ROADMAP.md ("reduce GPU service demand").
Base: `dev5` from `macos` at 4de3b2d3. Machine: M2 Ultra, MoltenVK, lift backend. Worktree
`/Users/chris/Projects/psxrs-dev`. Title: inFAMOUS First Light (CUSA00575).

## The order, as given

1. Goal: reduce the device time of the pier frame's render passes: 18.6 to 19.3 ms of a
   33.6 to 34.7 ms device frame against a 16.7 ms budget.
2. WP4's gate: "measured reduction in kernel/encoder and whole-scene GPU work, unchanged
   validated outputs, no new artifacts."
3. WP4's falsifier: "fewer instructions/registers/barriers fail to reduce device time, or
   only blank-input records improve. Stop that approach and profile the actual limiter."
4. Step 1: a draw record and bench (one real draw of the heaviest pixel module with its real
   bound inputs, replayed by a test under `crates/gpu/tests`), validated against the game's
   trace for the same draw. A bench that does not agree is not used for decisions.
5. Step 2: where the heavy passes' time goes, on the bench and by Metal trace: cost a pixel
   against pixels shaded, lost early depth/stencil, the 245 guarded reads, the 37 samples,
   formats and load/store actions of the five heaviest passes, pass splits.
6. Step 3: what the measurements support, one step at a time, each checked in the running
   game by Metal trace at the pier against the same day's base, kept or reverted.
7. Not to be tried again (disproved with real inputs, DEV3-FL and DEV4-FL): grouping lane
   dispatches; early loop exits; branches put back round predicated-off work; fewer barriers.
8. Out of scope: the lighting dispatch, the one-group dispatches, image copies, CPU work,
   Second Son; F1 rounding kept; no stubs, no dropped draws, no lower resolution.

## How it is measured

As DEV4-FL.md: `scripts/play.py firstlight-walk` under the machine lock, two Metal System
Traces of 4 s at harness times 285 s and 345 s, `metal-gpu-intervals` grouped by encoder,
each encoder's channels united, frames cut at the lighting dispatch (scratch
`dev5/walk2.sh`, `enc.py`, copies of DEV4's). Pier median: windows 21 to 40 of
`lift progress graphics:`. A step is judged by encoder times and device unions at an equal
pass count, with the image copies' mean beside them to show the pier's level.

## The base the wave starts from (DEV4-FL's tables, binary 0ebc9f63 = this base's code)

| Encoders | ms a frame | a frame |
|---|---:|---:|
| render passes | 18.6 to 19.3 | 137 to 143 |
| the lighting lane | 8.8 to 8.9 | 1 |
| one compute encoder of small dispatches | 4.4 to 4.6 | 1 |
| image copies | 3.6 | 106 |
| the device busy (union) | 33.6 to 34.7 | |

Render passes: five over 1 ms are 9.3 to 9.8 ms; two single draws of the pixel module
`4673ed031828ee1b.spv` (42,573 words, 245 guarded buffer reads, 37 samples, one `OpKill`)
are 1.9 to 2.4 ms and 4.9 to 5.5 ms. This wave's own base walk is step 0 below.

## Plan and expected files

1. **Step 0, the day's base**: one walk of the base binary with two traces, the pass list
   and the draw trace of one pier frame (what the heavy draws bind and test).
2. **Step 1, the draw record**: `PSXRS_DIAG_DRAW_RECORD=<folder>` with
   `PSXRS_DIAG_DRAW_RECORD_PIXEL=<hash>`: a chosen draw's registers, its draw packet, the
   guest memory its request reads (taken by a reader that notes every range read while the
   request is built a second time), and each target it draws into or samples as the device
   holds it. Expected files: `gpu/src/formats/draw_record.rs`,
   `gpu/src/constants/draw_record.rs`, `gpu/src/services/renderer/draw_record*.rs`,
   `gpu/src/services/platform/render/diag_write.rs` (a target's texels put back),
   a public entry that replays a record through the product's own draw path, and the bench
   `gpu/tests/diag_draw_record.rs` with its fixtures. Unit tests for the format and the
   noting reader; a device test that a seeded target holds what was written.
3. **Step 2, experiments on the bench** (each a `spvedit.py`-style edit of the module run
   through `PSXRS_DIAG_MODULE_SWAP`, or a change of pass state in the replay): a trivial
   pixel module (the pass's fixed cost: load, store, raster), the guarded reads unguarded,
   the samples removed or made level 0, the discard removed, depth/stencil test off and on,
   load/store actions.
4. **Step 3**: product changes the bench supports, each gated in the game.

## Steps

(per step: hypothesis, files, test, numbers before and after, machine load, the gate)

### Step 0: the day's base, and what the two heavy draws are

Run `build/play/20261211-220150-dev5-0-base` (`build/s1fl/dev5-0-base/`), binary and game
image built from 4de3b2d3 in this worktree, with `PSXRS_DIAG_PASSES=1`,
`PSXRS_DIAG_PASS_LIST=312:1500`, `PSXRS_DIAG_DRAW_TRACE=1` with `PSXRS_DIAG_AT=312:1500`
(one pier frame's draws printed once, between the two traces) and `PSXRS_DIAG_MODULE_SWAP`
(modules written once). Load 8.0 at the start (`mds` 99.6% of a core), 4.8 at 285 s and 3.8
at 345 s (the player 234 to 236% of a core, WindowServer 41%, screen sharing 35%).

The harness ended `completed` (`harness exit 0`). Pier windows 21 to 40: median **59.55 ms**
(56.9 to 68.4). Device ms a frame by encoder, each encoder's channels united, frames cut at
the lighting dispatch (71 and 67 whole frames):

| Encoders | at 285 s | at 345 s | a frame | mean |
|---|---:|---:|---:|---:|
| render passes                             | 19.18 | 18.63 | 140.0, 136.3 | 137 us |
| the lighting lane                         |  8.84 |  8.71 | 1.0 | 8.7 to 8.8 ms |
| one compute encoder of small dispatches   |  4.54 |  4.36 | 1.1 | 4.0 to 4.1 ms |
| image copies                              |  3.60 |  3.51 | 108.3, 106.3 | 33.2, 33.0 us |
| the other dispatch encoders               |  2.03 |  1.95 | 10 | 200 us |
| timestamps                                |  0.50 |  0.48 | 106 | 4.6 us |
| other                                     |  0.23 |  0.22 | 22 | 10 us |
| **the device busy (union of everything)** | **34.25** | **33.25** | | |

One frame of the 345 s trace by encoder (frame 30): the two heavy passes are the 29th and
30th after the lighting dispatch, **2.02 ms** (vertex 0.18, fragment 1.84) and **3.90 ms**
(vertex 0.48, fragment 3.42); the ten passes after them are 87 to 134 us each, vertex-bound
(84 to 125 us of vertex time); two earlier passes are 1.25 and 0.90 ms, fragment-bound. The
frame's 113 image copies are 3.67 ms: median 29.6 us, the ten whole-plane depth copies of the
sea draws 29.8 to 35.2 us each (0.3 ms together), the longest 255.6 us.

**The heavy draws are not full-screen quads.** The draw trace and pass list of the pier frame
(draw 4929889 and the one after it, pixel program `dd80372e`, module of 42,573 words, vertex
program `c8e247c8`, module of 40,598 words):

- a triangle list of 43,422 indices (14,474 triangles): a mesh, the pier's sea;
- one colour target, `0x8fd9d0000`, **alpha-blended** (source alpha, one minus source
  alpha), 1920x1088;
- the depth target `0x86b218000` attached with the depth test on and **depth write off**,
  no stencil test;
- it samples three targets, `0x900100000`, `0x8f9a00000` and **its own depth target**, and
  14 textures (BC6H, BC1, BC4, RGBA16F);
- sampling its own attached depth needs a copy on Metal (`part_shown.rs`): the pass list
  shows a **new 1920x1080 copy of the depth target for each of the ten sea draws** (the two
  of the 42,573-word module and eight of the 42,586-word one), each a pass of its own
  ("a part copy"), although none of them writes depth: `attach.rs` counts every attached
  draw as a write of the target (`Target::writes`), so the copy an earlier draw of the batch
  made is never found again (`shared_parts.rs`).

So DEV3-FL's and DEV4-FL's "2.09 million pixels at 1 to 2.6 ns" was an assumption (a
full-screen quad): the draws are blended meshes whose shaded pixel count was never
measured, and each is preceded by a whole-plane depth copy and begins a pass that loads
and stores the colour target and the depth target.

### Step 1: the draw record and its bench (commit `21486deb`)

`PSXRS_DIAG_DRAW_RECORD=<folder>` with `PSXRS_DIAG_DRAW_RECORD_PIXEL=<program hash, hex>`
writes `<hash>-<n>.drec` for the chosen pixel program's draws: the draw's registers, every
guest range its request reads (the request is built a second time on a memory that notes its
reads, with the submission's texture reads forgotten first so none is skipped), and the
texels of every target it draws into or samples, read from the game's device.
`PSXRS_DIAG_DRAW_RECORD_EVERY=<seconds>:<draws>` records a group of consecutive draws again
every so many seconds, each group over the last, so a player stopped at the pier leaves the
pier's. `crates/gpu/tests/diag_draw_record.rs` (`PSXRS_VULKAN=1`,
`PSXRS_DIAG_DRAW_REPLAY=<file>`, `PSXRS_DIAG_DRAW_REPEAT`, `PSXRS_DIAG_DRAW_BURST`,
`PSXRS_DIAG_DRAW_OUT`) makes the targets on a device of its own with those texels and runs
the draw through the renderer's own draw path, one pass a run, and prints a digest of the
colour target after it. `PSXRS_DIAG_MODULE_SWAP` works there as in the game.

Two things the first records lacked, found by the replay refusing: a V# of no records is
still read (0 bytes), and textures the submission had already read were not read again by
the second request. A record is 252 MB (198 MB of textures in 23 ranges, 51 MB of targets).

**Agreement with the game**, same run, same seconds (`dev5-1-recval`: one 4 s trace at
335 s, the records the last group written before the player was stopped, 66 frames):

| The pass | game, median of 20 frames | bench, median of 12 runs | |
|---|---:|---:|---:|
| first sea draw, encoder union | 2.076 ms | 1.951 ms | -6% |
| first sea draw, fragment sum  | 1.889 ms | 1.714 ms | -9% |
| second sea draw, encoder union | 4.167 ms | 4.368 ms | +5% |
| second sea draw, fragment sum  | 3.661 ms | 4.135 ms | +13% |
| both, encoder union | 6.243 ms | 6.319 ms | +1.2% |

In the game one pass varies from frame to frame by more than that (first 1.16 to 2.44 ms,
second 3.72 to 5.22 ms over the 20 frames); the bench's runs are within 3% of their median
for the first draw and within 10% for the second. So the bench is the game's draw to about
6% a draw and 1% for the pair: **not DEV4's 4%**, and it is used here only for differences
of 15% and more, each then checked in the game. A burst of eight draws back to back
(`PSXRS_DIAG_DRAW_BURST=8`) does not tighten it: the passes overlap on the device and an
encoder's union grows to 4 to 10 ms while its fragment sum stays (2.32 and 4.35 ms).

### Step 2: where the two draws' time goes (bench, module swap, load 4 to 6)

The pixel module (`4673ed031828ee1b.spv`, 42,573 words: 4 loops, 245 guarded buffer loads
of which 109 have a constant index, 36 samples, one discard, `EarlyFragmentTests` declared)
edited as SPIR-V assembly (`pixedit.py` in the scratch folder), each variant through
`spirv-val`, 8 or 10 runs each. Encoder union, median, ms; "same" = the colour target's
digest equals the unedited module's:

| Module | second draw | first draw | texels |
|---|---:|---:|---|
| as translated (four runs of it) | 4.36 to 4.88 | 1.95 | |
| the body replaced by a constant colour | under 0.3 | under 0.3 | |
| every sample a constant | 3.63 | 1.64 | differ |
| the discard never taken | 4.38 | 1.95 | same |
| the implicit-lod samples at lod 0 | 4.50 | 2.03 | differ |
| every guard true (no bound at all) | 2.54 | 1.20 | same |
| the 109 constant-index guards true | 4.17 | 1.87 | same |
| the 136 computed-index guards true | 2.70 | 1.27 | same |
| guards kept, the value's select dropped | 2.38 | 1.14 | |
| guards kept, the index's select dropped | 4.39 | 1.96 | |
| the value's select as an AND with a mask | 4.40 | 1.91 | same |
| one `OpArrayLength` a buffer, at entry | 3.29 to 3.71 | 1.50 | same |
| that, and the mask | 4.32 | 1.92 | same |
| each load in a branch on its bound, 0 by phi | 4.50 | 1.87 | same |
| **the branch and the one length a buffer** | **2.95** | **1.36** | same |

What it says:

- **The draws are fragment-bound and the pixels are few.** With a constant colour the pass
  is under 0.3 ms, and the colour target then holds 373,385 and 50,868 non-zero bytes (4 a
  blended pixel): about 93,000 and 12,700 pixels pass the depth test, of 2.09 million. So
  the second draw costs about 45 ns a visible pixel; there is no full-screen cost to cut,
  and neither the discard nor lost early depth is the cost.
- **The guards of the buffer loads are 40% of it.** With no bound at all both draws take
  0.58 to 0.61 of their time and leave the same texels (no load of these draws is outside
  its buffer). The 36 samples are 16%.
- It is not the guard's arithmetic: which rewriting helps does not follow the instruction
  count (a mask in place of the select changes nothing, and undoes the gain of the one
  length). It is what Metal's compiler makes of the whole function. Two rewritings that
  keep the bound exactly (a load past the range reads 0 and touches nothing) measure
  faster: the length asked once a buffer at entry (-23%), and that with the load in a
  block entered only inside the range (**-32% and -30%**).

With a constant-colour module and the colour target read back
(`PSXRS_DIAG_DRAW_OUT`; the blend leaves 0.25, 0.375, 0.4375... for one, two, three layers)
the second draw covers 77,500 pixels with 138,500 blended fragments (1.69 layers a pixel,
up to 11) and the first 12,617 pixels with 15,882 fragments, from 14,474 triangles each. The
first draw's fragments cost 3.5 times the second's each (70 ns against 20 after step 3): its
triangles are about a pixel each, and a triangle is shaded in 2x2 blocks. So what is left
of these draws is the module's own work for each block the mesh touches: overdraw of 1.3 to
1.7 that the title asks for (blended, no depth write), and no lost early test.

### Step 3: one length a buffer and a branch on the bound (commit `a7f3082e`, kept)

`crates/shader/src/backend/spirv/draw_lengths.rs`: `OpArrayLength` once for each buffer the
program loads from or stores to, in the entry block; `buffer_word` loads in a block entered
only when the dword is inside the buffer and gives 0 by `OpPhi` outside it. Stores and
atomic updates keep `bounded` (the index selected, the store under the condition) with the
length asked at entry. Every module of every stage changes (the lighting dispatch's 272
guarded loads too: it was not the aim and is not held against the wave's scope, the emitter
is one). Tests: `crates/shader/tests/buffer_load_bounds.rs` (one length before any branch,
both loads compared with it; no select, each load in the block its compare branches to, the
phi's other value a zero), `tests/spirv.rs` fingerprint (same 193 words, another order).

Bench, the record's own modules translated by the new emitter (no swap): **2.92 and
1.35 ms** (were 4.37 and 1.95), colour digests equal to the base's
(`5059fecd621fb86c`, `86e2718fe25d178c`).

Game, image rebuilt, two walks. `dev5-2-bounds` was the first on the new modules (cold
module and pipeline cache): the harness ended `failed` on the known side fault (`game
capture unavailable: no retained game frame`, three times while modules compiled, and one
24 s window); its traces: render passes 15.74 and 15.74 ms, the device busy 30.88 and
30.88. `dev5-2-bounds-b`, warm, ended
`completed`, `"success": true`, no runtime faults. Device ms a frame, base (`dev5-0-base`)
and step (`dev5-2-bounds-b`), at 285 s and 345 s:

| Encoders | base | step 3 | passes a frame |
|---|---:|---:|---:|
| render passes | 19.18, 18.63 | **15.67, 15.15** | 140.0, 136.3 and 143.1, 140.2 |
| the lighting lane | 8.84, 8.71 | 7.69, 7.61 | 1 |
| one compute encoder of small dispatches | 4.54, 4.36 | 4.63, 4.49 | 1.1 |
| image copies | 3.60, 3.51 | 3.90, 3.82 | 108.3, 106.3 and 110.4, 108.9 |
| the other dispatch encoders | 2.03, 1.95 | 1.98, 1.97 | 10 |
| **the device busy** | **34.25, 33.25** | **30.72, 29.99** | |

The two sea passes, median of 22 frames of the 345 s trace: 4.12 and 2.21 ms before,
**2.67 and 1.28 ms** after (the bench said 2.92 and 1.35). The mean render pass is 108 to
110 us where it was 137. Pier windows 21 to 40: median 54.5 ms (54.0 to 63.1) against
59.55, but the base walk ran with the pass and draw diagnostics on and this one without,
so the frame time is compared in step 5's walk, which has them on.

Pictures: `016-pier.png` of both walks shows the same scene (mean difference 4.6 of 255 a
channel byte; two walks of the base code differ by 4.4 to 5.1 on the captures both have, the
bokeh and the sea move). `024-key_back.png` differs more (22.6) and is darker; the same
capture of six earlier walks of other waves' unchanged code differs from the base's by 11.9
to 42.6 (the torch sweeps and the camera's place depends on the frame rate), so it says
nothing either way.

### Step 4: a depth target a draw only tests against keeps its copy (commit `f7a0af20`, kept)

`attach.rs` counted every attached draw as a write of the target, so the copy of a depth
plane an earlier draw of the batch had made was never found again. A draw with no depth
write or clear and no stencil test or clear (`DrawRequest::unchanged_depth`) is no longer
counted. Tests (`render/tests/barriers.rs`, the second on the device, MoltenVK): the
predicate; two such draws share one copy and a depth write between gives a new one.

`dev5-3-depthcopy` (`completed`, success, no faults), at 285 s and 345 s:

| Encoders | step 3 | step 4 | a frame |
|---|---:|---:|---:|
| image copies | 3.90, 3.82 | **3.38, 3.32** | 110.4, 108.9 and **95.2, 94.0** |
| render passes | 15.67, 15.15 | 15.81, 15.56 | 143.1, 140.2 and 144.7, 142.8 |
| the lighting lane | 7.69, 7.61 | 7.75, 7.72 | |
| **the device busy** | 30.72, 29.99 | **30.30, 29.86** | |

Fifteen fewer whole-plane copies a frame, 0.5 ms of copy time; the render passes are the
same passes (within the two traces' spread), and the device is busy 0.1 to 0.4 ms less.
Pier windows: median 53.3 ms. `016-pier.png` differs from the base's by 4.3.

### Step 5: a draw that samples a shared copy of its depth continues the pass (commit `5d498c35`, kept)

`pass.rs`: the depth target a draw tests against and samples through a copy
(`depth_read::copied_depth`, the predicate `record_draw::prepare` already had) is not
sampled itself, so it is neither a layout change nor "a target the pass draws into that the
draw samples". A draw whose copy is new still ends the pass (`parts` is not empty); one that
uses an earlier draw's copy continues it. Test (`render/tests/barriers.rs`, on the device):
the second such draw records no barrier for its depth target (it is in the first's pass),
and after a depth write the third copies and begins a pass again.

`dev5-4-seapass` (`completed`, success, no faults), run with the base walk's diagnostics
(`PSXRS_DIAG_PASSES`, `PSXRS_DIAG_PASS_LIST`, `PSXRS_DIAG_DRAW_TRACE`, a module swap
folder), at 285 s and 345 s:

| Encoders | step 4 | step 5 | a frame |
|---|---:|---:|---:|
| render passes | 15.81, 15.56 | **14.26, 14.53** | 144.7, 142.8 and **126.4, 126.8** |
| image copies | 3.38, 3.32 | 3.25, 3.31 | 95.2, 94.0 and 92.7, 94.0 |
| the lighting lane | 7.75, 7.72 | 7.63, 7.61 | |
| **the device busy** | 30.30, 29.86 | **29.14, 29.45** | |

The pass list of the pier frame: the ten sea draws are one pass (4.13 ms in frame 30 of the
345 s trace, where the two heavy ones and the eight after them were 2.67 + 1.28 + about
0.9), and "a part copy" begins 33 passes where it began 47. Pier windows 21 to 40, with the
same diagnostics as the base walk: median **51.75 ms** (50.2 to 57.3) against 59.55.

Pictures: `016-pier.png` shows the same scene with the torch's glare at another phase (mean
difference 9.0); `019-before_walk.png` and `024-key_back.png` show the boat and the sea
with the torch on the other side of its sweep, as `acc-merge2b`'s (another wave's walk of
unchanged code) does. No artifact is seen in any of them, but **the walk's captures cannot
show two builds leave the same texels**: the scene moves with the frame rate. What does:
the bench digests for step 3, the device tests for steps 4 and 5.

## Where the wave ends

Device ms a frame at the pier, base against the last step (285 s, 345 s):

| | base `4de3b2d3` | `5d498c35` | |
|---|---:|---:|---:|
| render passes | 19.18, 18.63 | 14.26, 14.53 | -4.5 ms, -24% |
| the lighting lane | 8.84, 8.71 | 7.63, 7.61 | -1.2 ms |
| image copies | 3.60, 3.51 | 3.25, 3.31 | -0.3 ms |
| small dispatches (two rows) | 6.57, 6.31 | 6.30, 6.35 | |
| **the device busy** | **34.25, 33.25** | **29.14, 29.45** | **-4.5 ms, -13%** |
| pier frame, median (same diagnostics) | 59.55 | 51.75 | -13% |

The frame's device time is still 29 ms against the 16.7 ms budget. What the render passes
are now, from frame 30 of the last trace (135 passes, 15.2 ms):

- the sea pass, 4.1 ms: the module's own work for each 2x2 block the mesh touches
  (step 2). With no bound at all on its loads the bench says 13% less than step 3's form;
  the 36 samples are about 16%. Nothing else in it was found to be avoidable;
- four vertex-bound passes of 0.4 to 1.1 ms (3.3 ms, 2.3 of it vertex time): by their
  place in the pass list the shadow maps, 9 to 128 draws each (inferred, not matched draw
  by draw). Not looked into: whether that is geometry or a cost a draw;
- two fragment-bound passes of 0.7 and 0.5 ms; then the rest, under 0.4 ms each. In step
  3's frame 66 passes were under 30 us (1.15 ms together), so the fixed cost of a pass is
  about 17 us and merging more passes is worth little.

Leads this wave leaves, in order of size: the same Metal behaviour in the other guarded
forms the emitter writes (`bounded` for stores and atomic updates, `guest_word`,
`shared_word`: two selects each), which the lighting lane and the dispatches use and which
step 3 did not touch (the lane fell 1.2 ms from its loads alone); the shadow passes' vertex
time; the 93 image copies a frame (3.3 ms), most of them a padded target's part copied for
a texture a few rows shorter (`parts.rs`).
