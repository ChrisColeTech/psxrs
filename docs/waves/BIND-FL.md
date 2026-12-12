# BIND-FL: WP3, the binding thread's looks (two stages, one look per texture range a frame)

Worktree `/Users/chris/Projects/psxrs-bind`, branch `bind` from `macos` at `6f3b632c`, with
`origin/gameplay-60fps` merged first (step 0). Title CUSA00575 (inFAMOUS First Light), `lift`
backend on MoltenVK, M2 Ultra. Owned: the binding thread and its reads
(`crates/gpu/src/services/renderer/` `binds.rs`, `request_reads.rs`, `draw_looks.rs`,
`look_batch.rs`, `bound_texture.rs`, `pool*.rs`), the lent memory
(`platform/lent_memory.rs`), the macOS write tracker where the looks end
(`crates/build/src/cli/lift_run/single_process/access/track*.rs`,
`services/platform/page_guard*.rs`), their tests, docs/09 §6.2, this doc.

## Gate (docs/18, WP3)

"lower on-CPU work on the measured thread plus scene-matched frame benefit; correct
depth/stencil/aspect/format/layer behavior; resource lifetime bounded. If sampled overhead
does not reproduce in counters/microbenchmarks, do not optimize a sampling-skid artifact."

Each change is one commit, checked by one walk: pier windows 22 to 40 median, the target
thread's busy ms a frame (`sample <pid> 5` at the pier, and the renderer's own rows), the
capture sheet against the base's. Kept when the pier frame is shorter and the picture
unchanged; otherwise reverted with its numbers recorded here.

## How it is measured

As REC-FL: `scripts/play.py firstlight-walk` under the machine lock (scratch `bind/walk.sh`,
REC-FL's with this worktree), `sample` of the player for 5 s at harness time 300 s (the pier),
busy samples per thread (innermost frame not a blocking call) times the pier's median frame
(REC-FL's `busy.py`); the renderer's phase rows (`lift progress renderer:`) over the pier's
windows are the counters that must agree.

## Plan

0. **Merge `origin/gameplay-60fps`** (FLWIN-REF round 3: R7 kept, R5a/b/c reverted, the R12
   diagnostic), the four gates, one walk: the base.
1. **The binding thread in two pipelined stages, each on its own thread** (FLWIN-REF lever 3).
   Stage A (`gpu-looks`) makes a draw's first pass: its descriptor words and its batched
   write-watch look (`draw_looks::look_once`). Stage B (`gpu-binds`) makes the rest of its
   reads, checks, notes its live reads and queues it on the recorder. Draws pass both stages in
   the stream's order; a draw's answers and words travel with it from A to B. The queues are
   bounded; a drain (at dispatches, labels, sends, a submission's end) waits for both stages,
   so it keeps its meaning (FLWIN-BIND "B1 drains per submission"). Stage A keeps no state of
   B's: the stamps it looks since are those of its own last answers, and B takes an answer made
   since an older stamp when no page changed since it (an answer "unchanged since X" says
   nothing was written from X to the look, so it holds for any later stamp Y before the look).
2. **One look per texture range per frame while its pages stay armed** (FLWIN-REF lever 1).
   A texture range found unchanged with every page armed is not looked at again until a page
   in it is written (the guard's fault, an import, a device write or a mapping change, counted
   per block of pages) or the frame ends. Changes the look contract of docs/09 §6.2 (approved
   by the lead for this wave on the conditions in the brief: exact, a test that a CPU write
   between two draws of one frame is seen by the second, `PSXRS_WATCH_CHECK` 0 disagreements on
   the walk); §6.2 is updated with the new contract.
3. **Indirect draws executed on the device** (FLWIN-REF lever 2): only if step 0's walk shows
   the pier's command thread waiting on indirect-argument reads.

Files expected: `renderer/binds.rs`, `request_reads.rs`, `draw_looks.rs`, `look_batch.rs`,
`draw_words.rs`, `pool.rs`, a new stage-A module, `platform/lent_memory.rs`,
`measured/bind_drains.rs`, `phases.rs`; for step 2 `single_process/access/track*.rs`,
`page_guard*.rs`, `os/src/graphics_host/watch.rs` or `graphics_host.rs`; their tests.

## Steps

### Step 0: the merge and the base (walk `bind-0-base`)

`git merge origin/gameplay-60fps` (21 commits): one conflict, `platform/mod.rs`'s re-exports
(both kept: R12's `because_packet`, `macos`'s `LaneRan` and `WaveImages`). Merge commit
`c67dbb68`. Build/translator code did not change, so the image built once in this worktree
(`games/FirstLight`, from the merged binary) serves every walk.

Run `build/play/20261212-062614-bind-0-base`: it ends on the known `game capture
unavailable: no retained game frame`, pier timing valid. Load at 300 s: the player 328% of a
core, nothing else above 5%. Pier windows 22 to 40: median **49.4 ms** (48.5 to 50.1).

`sample` at 300 s, 5 s, 1,298 samples a thread (one sample 0.038 ms of a 49.4 ms frame):

| Thread | busy ms a frame | what |
|---|---:|---|
| command thread (`gpu-commands`, `submit_ahead`) | **33.4** | waits 16.0: the recorder's and binds' drains 6.6, sent batches 4.4, wave runs 1.0 |
| guest render thread (lifted, `guest_start`) | 31.6 | the game's own code (WP6) |
| binding thread (`gpu-binds`) | 22.7 | first pass `look_once` 8.0 (the batch 3.4: Ordered's checks 1.0, the tracker 1.7; descriptor words 2.2), recorder queueing 4.2 |
| lift-run | 18.5 | |
| recorder (`gpu-commands`, the second) | 16.9 | |
| `gpu-submit` | 8.8 | |

Renderer rows over windows 22 to 40 (ms a frame, median of windows): 1,429 draws; programs
5.40, reads 12.48, binds 5.48, hand-offs 1.35, bind-waits 2.24 (12 drains a frame: 3.3 at
dispatches with 438 draws each, 5.4 at labels, 2.2 at DMA writes), textures 6.49, batch-waits
9.36 (24 batches). Tracker: 31.7 M looks, 0.47 M pages found written, 41 k write faults.

**What the merge brought: the command thread's 14.7 ms of packet names.** Of the command
thread's 33.4 ms, `formats::pm4::opcode_name` is 14.7 ms inclusive (`memchr` 9.3 of it): R12's
diagnostic (`executor/pair.rs`, merged in `c72418ce`) names every packet by scanning the
opcode table's text, before `because_packet` checks `PSXRS_DIAG_RETIRES`. REC-FL's base had
the command thread at 17.9 ms busy; this is that plus the lookup. The command thread is the
frame's thread, so this is fixed first, in its own commit (step 0b), before the binding thread's
changes.

**Item 3 (indirect draws on the device): not the pier's.** In the sample the command thread
has one sample in `Executor::indirect_draw` and 8 (0.3 ms a frame) of its 1.0 ms of host-read
waits come from reads through `os::GuestAccess::read`; nothing at the pier waits on
indirect-argument reads. It is a cutscene item (FLWIN-REF R12) and is not built here.

**Merge gates** (on the merge commit alone, in a separate worktree): fmt, clippy
`-D warnings`, workspace tests with `PSXRS_SPIRV_VAL` (7,929 passed, 0 failed, 41 ignored),
the style test: all passed.

### Step 0b: R12's packet names off the command thread (`80c26a8a`): kept

Walk `bind-0b-r12` (run `20261212-064017-bind-0b-r12`): pier median **48.5 ms** (48.1 to
48.9), against 49.4. Busy ms a frame (`sample` at 300 s): command thread 33.4 → **18.3**
(`opcode_name` gone), recorder 16.9 → 17.8, binding thread 22.7 → **28.6**, guest render 31.6
→ 27.8, lift-run 18.5 → 16.5. Renderer rows: bind-waits 2.24 → **12.04** ms a frame (11.7
drains), batch-waits 9.21, reads 12.58, binds 5.02, hand-offs 2.16. The capture sheet's pier
frames match the base (the earlier frames differ only in when the scenes were reached). The
command thread no longer sets the frame: it now waits on the binding thread, which is the
frame's thread, as REC-FL found. Kept: the pier is shorter and the picture the same.

### Step 1: the binding thread in two pipelined stages (`f4998610`): kept

Walk `bind-1-staged` (run `20261212-064933-bind-1-staged`): pier median **45.9 ms** (45.4 to
46.1), against 48.5 after step 0b. Busy ms a frame: `gpu-looks` (stage A: the first pass,
the batched looks) **16.2**, `gpu-binds` (stage B: reads, binds, the recorder hand-off)
**22.9** (28.6 as one thread), command thread 20.5, recorder 20.4, guest render 28.7, lift-run
19.5. Renderer rows: looks 11.47 (now on stage A), reads 8.96 (12.58), binds 4.64, hand-offs
1.00, bind-waits **7.00** (12.04), batch-waits 11.32, programs 7.00, textures 7.92. Watch check
line: 0 disagreements. The capture sheet's pier frames match (the later frames differ in where
the walk's camera was, as between any two walks). Kept.

### Step 2: one look per texture range a frame while its pages stay armed (`fa46f612`): reverted

Built: the page guard counts, per 64-page block, every disarm (a write's fault, an import,
a mapping or protection change) and every device write the renderer reports.
`GuestAccess::armed_writes(range)` gives the sum, with the layout, only when every page of
the range is armed. It is asked through `Ordered`, as a look is. The looking stage kept a
texture look's answer when that value was the same before and after the look. A later use of
the range in the same frame (between presents) took a derived answer with no look while the
value still held. Tests: a CPU write between two draws of one frame is seen by the second,
covered with real faults (`page_guard`), against the tracker, and at the looking stage.
docs/09 §6.2 carried the new contract.

Walk `bind-2-frame` (run `20261212-065917-bind-2-frame`): pier median **45.9 ms** (45.5 to
46.3), the same as step 1. 23.1 M texture uses took a kept answer (4.4 M answers kept, about 5
uses each). Even so, `gpu-looks` stayed at 16.3 ms busy (16.2). Each use now asks
`Ordered::before` and the guard's armed bits in place of the tracker's look, and on the Mac the
tracker's look was small (1.6 ms a frame). Rows: looks 11.81, reads 9.12, bind-waits 7.45,
batch-waits 11.22. Watch check: 0 disagreements. Reverted (`7e8b002f`): the pier was not
shorter. docs/09 §6.2 is back to its old contract.

**Why neither stage's work sets the pier now.** At 45.9 ms no thread is near full: guest
render 25 to 29 ms, `gpu-binds` 23, the command thread and the recorder 20 each, `gpu-looks`
16. GPU time in submitted batches is about 28 ms a frame (`batch times`, windows 22 to 40:
28.3 at the base, 27.9 at step 1). The frame is the chain of waits between them, not one
thread's work. Per frame, the command thread waits 11.2 ms for sent batches over 24 batches
and 7.0 ms for the binding threads over 12 drains.

### Step 3: indirect draws on the device: not built

This is a cutscene item, not the pier's (see step 0).

## Final (`7e8b002f`: the code of step 1)

Gates on the final tree: fmt, clippy `-D warnings`, workspace tests with `PSXRS_SPIRV_VAL`
(7,936 passed, 0 failed, 41 ignored), the style test: all passed.

| | base (`bind-0-base`) | final (`bind-final`) |
|---|---:|---:|
| pier ms (windows 22 to 40, median) | 49.4 | **45.7** (44.9 to 46.1); repeat `bind-final-b` 45.9 |
| command thread busy ms a frame | 33.4 | 20.5 |
| binding thread(s) busy | 22.7 | `gpu-binds` 23.9, `gpu-looks` 15.3 |
| recorder busy | 16.9 | 20.0 |
| guest render busy | 31.6 | 25.9 |
| lift-run busy | 18.5 | 18.5 |
| GPU ms of batches a frame | 28.3 | 27.8 |
| bind-waits / batch-waits ms a frame | 2.24 / 9.36 | 7.25 / 11.23 |

Watch check on the final walk: 0 disagreements (textures, streams, buffers). The capture
sheets match the base. Walk `bind-final` ended "failed" on one thing: `lift guest halted
(exit 1)` at the quit, after all 49 steps (`closed: quit, exit code 0`). The same line is in
`psxrs/build/play/20261211-103905-g9-walk` from before this wave. The repeat
`bind-final-b` completed with no fault, so it is an intermittent at the quit, not this
wave's.

**Slip: shared target directory.** Release builds in a second worktree (`psxrs-bind-gate`,
which used the same target dir) and in this one share cargo fingerprints. A file edited
before a build in the other tree is not rebuilt. Before the `bind-2-frame` build, cargo
reported the binary fresh, and it held step 1's code. It was caught by checking the binary's
strings and fixed by touching the changed files. Every walked binary was checked this way.
