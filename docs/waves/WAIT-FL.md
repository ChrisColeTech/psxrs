# WAIT-FL: WP2, the waits that are not dependencies

Worktree `/Users/chris/Projects/psxrs-wait`, branch `wait` from `macos` at `a9ef2503`. Title
CUSA00575 (inFAMOUS First Light), `lift` backend on MoltenVK, M2 Ultra. Owned: the executor's
drain rules (`executor/reads_order.rs`, `operation.rs`, `submission.rs`), the binding stages
and their lender (`renderer/binds.rs`, `execution*.rs`, `platform/lent_memory.rs`), the
recorder's sends and finishes (`renderer/recorder*.rs`), the render batches' flight
(`platform/render/flight.rs`, `slots.rs`, `ending.rs`), the wave stream's retirements
(`platform/wave_stream*.rs`, `wave_flight.rs`, `wave_retire_causes.rs`), their tests, this doc.

## Gate (docs/18, WP2)

"same labels/interrupts, `WAIT_REG_MEM` results, CPU/GPU coherency and shutdown; no premature
reuse, no new fault or image difference; interleaved A/B reduces the identified critical-path
interval and improves or preserves scene-matched frame distribution."

Falsifier: "capacity increases merely grow residency/input latency, or waits move elsewhere
without throughput improvement. Stop increasing limits; fix the consumer/dependency instead."

Each change is one commit, checked by one walk: pier median (windows 22 to 40), the waits it
targets in ms a frame, the capture sheet against the base's. Kept when the pier frame is
shorter, the picture unchanged and the watch check at 0 disagreements; otherwise reverted with
its numbers recorded here.

## Where it starts (BIND-FL's final, `7e8b002f`)

Pier 45.7 ms. No thread near full (busiest 24 to 26 ms). GPU in batches about 27.8 ms a frame.
`batch-waits` 11.2 ms a frame (24 batches), `bind-waits` 7.3 ms a frame (12 drains: at
dispatches, labels and DMA writes).

## How it is measured

- `scripts/play.py firstlight-walk` under the machine lock (scratch `walk.sh`), from this
  worktree's own `target/` and image (`games/FirstLight`, built once from the base binary;
  the translator does not change in this wave).
- Pier: windows 22 to 40 of `lift progress graphics:`, median.
- The renderer's rows over the same windows: `bind-waits`, `batch-waits`, the `bind drains:`
  line (drains by cause, draws waited for, time), `batch times`.
- `sample <pid> 5` at harness time 300 s: each thread's busy ms a frame (innermost frame not a
  blocking call) and, for the command thread, its waits by the call that waits.
- The base walk alone runs with `PSXRS_DIAG_RETIRES=1`: every wave-run retirement by packet,
  cause and what reached it.
- Picture: the capture sheet against the base's; `PSXRS_WATCH_CHECK=1` on the final walk.

## Plan

0. **One base walk** names what each batch-wait and drain waits for. That orders 1 to 3.
1. **Drains only for draws that depend on the dispatch or label.** Today a dispatch or a label
   drains both binding stages of every draw handed off before it. Instead, the dispatch or
   label waits only when a queued draw needs it; otherwise its work goes through the binding
   stages' queue in its place, so the stream order of everything that touches the same bytes
   is kept.
2. **Retire only what is required.** Where a batch-wait waits for a whole batch or every run
   in flight while the reader needs one run's bytes or one slot, wait for that one.
3. **The largest remaining wait** with no real dependency behind it, as step 0 names it.

No capacity is raised unless step 0 shows starvation from that bound. Disproved (not retried):
FLWIN-REF R1, R2, R4; REC-FL worker encoding and push descriptors; BIND-FL's one look per
armed range a frame.

Files expected: `executor/operation.rs`, `reads_order.rs`, `renderer/execution.rs`,
`binds.rs`, `recorder*.rs`, `platform/lent_memory.rs`, `platform/render/flight.rs`,
`ending.rs`, `platform/wave_stream*.rs`; their tests.

## Steps

### 0. Base walks

`wait-0-base` (run `20261212-073717-wait-0-base`, `PSXRS_DIAG_RETIRES=1`): its timing is not
a base. The counted retirements named each packet by scanning the opcode list, 15.5 ms of the
command thread's 35.3 ms busy a pier frame (pier 47.2 ms). Fixed in `9a201027` (the names come
from a table made once); its retire causes stand.

`wait-0-base-b` (run `20261212-074718-wait-0-base-b`, `9a201027`, 49/49 steps, exit 0) is the
base. Pier **45.5 ms** (45.4 to 46.0); about 1,427 draws a frame; GPU in batches 28.0 ms.

| Per pier frame | ms |
|---|---|
| bind-waits: a dispatch (2 drains of ~497 draws) | 4.6 |
| bind-waits: a DMA write (2 drains of ~173 draws) | 2.0 |
| bind-waits: a label, a wait, an event's write | 0.9 |
| batch-waits: wave dispatches / end of pipe / end of shader | 5.5 / 3.6 / 2.6 |
| batch-waits: full / target replaced / live read | 1.9 / 0.9 / 0.6 |

Busy ms a frame (sample at 300 s, 45.7 ms frame): guest render thread 23.6, `gpu-binds` 22.7,
recorder 20.4, command thread 20.2, `lift-run` 18.3, `gpu-looks` 15.8, Metal's queue 25.1.

The command thread's waits, ms a frame: the binding stages' drains 9.9; a lane dispatch's
label batches sent (`queue_pending`, a recorder drain) 2.5; a wave dispatch landing every
put-off label (`sections()`, a draw batch's end) 3.0; the wave stream retired for an image
dispatch ("wave alone") 1.75; present 1.9; the recorder's finish at `WAIT_REG_MEM` 1.1.

Retirements, about 3 a pier frame: "wave alone" 35 %, a draw's looks where a run stores 35 %,
a DMA host write where a run reads 23 %, a DMA label landing 6 %. "full" batch-waits are
1.9 ms and no retirement is for a full stream: no capacity is starved, none is raised.

### 1. A dispatch does not drain the draws before it: reverted

`a428cb61` (reverted in `b15bc8b6`). A dispatch was recorded while the binding stages read the
draws before it; what it needs of them (the draws read, the live reads sent with its stores,
the textures read before a write forgotten) was settled before its run's send, before the
command thread used the recorder, and through a gate on the wave flight. Threads other than
the one recording the open run waited only for runs already sent.

Walk `wait-1-group` (run `20261212-080813-wait-1-group`, 49/49, exit 0): pier **46.1 ms**
(45.3 to 52.7) against 45.5. The two drains of ~497 draws moved from "a dispatch" (4.6 ms) to
"the recorder" (4.1 ms, two of ~496): in each of the two groups a dispatch with images takes
the render device (the sample's 5.3 ms of drains under `recorder.device()` in
`compute_state::dispatch`), and it needs the draws before it recorded first. The wait moved
without a shorter frame (the falsifier), so it is reverted. Removing it needs the image
dispatch recorded in its place on the recorder's thread, not a wait on the command thread.

### 2. A wave dispatch's labels go on the queue ahead of it: reverted

`ebfcef22` (reverted in `9c14ae2e`). The wave model reads guest memory by address, so every
put-off label landed before a wave dispatch (`sections()`), each label's batch waited for on
the device. As a lane dispatch's labels are, they were written by the queue ahead of the
dispatch instead; those reaching a range it may store to, and every one for a dispatch that
may store anywhere or to an image, landed as before.

Walk `wait-2-labels` (run `20261212-082339-wait-2-labels`, 49/49, exit 0): pier **45.9 ms**
(45.4 to 46.3) against 45.5. The command thread's waits for label batches at a wave dispatch
fell from 3.1 to 2.1 ms a frame in the sample, the end-of-pipe and end-of-shader batch-waits
stayed at 3.6 and 2.6 ms, and the frame did not shorten: reverted.

**What the two walks say together.** In a 10 s pier window the command thread spends 9.3 s
inside submissions (`measured times`: 388 submits 9,290 ms), about 49 ms of each 53 ms mean
frame: it is the critical path, and its waits are (sample, ms a frame) the binding stages'
drains 9.4, wave-stream retirements 4.9 (`wave settles`, 1.8 a frame), label batches sent
2.4, fences 3.1. The guest's render thread is 28 ms busy and waits 16 ms on an event flag;
the main thread spins on the TSC (`lx_tsc`, 24 ms) for the frame. A command-thread wait that
only moves to the next point the same draws or batches are needed (steps 1 and 2) does not
shorten the frame. What can is a wait that makes the device idle: a retirement waits for
every batch and run before it, and the device then waits for the command thread.

### 3. A wave dispatch with images is sent, not waited for: reverted

`56d70b9a` (reverted in `4eb106f0`). The largest wait step 0 names with no dependency behind
it: a wave dispatch with images ran alone, the stream retired after it ("wave alone", about a
third of the retirements). As a deferred lane dispatch with images is, one whose stored
images are all drawn targets was sent with no wait, its views, uploads and samplers held
until its run retired (`dispatch_kept`); one writing an image back was still waited for.

Walk `wait-3-images` (run `20261212-084215-wait-3-images`, exit 0, no runtime faults, watch
check 0 disagreements): pier **45.7 ms** (45.2 to 46.6) against 45.5; wave-dispatch
batch-waits 4.7 ms a frame against 5.5. In the sample the command thread's retirement waits
fell from 2.2 to 1.1 ms a frame, and its waits for the present's submit (1.5 to 2.7) and for
label batches sent (2.4 to 2.9) rose by as much: the wait moved, reverted.

### 4. A host access waits for the run it needs (item 2, the lead's send-back): reverted

`365214ad` (reverted in `55a4691a`). The runs' writes were kept per run as well as together
(`Planned`); a host access (a host read or write, a draw's looks and reads, a label landing)
waited for the newest run that reaches it, through that run's own place in the queue, the
runs after it and the open run left in flight. What the runs taken back wrote was told to
the write watch from the status' page log as far as their plans reach; the oldest run taken
back at the run limit was told the same way. "Wave alone" needs its own run, the newest:
unchanged. Host writes reach every wave-model run (it may read any memory), so those still
retired whole. Tests: `Planned` (5 unit tests), a device test that a read waits for the
second-newest run and leaves the open run unsent and the stream unretired.

Walk `wait-4-runs` (run `20261212-085930-wait-4-runs`, stopped by PID once window 41 was
written; watch check 0 disagreements): pier **46.6 ms** (46.3 to 46.8) against 45.5; wave
settles 388 a window against 410, 1,030 ms against 1,132.

Why, read with a new diagnostic (`f3d87d02`, `PSXRS_DIAG_GPU_GAPS=1`: each waited
submission's first and last device timestamp, laid end to end per interval). Walk
`wait-4-gaps` (same code, with it and `PSXRS_DIAG_RETIRES=1`; pier 46.5), window 30: 8,328
submissions (39 a frame), device busy 5,951 ms and idle 4,031 ms of 10 s, about 19 ms idle a
frame, in short gaps of ~0.5 ms before nearly every submission:

| Idle before (window 30) | ms | gaps | ms a frame |
|---|---|---|---|
| full batches | 1,304 | 2,072 | 6.2 |
| wave runs | 1,153 | 2,886 | 5.4 |
| end of pipe | 660 | 636 | 3.1 |
| target replaced | 597 | 1,428 | 2.8 |
| end of shader / live read | 316 | 793 | 1.5 |

Metal's command queue thread spends about 57 % of the sample in
`-[IOGPUMetalCommandQueue _submitCommandBuffers:count:]` (the kernel's submit). The device
waits for each next submission, not behind a retirement: removing waits on the host does not
feed it while every submission costs a gap. The per-run retirement is correct and shorter on
settles, but the frame is not shorter, so it is reverted (the falsifier).

### Step 5: fewer submissions (lead's round 2)

All per frame, windows 22 to 40, `PSXRS_DIAG_GPU_GAPS=1` (the line now also counts
`vkQueueSubmit` calls); each walk stopped by PID once window 41 was written; watch check 0
disagreements in each.

| Walk | Pier ms | Submissions | Queue submits | Device busy ms | Idle ms |
|---|---|---|---|---|---|
| `wait-4-gaps` (base for this step) | 46.5 | 39.1 | (39 + direct) | 27.9 | 19.5 |
| `join-1` (`1e399912`) | 44.6 (43.8 to 47.1) | 39.1 | 46.8 | 27.2 | 18.2 |
| `join-2` (`2a13ce5d`) | 44.4 (43.8 to 45.6) | 38.4 | 20.5 | 28.7 | 16.3 |
| `join-3` (`cff39c3f`, reverted) | 45.5 (44.3 to 46.3) | 38.6 | 24.8 | 28.4 | 17.6 |
| `join-4` (`c2577dec`, kept) | 43.8 (43.0 to 45.6) | 38.7 | 21.5 | 28.2 | 16.4 |

`1e399912`: the submit thread joins every submission reserved in the stream's order while
the device still has two joined submissions to run into one `vkQueueSubmit` of several
command buffers (one timeline wait before the first; the last one's timeline value and
fence signalled). Wave runs are reserved the same way instead of their own submit. Each
joined one's proof is the last one's fence (`Fence::joined_to`), not the timeline: on
MoltenVK the timeline is signalled before the command buffer's completion handlers, which
still read its query pools (a first version that proved them by the timeline crashed in
`MVKCommandEncoder::finishQueries` once a test dropped its commands). Hardly anything was
joined: the device rarely had two to run, so 46.8 queue submits a frame (the 39 timed ones
plus stream uploads, unwaited runs and texture uploads, each its own).

`2a13ce5d`: what is reserved while the device runs the last joined submission is held and
sent as one once the device has run it; a wave run held alone waits up to 1 ms for the draw
batch after it. A thread that waits for a held one (its answer, its fence, or
`Queue::settled` for every reserved one) counts itself first (`command_waiters.rs`); while
any does, nothing is held. Stream uploads and unwaited runs are reserved the same way.
Queue submits fell to 20.5 a frame, the device's idle by 3.2 ms, the pier by 1.1 ms against
`wait-0-base-b`'s 45.5 (45.4 to 46.0).

What holds the frame now (5 s sample at 300 s of `join-2`): the submit thread waits in its
queue 40 of 45 ms a frame; the guest's render thread waits 22 ms a frame on host imports
(event flags); the command thread is idle 19 ms. The device waits for work the guest has not
yet given, in a chain of hand-offs no thread of which is full. Two costs of the hold showed:
`Queue::reserve` waited 0.8 ms a frame on the command thread while the submit thread held
the queue's lock through MoltenVK's encoding, and the submit thread saw the device end
only by polling every 100 µs.

`cff39c3f` (two changes in one commit, a slip): the queue's lock released through the
encoding, and the submit thread waiting on the timeline (up to 100 µs) instead of polling.
Worse: it saw the device end sooner, so joined less (24.8 submits), and a waiter's wake
was seen only after that wait. Reverted; the lock release is walked alone next.

`c2577dec` (the lock release alone): pier 43.8 ms, 21.5 queue submits, idle 16.4 ms. Kept.
Its renderer rows against `wait-0-base-b`: `batch-waits` 13.8 ms a frame against 11.1 (the
same 24 a frame), `bind-waits` 7.2 against 7.4, the dispatch drain 4.6 against 4.6. A
waited batch now waits for the last fence of the submission it was joined into: for the
submissions joined after it and for MoltenVK's completion handlers, which signal the fence
after the device has ended (the timeline is signalled before them). That wait is longer
than before by 2.7 ms a frame; the device's shorter idle more than pays for it.

Not reached: under 10 queue submits a frame. What is left goes alone because the device has
nothing to run when it is reserved: holding it then would put off work the frame waits
for, and the frame is a chain of hand-offs, not a full thread. The image dispatch on the
recorder's thread (lead's item 3) was not built: its drain is still 4.6 ms a frame, two a
frame.

## Result

No wait change is kept: each of the four removed the wait it aimed at and the frame did not
shorten (45.5; 46.1, 45.9, 45.7, 46.6). Kept: the retire-cause table (`9a201027`), the gap
diagnostic (`f3d87d02`), and step 5's fewer submissions (`1e399912`, `2a13ce5d`,
`c2577dec`): pier 43.8 ms against 45.5, `vkQueueSubmit` calls 21.5 a frame against about 47,
device idle 16.4 ms a frame against 19.5. No capacity was raised.

Final walk `wait-final` (`c2577dec`, full walk, `PSXRS_WATCH_CHECK=1`): 49 of 49 steps, quit
with exit 0; the same "lift guest halted (exit 1)" at the quit that `wait-0-base-b` has; 0
disagreements in every watch-check line; no device loss. With the full watch check the walk
ran at 7 to 10 fps against the base's 15 to 22, so its captures are of other moments of the
same scenes: each renders whole, but they are not a scene-matched comparison.
