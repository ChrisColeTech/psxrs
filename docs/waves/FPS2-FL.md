# FPS2-FL: inFAMOUS First Light's pier toward 60 fps, continued

Worktree `/Users/chris/Projects/psxrs-fps`, branch `fps2` from da0611a7 (`macos`). Title
CUSA00575 (`games/FirstLight/FirstLight_data`, the image wave FPS-FL rebuilt), `lift` backend,
MoltenVK, M2 Ultra (16 performance and 8 efficiency cores). This wave continues
`docs/waves/FPS-FL.md`; its method and its disproved steps (7 and 14) are not repeated here.

## The order, as given

1. The pier scene at about 60 fps (16.7 ms a frame); wave FPS-FL left it at 95–100 ms.
2. Committed source changes on `fps2`, one commit a step, each locked by a test, each with the
   pier's median frame time measured before and after by `scripts/play.py firstlight-walk`.
3. A landed step shows a measured drop in the run files; one that shows none is reverted.
4. The picture does not change (pier captures against
   `build/play/20261211-135931-acc1-merged`).
5. First act: one profiled walk of the base (CPU `sample`, Metal System Trace) and a written
   statement of what the frame is made of and which thread is the critical path.
6. The largest item on the critical path is next, however large.
7. No stubs, no skipped or dropped draws or dispatches, no lower resolution, no frame skipping.

## How it is measured

As FPS-FL: `scripts/play.py firstlight-walk`, 660 s; `lift progress graphics:` lines are 10 s
windows; the pier is the flat stretch after the 33 ms menu windows and the same windows are
compared between runs. Each run's `build/s1fl/<label>/load.txt` has `uptime` and the top CPU
users at the start and at 340 s. CPU profile: `sample <pid> 5` at harness time 340 s. Device:
`xcrun xctrace record --template 'Metal System Trace' --attach <pid> --time-limit 4s`,
`metal-gpu-intervals` exported and summed by channel (the scratch scripts `tree.py`, `busy.py`
and `gpu.py` read them; they are not in the tree).

## Baseline

The base binary (da0611a7) is the one the lead's acceptance run used:
`build/play/20261211-135931-acc1-merged`, steady pier windows 21–40 median **99.9 ms**
(99.0–100.6).

### Run `20261211-140957-f2-0-base`: not a timing baseline

Run with `PSXRS_DIAG_DISPATCH_TIMES=1`, `PSXRS_DIAG_PASSES=1` and `PSXRS_DIAG_RETIRES=1`. The
first of these waits for every dispatch to time it, so the pier ran at 230 ms a frame and its
CPU profile describes that regime, not the base's. (A wasted timing run: the setting's own
file says "never for play".) Load average 4.0 at the start and 3.4 at the pier; the system's
storage scan at 100% of a core beside the game. What the run does say is the device's work,
which the serial regime does not change:

| Device work a frame (Metal System Trace, 4.5 s, 19.4 frames) | ms a frame | intervals |
|---|---:|---:|
| Compute channel (dispatches and the copies between them)       | 32.9 | 1,357 |
| Fragment                                                       | 12.3 | 133 |
| Vertex                                                         | 7.2  | 135 |
| Union of all intervals (the device busy)                       | 48.9 | |

`PSXRS_DIAG_DISPATCH_TIMES` over 2,102 pier frames: lane `8cc2fa90ee379e66` over groups
`[120, 68, 1]` (the tiled lighting pass, now at 1920x1080) 10.0 ms once a frame; about 390
one-group lane dispatches a frame (five programs run about 21 times each, and smaller sets)
17–19 ms together when each is submitted alone; wave `94a5da86e7813ba5` `[15, 15, 1]` 0.7 ms.
The compute channel's 1,357 intervals a frame are 3.4 for each dispatch: a lane dispatch
records copies in, the dispatch and copies back (`platform/wave_lane_record.rs`), and on
Metal each change between copying and dispatching is another encoder.

So the device's floor is about 49 ms a frame, as FPS-FL found (48 ms); the lighting pass's
larger target moved compute from 25 ms to 33 ms.

### Run `f2-1-base` (the base, no diagnostic setting): what the 96 ms is made of

Load average 4.0 at the start, 5.0 at the pier; the storage scan at 99% of a core and a
screen-sharing daemon at 35% beside the game. Steady pier windows 21–40: median **96.0 ms**
(92.1–99.5). `sample <pid> 5` at 340 s: 1,426 samples, 52 frames, so one sample is 0.067 ms
a frame.

**The submit thread (`gpu-commands`, `Host::submit_ahead`) is the critical path.** It is
never idle (14 samples waiting for a job, 0.9 ms a frame): 61 ms a frame busy and 32 ms
waiting for the recorder or the device.

| The submit thread                                                        | samples | ms a frame |
|--------------------------------------------------------------------------|--------:|-----------:|
| Draws, CPU (`Renderer::draw`, 1,415 draws)                               | 723     | 48.7       |
| Dispatches, CPU (about 400 a frame)                                      | 100     | 6.7        |
| Waiting: the recorder drained before a dispatch (`send_live_reads`)      | 170     | 11.4       |
| Waiting: put-off labels' batches, in a lane dispatch's `sections`        | 142     | 9.6        |
| Waiting: the wave stream retired at a label's landing (a buffer's end)   | 58      | 3.9        |
| Waiting: present's own submission                                        | 48      | 3.2        |
| Waiting: the wave stream retired in a wave-model dispatch                | 31      | 2.1        |
| Waiting: `Recorder::finish`                                              | 28      | 1.9        |
| The rest (packets, present's CPU, the job queue)                         | about 126 | 8.5      |

The other threads: the recorder (the second `gpu-commands`) is busy 40% of the time (39 ms a
frame) and waits for work the rest; the guest's render thread is busy 56% (54 ms a frame of
lifted code; 43% in FPS-FL's `fl4`) and waits on an event flag the rest; the guest's main
thread sleeps 68% of the time; five guest workers are each about 20% busy. The device is
busy 49 ms a frame (above).

The clock reads (`mach_absolute_time`, 169 samples on the submit thread) are overstated by
the sampler, as FPS-FL measured (3.3 ms a frame with the detailed timers off): the counter's
read is a synchronising instruction, and a thread stopped for a sample is found there.

**What this says about 60 fps.** With every wait gone the submit thread's own 61 ms is the
frame; under it the guest's render thread (54 ms) and the device (49 ms) are the next two
bounds, close together. 16.7 ms needs all three cut to a third or less; no one step reaches
it. The order below is by size on the critical path.

## Plan, by size

1. The submit thread's waits, 32 ms a frame: the recorder drain before a dispatch (step 1),
   the labels' batches (step 2), then present's and the wave stream's.
2. The submit thread's draw CPU, 48.7 ms a frame, and the dispatches' 6.7 ms.
3. The device: about 390 one-group lane dispatches a frame at 3.4 encoders each, and the
   lighting pass.
4. The guest's render thread: the translator's code (FPS-FL step 11 took it from 71 to 42 ms).

## Steps

### Step 1: a lane dispatch sends the live-read draws only when it stores where they read

Hypothesis: the 11.4 ms. Every dispatch after a draw that binds guest memory itself sent the
draws and waited for the recorder to submit them (`send_live_reads`), because a dispatch may
write any guest memory. A lane dispatch's stores are its stored ranges, known before it is
recorded: only one that stores where an unsent draw reads needs the draws on the queue
first. A dispatch with images, one that uses the GDS, one whose store has no stored range of
its own, and the wave model send as before. Disproved if the `live read` batches stay at two
a frame, or the wait moves elsewhere.

Files: `renderer/live_reads.rs` (the unsent ranges kept apart from the read ones;
`before_dispatch`), `renderer/compute_lane_for.rs` (`lane_stores`), `compute_lane_run.rs`,
`compute_lane.rs`, `compute_wave.rs`, `compute_state.rs`, `compute.rs`, `execution.rs`,
`recorder.rs` (`send` takes `&self`), `platform/lane_entry.rs`. Test
(`renderer/tests/live_reads.rs`): a dispatch that stores beside what the draws read sends
nothing and leaves them unsent; one that stores where one reads, or somewhere unknown, sends.

**Measured alone: no drop** (run `f2-2-stores`, load average about 5, stopped at 416 s by an
interrupted tool call with the pier windows complete): pier windows 21–40 median 96.7 ms
(91.4–99.9) against 96.0 ms. The `live read` batches stayed at 206 a window (two a frame:
the dispatches that still send are the wave model's and those with images); the recorder
drains fell from 817 to 612 a window and the drain under a dispatch from 170 samples to 76,
but the wait for labels' batches in a dispatch rose from 142 to 197 (52 of them waiting for
the recorder to send): the wait moved to the next place that waits for the recorder. So it
is measured again with step 2, which takes that place away, and is kept only if the two
together do better than step 2 alone.

### Step 2: a put-off label lands when its batch is done, from a thread of its own

Hypothesis: the 9.6 ms and the 3.9 ms, and what step 1 moved. FPS-FL's step 14 took the wait
for labels out of the lane dispatches and made the frame worse, because a label landed, and
raised the interrupt the guest waits for, only when the submit thread asked. Now:

- `executor/lander.rs`: a thread (`gpu-labels`) looks at the oldest put-off write's proof
  and lands the write when it is done, in the packets' order, then raises its interrupt
  through the run's event sink at once (`Host::land_as_done`, called by the lift runner's
  submit job). It looks every 200 µs and never waits on the proof: a wait holds the fence's
  lock, which the recording thread also takes.
- `executor/deferred_shared.rs`: the put-off writes are one shared queue under one lock, so
  a run and the thread never land a write twice or out of order; a run still lands the
  writes its own reads and writes reach.
- A label's proof is its batch's and that of the last wave run sent before it
  (`DeviceWrites::sent`, `Done::after`): the queue runs submissions in order, so with both
  done everything before the packet has ended on the device. The landing then waits only
  for the device work that uses the label's own bytes, not for every run in flight (it
  retired the whole stream before). A label with no proof lands as before.
- A lane dispatch takes guest memory's sections with no label landed and lands only those
  within 256 bytes of its ranges (`compute_lane_for::land_reached`); the wave model, which
  reads by any address, still lands them all.

Tests: `executor/tests/lander.rs` (a write lands and raises with no run asking, the earlier
first; one a run lands first is not landed again; the proof includes the dispatches sent
before; the thread ends with its executor), `executor/tests/overlap_deferred.rs` and
`device_writes.rs` as before. Disproved if the label wait is still under
`DispatchState::dispatch` in the next profile, or the frame does not fall.

**Measured: a small drop, and the hypothesis mostly disproved.**

| Run                 | What                         | Pier 21–40 median | Range      | Load average |
|---------------------|------------------------------|------------------:|------------|-------------:|
| `f2-1-base`         | base                         | 96.0 ms           | 92.1–99.5  | 4.0          |
| `f2-2-stores`       | step 1                       | 96.7 ms           | 91.4–99.9  | about 5      |
| `f2-3-lander`       | steps 1 and 2                | 92.85 ms          | 91.9–96.0  | 5.4          |
| `f2-4-lander-only`  | step 2 (step 1 switched off) | 91.65 ms          | 89.2–92.4  | 2.8          |

Both runs with step 2 ended with the same start-up fault as the base and no other. Step 2
is worth 3 to 4 ms; step 1 adds nothing to it (the 1.2 ms between the last two rows is
inside the windows' spread, and the load differed).

The profile of `f2-3-lander` says why the drop is small. The landing thread waits for a
label to be put off 72% of the time: there is seldom one for it to land, because the submit
thread gets there first. A lane dispatch's ranges do reach the labels, so `land_reached`
waits for their batches as `sections` did: 208 samples, 14 ms a frame (118 for a label's
batch and the runs before it, 50 of those for the recording thread to send the batch; 49
and 32 for the device alone). What step 2 took away is the wait at a buffer's end (3.9 ms)
and the stream's retirement at each landing. The submit thread is still the critical path:
917 of 1,369 samples busy, 735 in draws.

### Step 3: the queue writes a put-off label for a lane dispatch that only reads it

Hypothesis: the 14 ms. The dispatch needs the label's word in memory when the device runs
it, not the label's batch finished when it is recorded. The queue can write the word itself
(`WaveRunner::label`, W3, already does for an end-of-shader label after dispatches): recorded
ahead of the dispatch in its run, it is written after the label's batch, which the queue
runs first, and before the dispatch. So:

- `GuestAccess::queue_pending` (`os`), `Ordered::queue_words` (`executor/deferred_value.rs`):
  the put-off writes that reach a range, with a proof and a 32- or 64-bit value (not a
  clock), are handed to the caller's queue once each and stay put off for the guest and the
  interrupt. Each one's batch is first waited for as far as the recording thread's send
  (`Completion::sent`), never the device.
- `renderer/compute_lane_labels.rs` (`land_reached`): a lane dispatch with no images, whose
  stores are its stored ranges, queues the labels that reach a range it only reads
  (`WaveRunner::label_ahead`); a label that reaches a range it stores to lands first as
  before, since the host's write of it later would undo the store.
- `executor/deferred_shared.rs`: the host's landing of a label the queue wrote too waits
  for no device work: the bytes already hold the word, or are about to.

Test: `executor/tests/lander.rs` (a reader has the word queued once with no wait and the
write stays put off; a refusal, a clock and a host read fall back to landing). Disproved if
`land_reached` still waits in the next profile or the frame does not fall. Step 1 is
measured again with it: with no label wait left, the recorder's drain before a dispatch is
the next wait in line.
