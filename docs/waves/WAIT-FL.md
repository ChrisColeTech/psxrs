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

## Result

No change is kept: each of the three removed the wait it aimed at on the command thread and
the frame stayed within the base's spread (45.5; 46.1, 45.9, 45.7). The waits on that thread
are mostly the same device and binding backlog met at the next point that needs it. The
next step this points to is not another wait removed but the image dispatch recorded in its
place on the recorder's thread (step 1's finding), or less work on the binding stages and
the recorder, so the backlog the command thread meets is shorter. Raising no capacity was
right: no retirement or batch-wait was for a full stream or slot.
