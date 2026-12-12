# DEV3-FL: the device's work a frame at First Light's pier

Base: `dev3` at 8f471196 (= `macos`). Machine: M2 Ultra, MoltenVK, lift backend. Worktree
`/Users/chris/Projects/psxrs-dev`. Goal: the pier at about 60 fps (16.7 ms a frame); it is at
61 to 67 ms, and the device alone was last measured busy 48.9 ms a frame, so the device's time
must fall several-fold before the frame can.

The order, as given: committed source changes, one commit a step, each with a test, each
showing a measured drop in device time a frame (Metal System Trace) and no rise in the pier's
median by the scripted walk; a step that shows none is reverted. The picture is not changed
(compared with `psxrs-fps/build/play/20261211-161541-acc2-fps2`). No stubs, no skipped draws
or dispatches, no lower resolution or precision.

## How it is measured

`scripts/play.py firstlight-walk` (660 s) under the machine lock; at harness time 345 s
`xcrun xctrace record --template 'Metal System Trace' --attach <pid> --time-limit 4s`, the
`metal-gpu-intervals` table exported and summed by channel and by encoder label for the
player's process (scratch `walk.sh` and `gpu.py`, not in the tree). Frames in the trace are
its span divided by the pier's median frame time in the windows around it (windows 32 to
36). Pier median: windows 21 to 40 of `lift progress graphics:`. Each run's
`build/s1fl/<label>/load.txt` has `uptime` and the top CPU users at the start and at 345 s.

## What the earlier trace says, read again by encoder label

FPS2-FL's trace (`f2-0-base`, taken with `PSXRS_DIAG_DISPATCH_TIMES=1`, so every dispatch was
submitted alone) was summed there by channel only. By label, a frame (19.5 frames):

| Channel | Encoder label | ms a frame | a frame | mean |
|---|---|---:|---:|---:|
| Compute  | `vkCmdDispatch` compute encoder                         | 15.01 | 345 | 43.5 us |
| Fragment | `vkCmdBeginRendering` render encoder                    | 13.44 | 128 | 104.8 us |
| Compute  | `vkCmdFillBuffer` & `vkCmdDispatch` (the lighting lane) |  9.76 |   1 | 9.5 ms |
| Vertex   | `vkCmdBeginRendering` render encoder                    |  7.75 | 128 | 60.5 us |
| Compute  | `vkCmdCopyImage` blit encoder                           |  3.76 | 100 | 37.4 us |
| Compute  | `Record GPU Counter Sample` blit encoder                |  3.50 | 778 | 4.5 us |
| Compute  | `vkCmdCopyBuffer` blit encoder                          |  0.90 | 126 | 7.1 us |

So the 1,357 compute-channel intervals a frame were not 3.4 copies around each dispatch:
778 of them are the two timestamps every command buffer is recorded between
(`resources/timestamps.rs`; 391 command buffers a frame in that serial regime), and the
buffer copies are 126 a frame costing 0.9 ms. That regime is not play's, so the base trace
below, with dispatches left in their runs, is what the plan is made from.

## Base trace

Run `build/play/20261211-170044-dev3-0-base` (base binary 8f471196; with
`PSXRS_DIAG_PASSES=1`, `PSXRS_DIAG_SHADER_SPIRV` and `PSXRS_DIAG_COMPUTE_DUMP`, which count
and dump and wait for nothing). Load average 4.1 at the start, 3.3 at 345 s (the player
235% of a core, WindowServer 32%; `duetexpertd` 99% at the start). Pier windows 21 to 40:
median **61.55 ms** (61.1 to 70.4; the last three windows 67 ms, the level the brief names).
Trace: 4.56 s, 73.6 frames at 62 ms.

| Channel | Encoder label | ms a frame | intervals a frame | mean |
|---|---|---:|---:|---:|
| Fragment | `vkCmdBeginRendering` render encoder                    | 11.65 | 133.5 | 87 us |
| Compute  | `vkCmdFillBuffer` & `vkCmdDispatch` (the lighting lane) |  9.12 |   1.7 | 5.2 ms |
| Vertex   | `vkCmdBeginRendering` render encoder                    |  6.67 | 133.4 | 50 us |
| Compute  | `vkCmdDispatch` compute encoder (one-group dispatches)  |  5.49 |  15.6 | 353 us |
| Compute  | `vkCmdCopyImage` blit encoder                           |  3.40 | 103.0 | 33 us |
| Compute  | `Record GPU Counter Sample` blit encoder                |  0.40 |  86.2 | 4.7 us |
| Compute  | `vkCmdCopyBuffer` blit encoder                          |  0.11 |  12.7 | 8.7 us |
| | Compute channel, all                                           | 19.45 | 234 | |
| | **Union of all intervals (the device busy)**                   | **33.4** | | |

The device is busy 33.4 ms of the 62 ms frame, not 48.9: the earlier figure was taken with
every dispatch submitted alone (391 command buffers a frame; 53 here). The lighting lane
is one dispatch a frame; the trace shows it as 1.7 intervals because another channel's work
cuts it. An interval is a stretch of the channel's execution and may hold several encoders
(the labels joined by `&` show it), so the 15.6 dispatch intervals a frame are about 390
dispatches and the copies between them: 14 us a dispatch.

Render passes (`PSXRS_DIAG_PASSES`, the whole run): of the passes begun, 50% for other
attachments, 31% for a part copy, 17% at a batch's start, 2% for a layout change; 8.7 draws
continue a pass for each one begun. In the earlier trace the passes' time is in few of them:
the median pass is 14 us of fragment time and 11 us of vertex time, and the costliest tenth
(13 passes a frame) hold 80% of the fragment time and 70% of the vertex time (the four
longest 3.7, 2.2, 1.9 and 1.1 ms). So candidate (c), loading and storing attachments at
each pass, is not where the fragment time is: it is in the shaders of a few full-screen
passes.

### The base trace by encoder, with unions (the second agent's reading)

WP4 asks for GPU unions, not summed vertex and fragment durations. The same export, grouped
by `encoder-id`, each encoder's intervals on all channels united, frames cut at the lighting
dispatch (70 whole frames; scratch `enc.py`):

| Encoders | ms a frame | a frame | mean |
|---|---:|---:|---:|
| render passes                                   | 18.78 | 137.0 | 137 us |
| the lighting lane                               |  9.21 |   1.0 | 9.2 ms |
| one compute encoder of small dispatches         |  4.24 |   1.0 | 4.1 ms |
| image copies                                    |  3.51 | 105.8 | 33 us |
| the other dispatch encoders                     |  2.32 |  16.8 | 138 us |
| timestamps                                      |  0.42 |  88.6 | 4.7 us |
| **the device busy (union of everything)**       | **34.1** | | |

Two corrections to the reading above. The "one-group dispatches" are not spread evenly: one
compute encoder a frame runs 4.2 to 4.3 ms without a break (the frame's long run of
`[1, 1, 1]` dispatches, about 300 of them at 14 us), and sixteen more hold the rest. And the
render time is in very few passes: in a frame, pass 29 after the lighting dispatch is
5.5 ms (5.0 of it fragment), pass 28 is 1.9 ms, passes 10 and 12 are 1.0 and 0.6 ms, and
four passes after the long dispatch run are 0.5 to 1.1 ms each and vertex-bound (0.5 to
0.9 ms of vertex time: the shadow maps by their shape). The five passes over 1 ms are 9.8 ms
a frame (52% of the render time), the 30 over 0.1 ms are 15.2 ms (81%); the other 107
passes share 3.6 ms, so loading and storing attachments at pass boundaries cannot be worth
more than that.

### The frame's passes, named

`PSXRS_DIAG_PASS_LIST=<seconds>:<draws>` (added in this wave, `render/pass_causes.rs`)
prints each pass begun with its cause, area, targets, part copies and its first draw's
module sizes. At the pier (run `dev3-4-exit-diag`, 3,500 draws from 330 s after the first)
the list repeats every 142 passes and 1,430 draws. In the order of the frame, set against
the trace's encoders:

| Passes | What | Trace |
|---|---|---|
| 3 at 1024x1024, 333 draws, depth only | a shadow map | under 0.35 ms each |
| 4 at 1920x1088, 5 or 6 colours and depth, 277 draws | the G-buffer (vertex modules of 37,000 words) | 0.5 to 1.1 ms each, vertex 0.5 to 0.9 |
| 25, one draw each, 5 colours and depth, 1 to 4 part copies each | decals: each samples the targets it draws into and the depth it tests | 13 to 60 us each, and 62 of the frame's copies |
| 3 at 2048x2048, 332 draws, depth only | a shadow map | |
| the lighting dispatch | | 9.2 ms |
| 13 draws and 33 draws at 1920x1088, pixel modules of 29,921 and 26,005 words | | 0.8 to 1.0 and 0.5 to 0.6 ms |
| **2 single draws, pixel module of 42,648 words** (171 KiB, four loops), a part copy each | lit in the pixel program (the pier's sea, by its place in the frame) | **1.9 to 2.4 ms and 4.9 to 5.5 ms, nine tenths of it fragment** |
| 8 more single draws of the 42,661-word module, a part copy each | | 0.1 to 0.4 ms each, vertex (modules of 34,807 words) |
| about 60 small single-draw passes at 1024x576 down to 128x64, a part copy each | the post-processing chain | 10 to 50 us each |

(The trace's encoders are put against the list by their order and by the runs of copies
between them; the device runs a pass's vertex stage ahead of its fragment stage, so the
match is to a pass or two.) So the fragment time is three translated pixel programs of
26,000 to 43,000 words, two draws of the largest a fifth of the device's frame; the vertex
time is the G-buffer's vertex modules; and a pass's own load and store costs little here (a pass
of one small draw is 13 us). The render time is the translation's, like the lighting
dispatch's: those modules are the same if-converted code with loops.

The lighting lane's hand edit above ("every loop left as soon as its condition is known to
fail") was `if (!again) break;` placed where each loop's condition is computed, in a kernel
run over zero-filled inputs: an upper bound for blank inputs (WP4's falsifier names exactly
that), not what the rule of step B can prove or what live inputs give.

### The lighting lane, measured alone

`PSXRS_DIAG_SHADER_SPIRV` wrote the module (`8cc2fa90ee379e66-lane.spv`, 234 KiB; program
`a2fcc356`, groups of 16x16, 120x68 of them: the tiled deferred lighting, sixteen textures
read, two written). Translated to Metal source with `spirv-cross` and run by a scratch
Metal program (`bench.swift`: the kernel over 120x68 groups, zero-filled buffers, so no
light is found and every loop's condition fails at once; safe math as MoltenVK compiles
it; run beside the game, so the times are high and compare only with each other):

| Kernel | median ms |
|---|---:|
| as translated (17 group barriers, 8 loops)                              | 7.4 to 8.6 |
| barriers' memory flags `mem_threadgroup` only                           | 7.0 |
| the 14 barriers the translator adds removed, the program's 3 kept       | 6.4 |
| every loop left as soon as its condition is known to fail               | 4.9 to 5.6 |
| both                                                                    | 4.7 to 5.0 |
| fast math instead of safe math (as translated / both)                   | 7.8 to 8.1 / 4.7 |
| a kernel that only reads depth and writes the two targets               | 0.03 |

So with no light at all the dispatch costs most of its 9 ms: a loop's body runs once,
predicated off, in every thread before its condition is tested (the translator turns
branches into predicates, and the emitter tests a loop's condition at the body's end), and
each barrier the translator adds for the lockstep rule saves and restores a large live
state. Fast math is worth 5%, so the rounding mode is not the cost and stays as it is.

## Plan, largest first

1. **The lighting lane, 9.1 ms** (and every translated module with a loop): leave a loop
   when its condition is known to fail instead of running the body predicated off
   (`crates/shader/src/backend/spirv/loops.rs`), where the module proves nothing of the
   rest of the body is used. Then the barriers the lockstep rule adds between accesses that
   cannot meet (`translate/shared.rs`).
2. **Fragment, 11.7 ms**: the few full-screen passes; their modules are the same
   translation (the largest pixel modules have loops too), so step 1's change is measured
   on them first, then their own Metal source is read.
3. **One-group dispatches, 5.5 ms**: 14 us a dispatch on the device. Candidate (a),
   recording a stretch's copies together so the compute encoder is not ended between
   dispatches (`platform/wave_lane_group.rs`), written and tested with the base walk in
   flight; measured by one walk, kept only if the 5.5 ms falls.
4. **Image copies, 3.4 ms**: 103 a frame, 41 of them a draw's part copy.
5. Vertex, 6.7 ms: after the above.

## Steps

(per step: hypothesis, files, test, device ms a frame and pier median before and after,
machine load)

### Step A: lane dispatches recorded together (candidate (a))

Hypothesis: each lane dispatch with a copied range ends the compute encoder for its blit
copies, so ~390 one-group dispatches a frame cost an encoder each; recording a stretch's
copies in, its dispatches, then its copies back keeps one compute encoder open.

Files: `crates/gpu/src/services/platform/wave_lane_group.rs` (new: `Reach`, `Waiting`,
`LaneGroup::joins/push/record`), `wave_stream_slots.rs` (new, moved from `wave_stream.rs`),
`wave_stream.rs`, `wave_lane.rs`, `wave_lane_record.rs`, `wave_lane_copies.rs`,
`wave_run.rs`. A dispatch waits only when it has no image; it does not join a group one of
whose stored ranges meets one of its own where either side is copied (the copy back must
come first). `PSXRS_DIAG_LANE_UNGROUPED=1` records each alone.

Tests: `platform/tests/lane_group.rs` (8, the joining rule, passed), and the device test
`platform/tests/lane_group_device.rs` (three dispatches, the second reads the first's
store through a copy: results 4x/5x/4x, recorded as groups of 1 and 2).

**Reverted, not committed; the hypothesis is false.** The device test could not be made to
copy a range on this device: a range at any dword is bound in place (`in_place`,
`wave_lane_places.rs`: aligned down, the bytes before told to the module), and a range
off a dword is refused before it. The base trace says the same of the game: 12.7 buffer
copy intervals a frame (0.11 ms) and 15.6 dispatch intervals a frame of 353 us each, about
25 dispatches an interval, so the ~390 dispatches already run in a few compute encoders
and the 5.5 ms is the dispatches' own work (14 us each). Grouping could remove at most the
12.7 encoder changes. No walk was spent on it. The work is kept outside the tree
(scratch `dev3/grouping/`, `grouping.diff`).

### Step B: a thread leaves a loop where its lane bit is clear (candidate (b))

**Disproved in both forms and reverted; none of the files named here is in the tree** (see
the two measurements below).

Hypothesis (from the lighting lane measured alone, above): a loop's body runs whole in
every thread on the turn its condition fails, all selects keeping what they had; the
lighting module has eight loops, and leaving at the test took 7.4-8.6 ms to 4.9-5.6 ms in
the hand-edited Metal source.

Files: `crates/shader/src/passes/loop_exit.rs` (the analysis: the lane bit, the split, the
values kept), `loop_exit_proof.rs` (what a clear bit proves), `loop_exit_uses.rs` (what is
read after the loop), `backend/spirv/loop_exits.rs` and `loops.rs` (a conditional branch
to the merge block after the body's first values, phis there), `backend/mod.rs` (a module
whose emission meets a value a leaving thread never made is emitted again without exits),
`passes/mod.rs`, `lib.rs`. The rule is in `loop_exit.rs`'s header: every effect of the body
under the bit, the condition needing it, cross-lane reads counting only lanes under it,
and each value read after the loop a select or lane bit whose value is known at the test.

Tests: `passes/tests/loop_exit.rs` (7, the rule on hand-written programs),
`crates/shader/tests/loop_exits.rs` (3, the module: a `while` loop gets the branch and a
phi, in a vertex module and in a lane module, a `do` loop does not; all through
`spirv-val`), `crates/gpu/tests/lane_loop_exit.rs` (the device: `WHILE_SUM`'s 128 threads
go round 0 to 7 times and store GCN's sums, the same as the wave model's), the shader suite,
and the lane census over the dumped compute programs (`cdump`, 71 programs: 69 lane
modules, all through `spirv-val`; its last assertion, lane count equal to checked count,
fails at 69 against 61 on these dumps with or without the step, since the lane path takes
programs the checked path refuses).

What the step does to the pier's modules (`PSXRS_DIAG_SHADER_SPIRV`, counted in the dumped
SPIR-V by conditional branches to a loop's merge block): 186 early exits in 289 loops of
129 modules, none at the base. The lighting module (`8cc2fa90ee379e66-lane.spv`) gets
three in its eight loops, and those are its two smallest loops (about 150 instructions
each) and one whose exit sits nine tenths of the way down its body; its four large loops
(780 to 1,290 instructions) get none.

**The first form, measured: no reduction.** Two walks of the uncommitted tree as the first
agent left it (the module store's folder is named by the translator's version,
`crates/gpu/build.rs`, so a changed translator reads none of the old modules: the runs' own
`module store ...: N modules read` line and the dumped modules' exits show it). Device ms
a frame by encoder, each encoder's channels united, frames cut at the lighting dispatch:

| | base `dev3-0-base` | `dev3-3-exit` at 345 s | `dev3-4-exit-diag` at 285 s | at 345 s |
|---|---:|---:|---:|---:|
| pier level at the trace (window medians) | 62 ms | 68 ms | 62 ms | 62 ms |
| render passes        | 18.78 | 23.90 | 19.76 | 19.81 |
| the lighting lane    |  9.21 | 11.69 |  9.45 |  9.46 |
| the long dispatch run|  4.24 |  5.48 |  4.37 |  4.47 |
| image copies (mean)  |  3.51 (33.1 us) | 4.17 (38.4 us) | 3.58 (33.5 us) | 3.61 (33.8 us) |
| the device busy      | 34.1  | 42.8  | 35.6  | 35.7  |
| pier median, windows 21 to 40 | 61.55 | 67.6 | 62.45 | |

Load: `dev3-3-exit` 3.0 at the start and 4.1 at 345 s, the player 220% of a core and a
Chrome helper 62%; `dev3-4-exit-diag` 3.7, 4.6 and 5.2. At equal level (the 62 ms one, the
copies' mean the same to 2%) the lighting dispatch is 9.45 ms against 9.21 and the render
passes 19.8 against 18.8: nothing fell. The step in that form fails WP4's gate, and is the
falsifier's second half exactly: the blank-input kernel improved, the live dispatch did not.

**What the pier's two levels are.** `dev3-3-exit`'s trace fell in the 68 ms level, and in
it every encoder is 16 to 29% longer than at 62 ms, the image copies (plain copies the
step cannot touch) and the two-timestamp blits included. So the level is the device's own
speed (another process's use of the one GPU, or its clock), not the game's work: a trace is
compared only with one at the same level, and `walk2.sh` now takes two a run (285 s and
345 s) and prints the copies' mean beside the rest to show which level each was at.

**Why the large loops got no exit** (`PSXRS_DIAG_LOOP_EXITS=1`, added: each bit tried for
each loop, with the exit or the refusal). All 114 refusals at the pier were one: a value of
the rest of the body is read after the loop and no select keeps it (a table word, a buffer
or its word, a minimum, the bit `left this turn`). And the rule took the latest bit the
condition needs, so an exit that was found could sit at the body's end.

**The second form** (the one judged below): a thread leaves at the *earliest* bit the
condition needs (the header's own last: it is clear only in a thread that came to the loop
off); a value read after the loop that nothing keeps is made where the thread leaves, once,
from what it reads (`passes/loop_exit_made.rs`: its operands are made there too or are what
the proof says the thread holds; an effect's result, a value of a loop inside, and a
cross-lane value cannot be, and keep the body whole); the module gets
`if (!on) { those values; break; }`, and the loop's merge block the phis. A resource read
after the loop is no SPIR-V value, so what it is made from is kept instead. An exit must
leave out at least `LOOP_EXIT_LEAVES_OUT` live values and more than the thread makes. When
an exit's emission meets a read the analysis did not foresee, each loop's exit is tried
alone and only the failing loops run whole (`backend/mod.rs`; before, the whole module lost
its exits). Census: 67 exits in the 68 loops of the 37 dumped lane modules with loops, all
through `spirv-val`. Tests added for it: a lane module's `while` loop (`WHILE_SUM`) with the
exit and a phi, the device test above passing with it, a `do` loop left only at its
header's bit, and a buffer named in the body and read after the loop (`WHILE_LOAD`, written
after the fix below and not run before the revert). A first walk of it (`dev3-5-exit2`,
`dev3-7-exit2`, both stopped by the agent) showed the large modules without exits: a
resource (a buffer, image or sampler value) has its id from its declaration, and leaving
forgot it; `Left` was made to carry the declared ids. `dev3-6-diag` was the short run that
named the failing values.

**The second form, measured: no reduction. Step B is reverted and not committed.** Walk
`build/play/20261211-184334-dev3-8-exit2` (`build/s1fl/dev3-8-exit2/`), binary built 18:42
with the fix; the dumped modules have 254 early exits in 289 loops of 129 modules (186
before), the lighting module among them with exits in seven of its eight loops, no loop
`emitted whole`. Both traces fell in the slow level (pier windows 68 to 70 ms after eight
at 62.5 to 64.8; median of windows 21 to 40 68.7), so the encoders are read against the
image copies, which the step cannot touch:

| | base | `dev3-4` first form, 345 s | `dev3-8` second form, 285 s | 345 s |
|---|---:|---:|---:|---:|
| image copy, mean | 33.1 us | 33.8 us | 36.0 us | 37.9 us |
| the lighting lane | 9.21 | 9.46 | 10.51 | 11.29 |
| render passes | 18.78 | 19.81 | 21.43 | 23.00 |
| the long dispatch run | 4.24 | 4.47 | 5.33 | 5.67 |
| the device busy | 34.1 | 35.7 | 39.4 | 42.5 |
| lighting lane over one copy's mean | 278 | 280 | 292 | 298 |
| render passes over one copy's mean | 567 | 586 | 595 | 607 |

Load: 10.3 at the start (the release build and the shader suite had just ended), 3.8 at
285 s with the player at 228% of a core and nothing else above 6%. The harness ended
`failed` at its usual place (the known runtime faults after the pier). The pier capture
`016-pier` differs from the base's by a mean of 7.0 a channel with 0.8% of samples over 48
(5.5 to 5.7 between two runs of one binary): no artifact was seen, and none was looked for
further once the time was known.

With exits in nearly every loop the lighting dispatch is no shorter in the running game,
by its own time and by its time against the copies beside it; the render passes, whose
large pixel modules got their exits too, likewise. That is the falsifier as written: fewer
instructions for a thread that has left did not reduce device time, and only the
blank-input record improved. The reason, as far as the code says it (not measured): on the
lane path a thread is one lane, and the loop's own condition already ends that thread's
loop when its bit clears, so an early exit saves at most the rest of one last turn, and in
the blank-input record every thread's loop had no turns at all, so the saving there was the
whole first body. The hand edit of the Metal source that took 7.4-8.6 ms to 4.9-5.6 ms was
measured on that record and was an upper bound for blank inputs, not for the game's.

The work is kept outside the tree for whoever wants the analysis for another use (scratch
`dev3/stepB-disproved/`: `tracked.diff` and `untracked.tar`, which a reboot may clear).

### Kept: the pass listing

`PSXRS_DIAG_PASS_LIST=<seconds>:<draws>` (`platform/render/pass_causes.rs`, called from
`render/record.rs`) prints each pass begun with its cause, area, targets, part copies and
its first draw's module sizes, which is what "The frame's passes, named" above was made
from. It is a diagnostic and changes no draw; test: the setting's parsing
(`a_pass_list_setting_is_a_wait_in_seconds_and_a_count_of_draws`). It is the one source
change this wave commits.

## Where WP4 stands

Nothing in this wave reduced device time; the frame is 34.1 ms of device work at the 62 ms
level against a budget of 16.7. Two candidates are disproved (A: grouping lane dispatches;
B: loop early exits, in two forms). What is left, by size, each still to be profiled before
anything is built for it:

1. **Render passes, 18.8 ms.** Five passes are 9.8 ms of it: two single draws of the
   42,648-word pixel module (1.9 to 2.4 and 4.9 to 5.5 ms), the 26,412-word module's six
   draws, and the 29,921 and 26,005-word modules. Their loops now are known not to be the
   cost. Not yet known: what in those fragments is (texture samples through the bounds
   checks, the guarded buffer reads, or plain arithmetic), which needs the Metal source of
   one of them timed with parts removed against the game's own inputs, not blank ones.
2. **The lighting lane, 9.2 ms.** The same question for one dispatch; the bench of it must
   be fed the game's buffers before any change is judged on it (the blank-input bench
   misled twice).
3. **The long run of one-group dispatches, 4.2 ms**: about 300 dispatches at 14 us each in
   one encoder; no new evidence in this wave.
4. **Image copies, 3.5 ms**: 103 to 107 a frame at 33 us; about 40 are a draw's part copy,
   25 of them for single-draw decal passes.
5. The barriers of the lockstep rule: at most about 1 ms of the lighting lane by the
   blank-input bench, so unproven too.

## Slips (the second agent's)

- `cargo check` was run once outside the machine lock while the walk `dev3-4-exit-diag`
  was in flight, after its traces were taken.
- Two walks of the agent's own were stopped by it part way (`dev3-5-exit2`,
  `dev3-7-exit2`: a fault in the emission seen in the first minutes; processes killed by
  PID and the agent's own lock removed).
- The first trace of step B (`dev3-3-exit`) was taken in the slow level and first read as
  a regression; two traces a run and the copies' mean are the answer to that.
- The second form's deciding walk was also in the slow level and was started at load 10;
  it is judged by ratios to the image copies, not by absolute time. A walk at the 62 ms
  level was not repeated, since the ratios agree with the first form's equal-level result.
- The wave ends with no step that meets the gate and with the device frame at twice its
  budget; the agent's context was nearly spent on step B's second form.
