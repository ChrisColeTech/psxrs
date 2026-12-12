# W-FLWIN binding thread (R3): a draw's reads off the command thread

Worktree `D:\Projects\psxrs-flbind`, branch `wave-flbind` from `gameplay-60fps` at `b94f067b`.
Title CUSA00575, `lift` backend, build `games\FirstLight` (relinked, never rebuilt). Bus 04 for
timing A/Bs (interleaved A, B, A, B against a base on the same tree), bus 02 for picture runs
only. Owned: `crates/gpu` (renderer, executor, platform/render) and its tests, this doc. Ledger
row W-FLWIN; the study and the round that measured R1, R2 and R4 is `FLWIN-REF.md`, the draw
round `FLWIN-DRAW.md`.

## Why

At the heavy pier (2,200 to 2,800 draws a frame) the frame is the command thread's own work per
draw: 15.3 µs × about 2,600 draws ≈ 40 ms of a 57 ms median (17 fps). Compute waits are under
1 % there, and barrier, label and dispatch-ordering changes (R1, R2, R4) measured neutral. Of the
15.3 µs, about 11 are the request's reads phase (the batched write-watch look, indices, streams,
bindings, pool takes) and about 4 the programs phase (FLWIN-DRAW). R3 moves the reads phase to
a second thread so that the command thread only parses, loads programs and hands off.

## Diagnosis first: the cutscene's compute waits (`PSXRS_DIAG_RETIRES=1`)

Run `flbind-diag` (merged-tree host, `firstlight-play` 240 s, bus 04, load 12 to 20 %). Its
cutscene ran at 24.2 fps (median 37.7 ms) and its pier reached the light state (1,065 draws a
frame, 41.9 fps). The `wave settles` timer, per 10 s line over the cutscene's shots (90 to
170 s): 1,101 to 2,342 ms, 431 to 624 retirements a line, 2.5 to 4.5 ms each: the device's
time for the runs a retirement waits for, not CPU work.

What each retirement waited for, 66 to 171 s (the cause counters' differences, 5,000
retirements):

| Cause (who asked: what in the runs reached it) | Count | Share |
|---|---|---|
| host read: a run stores there | 1,930 | 39 % |
| host read: a queued label or copy writes there | 1,749 | 35 % |
| label landing: a run stores there | 802 | 16 % |
| runs all in flight (the stream's run limit) | 511 | 10 % |
| lane scratch full, label landing on a queued write | 8 | 0 % |

- Three quarters are **host reads** on the command thread of bytes that a run in flight
  stores, or that an end-of-shader label or DMA copy queued behind the runs writes. These are
  real read-after-write orders (the bytes are the dispatches' output), so no barrier or label
  rule removes them; the read has to wait for the device to make them. What reads them (a
  draw's stream or buffer read, a program's descriptor walk, a wait packet) is not named by
  this diagnostic: R3's binding thread names its own retirements ("a draw's reads"), so the
  first R3 run with the switch splits them.
- **Label landings** where a later run stores over the label's bytes (16 %) are what R2 tried;
  after the write-back wave they are a sixth of the cutscene's waits.
- The run limit (10 %) is the stream holding as many runs as it may.

No fix here: nothing in this breakdown is small and separate from R3. If the host reads are
the draws' reads, R3 moves them to the binding thread, where they wait while the command thread
goes on parsing; the R3 runs say which.

## Plan

### What the code does now

`DeviceRenderer::draw` (`renderer/execution.rs`) builds the whole `DrawRequest`
(`request_draw.rs`) on the command thread: targets and fixed state from the registers, the
programs phase (`stages::load`: programs, modules, links), then the reads phase (the batched
look `draw_looks::look_once`, indices, streams, the two stages' bindings), then the float-pair
check, the live-read note and `Recorder::record`, which queues the request for the recorder's
thread. Guest memory reaches the renderer only as the `&dyn GuestAccess` of one submit: the
executor's `Ordered` wrapper (`executor/deferred.rs`), which lands put-off writes and waits for
wave runs before a host access that needs them.

### What moves

The **command thread** keeps: parsing and the register file; per draw, the targets, viewport,
raster, scissor, blend and depth state from its registers; the programs phase (program loads,
modules, links: this needs the module store, which stays on this thread); the float-pair
target check and note; the GDS buffer; the watch diagnostic. It builds a *shell*: the
`DrawRequest` with every field that comes from the registers and the programs filled, and its
streams, indices and bindings empty, plus the two `Stage`s, the `Draw`, and the few register
values the reads phase used (the primitive type, the trace's input registers). That is the
register state of the draw's own packet, copied into its hand-off, so a later packet's
register writes never reach it: the binding thread needs no register replica or journal,
because nothing it does reads a register.

The **binding thread** (one per renderer, started with it, a `CommandThread` of its own named
`gpu-binds`) owns the read pool (kept streams, kept buffers, the texture cache, the draw words,
the batched looks) and the live-read ranges, and holds a clone of the recorder's handle. For
each shell, in order: it takes back the recorded requests into the pool, runs the reads phase,
logs the draw, checks the stages' sampled float-pair targets against the snapshot handed off
with the shell, notes the live reads, and queues the request on the recorder. The recorder's
thread is unchanged.

### Ordering rules

Guest memory is lent to the binding thread only for one submit. The renderer holds the
lent `&dyn GuestAccess` as a raw pointer in `services/platform` (the only place `unsafe` may
be), and every job that holds it has ended before the submit's executor run returns.

1. **A draw's reads see its own packet.** Everything register-derived is computed on the command
   thread at the draw's packet and moved into its hand-off. The binding thread reads guest
   memory for draws in packet order, one at a time.
2. **Drain points.** The command thread waits until the binding thread has finished every
   queued draw (*drains*) before each of these:
   - any write of guest memory the executor makes or orders: `guest_writing`, `guest_wrote`,
     WRITE_DATA, DMA_DATA, EVENT_WRITE with a write, RELEASE_MEM, end-of-pipe and end-of-shader
     labels (they send first), a queued label or copy after dispatches (`after_dispatches`),
     the constant engine's packets and its end;
   - a dispatch (its run could overwrite what a queued draw has yet to read; it also needs the
     live reads and the recorder);
   - a batch's send or finish, and a buffer's end (CPU-visible points that the write watch's
     looks must not cross);
   - a GDS read or write; a wait packet; any packet not on the list of packets that only set
     state (below);
   - the end of every executor run, ran whole or stopped (the lent memory ends there);
   - any use of the recorder from the command thread (`device`, `send`, `finish`, the gfx10
     and stored paths): the command thread's recorder handle drains first by itself, so no
     command-thread job reaches the recorder's queue ahead of a draw handed off before it.
   Packets that do **not** drain: register writes, NOP, the draws, the index and instance
   state, SET_BASE, CONTEXT_CONTROL, ACQUIRE_MEM, PFP_SYNC_ME, CLEAR_STATE and the indirect
   buffer's call (each only sets state or reads guest memory).
3. **Stored-image draws** stay on the command thread: a draw whose modules may store an image
   drains, then builds and records itself there as today, so its write-back comes before any
   later packet.
4. **The pool** and the live-read ranges are the binding thread's while draws are queued; the
   command thread touches them only after a drain (under a lock it then takes at once).
5. **Errors.** A draw the binding thread refuses is kept, the binding thread drops the jobs
   after it, and the command thread's next drain answers it (the recorder's rule). The run
   then stops at a later packet than before; the error names the draw.
6. The wave runs and the put-off labels are already shared by locks between threads
   (`WaveFlight`, `Pending`); the binding thread's reads go through the same `Ordered`
   memory and wait the same way.

### Steps, each measured against the commit before it

- **B1. The split.** Shell on the command thread, the reads phase and recording on the
  binding thread, the drain points above, the lent memory in `platform`. New phase rows:
  `hand-offs` (the command thread queuing a draw, with any wait for room), `bind-waits` (its
  drains), `binds` (the binding thread's work outside `reads`). The command thread's µs a draw
  is then programs + hand-offs + the `draw packets` timer; the binding thread's is reads +
  binds; the base's is programs + reads + `draw packets`. Counted: drains by cause and how many
  waited.
- **B2. From the counts.** If drains at dispatches cut the overlap (a dispatch every dozen
  draws would leave little), drain at the point a dispatch's run is sent instead of at the
  dispatch, so the dispatch's own preparation overlaps the binding thread's tail. Only if B1's
  counts show it, and with its own ordering tests.

**Disproved if:** the command thread does not drop toward 5 µs a draw, or the binding thread is
slower than the old single thread so the heavy pier does not gain, or the drains' waits eat the
gain. Then B1 is reverted with its numbers.

### Tests

Unit tests over a fake renderer and memory: a write, a dispatch, a label and a send after
queued draws each find every queued draw's reads finished; a draw's reads see the register
values of its own packet when later packets change them; a refused draw's error is answered at
the next drain; the lent memory is never used after the run that lent it.

### B1 as built

- `platform/lent_memory.rs`: `Lender`, a `CommandThread` of its own (`gpu-binds`) whose jobs get
  the lent `&dyn GuestAccess`; the only `unsafe` (the pointer's lifetime) is there, with the
  rule in the module's comment. `drain(why)` returns at once when nothing was handed off;
  otherwise it waits (`bind-waits`) and counts the drain by cause (`measured/bind_drains.rs`,
  a `bind drains:` progress line). A failed job is answered at every later drain.
- `renderer/request_draw.rs` makes the shell; `renderer/request_reads.rs` is the reads phase,
  with no `Registers` parameter; `renderer/binds.rs` holds the pool, the live reads and the
  binding thread's recorder handle (`BindState`), hands shells off, and builds a request from
  a shell on either thread (`built`). `renderer/execution_here.rs` makes a storing draw (and
  every draw with `PSXRS_DIAG_BIND=0` or a draw survey) on the command thread after a drain.
- `renderer/recorder_asks.rs`: the recorder's handle is `Clone`; the command thread's drains
  the binding thread before it queues, sends, finishes or takes the device (`quiet`); targets
  and host spans are shared.
- `renderer/float_pairs/sampled.rs`: the float-pair map is shared copy-on-write; the command
  thread checks and notes targets and hands each draw the map as it was before it.
- `executor/reads_order.rs` and `Renderer::reads_done`: the executor drains before every packet
  but those that only set state or draw (and a DMA, data write or event that writes no
  memory), before the constant engine's end, and at the end of every run before `finished`.
  Each `DeviceRenderer` entry point but `draw`, `dispatches_done` and `queued_word` drains too.
- A wave-run retirement made on the binding thread is counted as "a draw's reads"
  (`PSXRS_DIAG_RETIRES=1`).
- **After the first B1 run** (b1-1, before the DEV5-FL merge, not used for timings): at the
  heavy pier the command thread waited 11.6 µs a draw in drains, from two causes. (1) "A guest
  write": 540,000 drains in 60 s, about two draws each. A DMA into registers or the GDS calls
  `guest_wrote` with a zero-byte range; it now waits for nothing. (2) "A run's end": 40,000
  drains, 33 draws each, 10.9 s waited, because the executor's ordered memory was made per
  command buffer. It is now made once per submission (`executor/submission.rs`,
  `Executor::begin_submission` / `run_in` / `end_submission`; `run`, `run_one` and `run_pair`
  are one-buffer submissions), as the plan's rule says: the memory is lent for one submit and
  the drain is at the submission's last buffer and its end.
- **Merged `gameplay-60fps` (DEV5-FL, `737448e2`).** Its draw record (`PSXRS_DIAG_DRAW_RECORD`)
  needs the whole request before it is queued: a draw it records is made on the command
  thread, and the record builds its second request from a shell and `binds::built`. The
  replay notes its targets through `Recorder::note_made`.

### Measurement

- Hosts: `cargo build --release -p cli` in this worktree, the exe copied aside per host; before
  each run `psxrs-build.exe relink --outdir games\FirstLight -o FirstLight --machine`.
- Runs from `D:\Projects\psxrs`: `py scripts/play.py firstlight-play --exe
  games/FirstLight/FirstLight.exe --bus 04 --seconds 240`, interleaved base, step, base, step.
- Windows: title 8 to 20 s, cutscene 60 to 175 s, pier 175 to 235 s; the pier compared only
  within one state (light about 1,050 draws a frame, heavy 2,200 to 2,800).
- Read: fps, median, p95, p99; frames over 250 ms; µs a draw on each thread (above); load.
- Picture: each kept step's sheets against its base's, on bus 02.
- Gates before each commit, with no timing run going: `cargo fmt -p gpu --check`, `cargo
  clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test -p
  cli --test style`.

## Results

Hosts: **base** = `gameplay-60fps` at `737448e2` (DEV5-FL merged), built in a detached worktree
of it; **B1** = `wave-flbind` at `95e89cc7` (the same tree plus B1). Runs on bus 04,
`firstlight-play --seconds 240`, interleaved base, B1, base, B1 twice (m-1 to m-8), after one
untimed base run that compiled the DEV5-FL shader modules cold. Load 4 to 23 %, mean 15 to
18 %. Frames over 250 ms: 8 to 10 in every run on both hosts.

µs a draw over the window's renderer and timer rows: the base's command thread is programs +
reads + the `draw packets` timer. B1's command thread is programs + `draw packets` (its own
work), plus `hand-offs` (a queue push, 0.3 µs, and any wait for room) and `bind-waits` (its
drains). B1's binding thread is reads + `binds`.

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99 (draws) | Pier fps, med, p95, p99 (draws) | Pier µs a draw |
|---|---|---|---|---|---|
| m-1 | base | 54.2, 16.8, 29.2, 43.4 | 19.7, 43.7, 95.2, 158 (1,375) | 17.7, 54.8, 86.0, 89.6 (2,483 heavy) | command 18.3 |
| m-2 | B1 | 54.9, 16.8, 28.8, 42.1 | 24.6, 36.8, 77.1, 120 (1,307) | 38.7, 23.4, 34.6, 36.9 (1,173 light) | command 5.4 own + 0.3 hand-off + 6.5 waits; binding 12.4 |
| m-3 | base | 53.4, 16.9, 32.4, 44.8 | 24.3, 37.5, 73.9, 142 (1,297) | 41.7, 22.1, 31.3, 33.5 (1,063 light) | command 15.1 |
| m-4 | B1 | 54.4, 16.8, 30.0, 42.6 | 22.5, 38.8, 83.4, 120 (1,407) | **22.0, 38.6, 71.0, 75.8 (2,409 heavy)** | command 5.6 own + 2.9 hand-off + 5.1 waits; binding 13.2 |
| m-5 | base | 53.7, 16.8, 32.3, 44.4 | 19.6, 43.7, 98.6, 157 (1,376) | 17.4, 59.9, 78.9, 84.4 (2,559 heavy) | command 18.2 |
| m-6 | B1 | 54.4, 16.8, 30.9, 43.3 | 24.9, 36.6, 73.6, 121 (1,310) | 39.8, 22.6, 33.2, 34.9 (1,131 light) | command 5.4 own + 0.3 hand-off + 6.4 waits; binding 12.5 |
| m-7 | base | 53.8, 16.8, 32.1, 44.7 | 19.7, 43.6, 95.7, 158 (1,376) | 17.3, 51.1, 88.4, 94.7 (2,586 heavy) | command 18.3 |
| m-8 | B1 | 54.2, 16.8, 30.5, 43.3 | 22.3, 39.3, 84.6, 121 (1,423) | **19.9, 46.7, 71.4, 75.4 (2,685 heavy)** | command 5.7 own + 3.4 hand-off + 4.7 waits; binding 13.3 |

**Heavy pier** (compared within the state): base 17.3 to 17.7 fps, median 51.1 to 59.9 ms at
2,483 to 2,586 draws (20.6 to 23.4 µs of frame a draw); B1 19.9 and 22.0 fps, median 38.6 and
46.7 ms at 2,409 and 2,685 draws (16.0 and 17.4 µs of frame a draw), p95 71 against 79 to 88 ms.
About **+15 to +25 % fps and −25 % frame time a draw**.

- The command thread's own work fell from 18.2 to 18.3 µs a draw to 5.6 to 5.7 (programs 4.6,
  the rest of the draw packet 1.0): the plan's target of about 5 µs, met.
- The frame is now set by the binding thread: 13.2 to 13.3 µs a draw (reads 11.6 to 11.7,
  `binds` 1.6), more than the base's reads phase (11.1 to 11.2) by the recorder queueing it
  took over and about 0.5 µs of reads (another core's caches). 2,409 × 13.2 µs = 32 ms of a
  38.6 ms median. The command thread's `hand-offs` (2.9 to 3.4 µs a draw at the heavy pier,
  0.3 at the light) are its waits for room in the binding thread's queue: it is ahead.
- The drains: at the heavy pier about 3,600 labels and 2,400 to 2,600 dispatches a minute,
  with 400 to 470 draws handed off before each on average, and 6.5 to 7.6 s of the
  minute waited at each kind. Draws come in long runs between dispatches, so draining at a
  dispatch costs little overlap: **B2 (draining where a run is sent instead of at the
  dispatch) is not needed** and was not built.

**Light pier** (about 1,060 to 1,170 draws): base 41.7 fps (22.1 ms at 1,063 draws, 20.8 µs of
frame a draw); B1 38.7 and 39.8 fps (23.4 and 22.6 ms at 1,173 and 1,131 draws, 19.9 and 20.0 µs a
draw). Equal a draw: the light pier is not bound by the command thread (its 15 µs × 1,063 =
16 ms of 22), so moving work off it does not show.

**Cutscene:** it has two route states as well. At about 1,300 draws a frame: base 24.3, B1 24.6
and 24.9 fps. At 1,375 to 1,425: base 19.6 to 19.7 (43.6 to 43.7 ms), B1 22.3 and 22.5 (38.8 and
39.3 ms; p95 83 to 85 against 96 to 99 ms, p99 120 against 157). About +14 % in the heavier
state. In the cutscene the binding thread costs 16.8 µs a draw, and the command thread waits
for it at dispatches (13 s a run's window), labels (5 s) and the label-and-copy writes queued
after dispatches (7 s).

**The cutscene's compute waits with B1** (run diag-b1, B1 host, `PSXRS_DIAG_RETIRES=1`, bus 04,
66 to 170 s, about 5,000 retirements as before):

| Cause | Count | Thread |
|---|---|---|
| a draw's reads: a run stores there | 2,585 | binding |
| host read: a queued label or copy writes there | 1,491 | command |
| runs all in flight | 606 | command |
| label landing: a queued label or copy writes there | 316 | command |
| host read: a run stores there | 0 | command |

The base's "host read: a run stores there" (39 % of the cutscene's retirements) were all draws'
reads of what a dispatch had just stored (skinned vertices and the like): they now wait on the
binding thread while the command thread parses on. The command thread still waits for the
host reads of bytes a queued end-of-shader label or DMA copy writes (30 %; not a draw's: a
program, descriptor or wait packet's read) and for the run limit. These are real
read-after-write orders; nothing here is small and separate, so none was changed.

**Picture:** run pic-b1 (B1 host, bus 02, `firstlight-play` 240 s) against m-3 (base): the same
title, cutscene shots (Shane and Fetch, faces whole and textured, hair, the boat) and pier (the
torch light, the LIGHTSPEED boat, buoys, the HUD); nothing missing, stale or misplaced. Its log
has no refusal and no device fault (the one "refused" line is the presentation's normal close).

**Title:** unchanged (53.4 to 54.9 fps on both); its 270 draws a frame are not the limit.

**Load and stalls:** start-up and loading frames are unchanged; 8 to 10 frames over 250 ms in
every run of both hosts.

### Kept, and what is next

B1 is kept: heavy pier 17.3–17.7 → 19.9–22.0 fps, cutscene (heavier state) 19.6–19.7 → 22.3–22.5,
no picture change, title and light pier unchanged. The 30 fps target at the heavy pier is not
reached, because the frame is now the binding thread's 13.2 µs a draw, not the command thread's.
In order:

1. **The binding thread's reads** (11.6 µs a draw). This is the reference's other half: binding
   guest buffers from a device-resident cache instead of copying bytes (FLWIN-REF R5). It now
   moves the frame directly.
2. **Its `binds` (1.6 µs a draw):** the recorder queueing it took over (pipeline ask, target
   note, the job box); push descriptors and skipped unchanged binds on the recorder
   (FLWIN-REF item 7) leave it unchanged.
3. The command thread has room: at the heavy pier it waits 3 µs a draw for queue room and 5 µs
   in drains. A second binding thread is not possible as is (draws must read in order against
   the shared pool), so the reads themselves must get cheaper.

Run folders of this wave were deleted after their numbers were taken; `games\FirstLight` is
relinked with the B1 host (`95e89cc7`).
