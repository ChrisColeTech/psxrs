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
