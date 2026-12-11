# FPS-FL: inFAMOUS First Light's pier at 60 fps

Worktree `/Users/chris/Projects/psxrs-fps`, branch `fps-dispatch` from 4d6d4db0 (`macos`
4a653e77 plus the unverified checkpoint a640230a). Title CUSA00575
(`/Users/chris/Projects/psxrs/games/FirstLight/FirstLight_data`), `lift` backend, MoltenVK,
M2 Ultra. The picture is wave GFX2-FL's; this wave must not change it.

## The order, as given

1. The pier scene at about 60 fps (16.7 ms a frame); it is at about 125 ms.
2. Committed source changes, each locked by a test, each with the pier's median frame time
   measured before and after by `scripts/play.py firstlight-walk`.
3. Every step that lands shows a measured drop; no speedup claimed that the run files don't show.
4. The picture does not change (pier captures against `build/play/20261211-110531-g15-walk`).
5. The checkpoint a640230a is verified and kept, fixed or reverted.
6. No stubs, no skipped work, no dropped draws or dispatches, no lower resolution.

## Plan

1. Baseline walk of the base build with a CPU profile at the pier (`sample <pid> 5`), so the
   submit thread's 125 ms is named by function and not by our own timers.
2. The largest item the profile names is fixed first (the brief's first hypothesis: the GDS
   transfers' full waits are the 33 ms of DMA packets a frame; disproved if the profile puts the
   DMA time elsewhere).
3. After each landed step: the progress lines and the profile say what the rest is made of, and
   the largest item is next.

## How it is measured

`scripts/play.py firstlight-walk`, 660 s; `lift progress graphics:` lines are 10 s windows. The
pier is the flat stretch after the 35 ms menu windows; the same windows are compared between
runs. Each run records `uptime` and the top CPU users in `build/s1fl/<label>/load.txt`. The CPU
profile is `sample` at harness time 340 s and 405 s.

## Baseline (run `build/play/20261211-112102-fl0-base`, base build 4d6d4db0)

Machine: load averages 10.9 at the start and 5.3 at the pier; `StorageManagementService` 95% and
a Chrome renderer 65–85% of a core throughout (the owner's). Median frame time of each 10 s
window, by window number: menu 35 ms (7–12); pier 13–44; street 45–48 (about 470 ms).

Pier windows 17–29 and 32–40: 121, 126, 135, 136, 130, 122, 134, 134, 134, 134, 135, 133, 133,
130, 131, 135, 133, 131, 132, 133, 133, 131. **Median of those: 133 ms** (windows 30 and 31 are
the camera turn's load, 288 and 263 ms). `g15-walk` (4a653e77, another load) had 120–130 ms in
the same windows.

### What the 133 ms is made of (CPU profile, `sample <pid> 5` at 340 s)

The frame is the guest's submit thread (`gpu-commands`, `Host::submit_ahead`): 1560 of its 1586
samples are inside a submit, so one frame is about 40 samples and one sample is 3.3 ms a frame.

| Where the submit thread is | Samples | ms a frame |
|---|---|---|
| `Renderer::draw` (preparing about 1560 draws) | 588 | 49 |
| of that: reading the clock for our own timers (`mach_absolute_time`) | 129 | 11 |
| of that: `getenv` in `stream_trace::described`, once a stream | 27 | 2 |
| `Recorder::finish` waiting (a GDS DMA's `gds_read`/`gds_write`) | 324 | 27 |
| compute texels: 182 MB read (72) and compared (138) each frame | 210 | 17 |
| wave stream retired in `run_lane` (lane parts full) | 82 | 7 |
| wave stream retired at a label's landing | 43 | 4 |
| wave stream retired by `gds_read` | 36 | 3 |
| wave stream retired after a wave-model image dispatch | 24 | 2 |
| `Recorder::device` drained for an image dispatch | 44 | 4 |

The recorder's thread (the other `gpu-commands`) is busy half the time: 374 samples recording
draws, 234 in `send` (125 of them waiting for an older batch's fence in `retire_ready`, 91 in
`vkQueueSubmit`), 166 in `finish` waiting for the device.

So the brief's first hypothesis holds: the DMA timer's 20 ms a frame is not 1,450 packets of
14 µs, it is one or two GDS transfers a frame that each wait for the recorder to record and
submit everything queued and then for the device to finish it. `dma_data` itself does not
appear in the profile. The measured-timer lines agree: `81 wait` batches a window (one a frame,
`Flush::Wait`) and `gds` is the second retirement cause.

Retirement causes over the whole run (`PSXRS_DIAG_RETIRES=1`): label landing 6178, gds 5672,
lane parts full 5068, wave alone 2874, host write 1092, host read 115.

The timers that make the progress lines cost about a tenth of the frame while
`PSXRS_LIFT_PROGRESS` is set (the harness sets it); a play session without it does not pay that.

## Steps

### Step 1: a changed compute texture is re-read by its written pages only

Hypothesis: the 182 MB surface a lane dispatch samples is read whole and compared every frame
(`texels 648 uses 567 skips 14778630144 bytes-read` a window) because the write watch reports the
range changed; the kept bytes are equal every time (the cache answers the same levels). Reading
only the ranges written since the kept bytes' look (`GuestAccess::written_since`, as
`kept_patch.rs` does for the draws) removes the read and the compare. Disproved if the written
ranges cover most of the surface each frame (the `bytes-read` count of the next run says).

Files: `crates/gpu/src/services/renderer/wave_texel_patch.rs` (new), `wave_texels.rs`.
Tests (`renderer/tests/wave_texel_patch.rs`, five): a written page read alone and equal keeps
the same levels (fails before: the surface was read whole); a differing page makes new levels
from one page; memory that can't place its writes is read whole; a failed re-read lets the entry
go.

### Step 2: a DMA transfer into or out of the GDS is made by the queue

Hypothesis: see the profile above; 27 + 3 ms a frame. The guest's packets (docs/waves/M7.md
§22.1) fill 512 bytes at GDS 0x404 and copy the counters at 0x404 and 0x408 back to memory
after the draws that append. Recorded into the wave stream's open run (`cmd_fill_buffer`,
`cmd_copy_buffer` between the GDS and the imported guest memory), they keep their order with
the dispatches; the draws before them that bind the GDS are submitted first (the recorder is
drained, the device is not waited for), and a copy's target is a queued write, so a host read of
it waits (`WaveFlight::before_host`). What the device can't make (a fill off the dword, memory
no one import holds, GDS to GDS, a register) goes the old way.

Files: `executor/renderer.rs` (`QueuedWrite::Gds`, `GdsWrite`), `executor/memory_queued.rs`,
`executor/operation.rs`, `executor/transfers.rs` (diagnostic line), `platform/wave_gds.rs`
(new), `platform/gds.rs` (the buffer is a transfer source too), `renderer/gds_order.rs` (new),
`renderer/execution.rs`, `renderer/compute_wave_writes.rs`.
Tests: `executor/tests/memory_queued.rs` (the packet forms), `executor/tests/gds_queued.rs`
(a taken transfer finishes nothing and the host neither reads the GDS nor writes memory; a
refused one goes the old way), device tests `platform/tests/wave_gds.rs` (fill, copy in and copy
out land in order with no wait; a host read of the target and a host write of the source wait;
refusals record nothing).

### Step 3: `PSXRS_DIAG_STREAM_REACH` is read once

`stream_trace::described` read the environment for every vertex stream of every draw (27
samples, 2 ms a frame). Read once now; test: the setting's parse.

### Step 4: a host read with nothing in flight takes no lock

`WaveFlight::before_host` is asked before every read of a descriptor word (3.2 million times a
10 s window), and each took the stream's lock inside a timer. The flight now keeps an atomic
flag, set while the lock is held and left as `in_flight()` when it is let go; with it clear the
question is one load. Tests (`platform/tests/wave_flight.rs`): the question is answered while
another thread holds the stream's lock (fails before: it waited for the lock); on the device,
the flag is set from a run's first command until it is retired.

### Steps 1–4 measured (run `build/play/20261211-115703-fl1-steps14`)

Machine: load averages 13.6 at the start (a build had just ended), 4.6 at the pier; the same
two owner processes as the baseline. The four steps were built and run together, so the drop
is theirs together.

| | baseline `fl0-base` | `fl1-steps14` |
|---|---|---|
| pier, steady windows, median of the windows' medians | 133 ms | **122 ms** |
| compute texels, a 10 s window | 700 ms, 13.5 GB read | 1.9 ms, 1.2 MB read |
| DMA packets, a window | 1,746 ms | 192 ms |
| `wait` batches (a GDS transfer finishing the draws) | 74 | 0 |
| host-read questions that took the lock | 3.2 M | 2.0 M |

Steady pier windows of `fl1` (21–33, 35–38): 123, 131, 124, 117, 119, 120, 122, 122, 122, 122,
122, 123, 120, 122, 124, 125, 124. The GDS transfers queued over the run: 3,671 fills and 3,764
copies out (`lift gds dma queued` lines), none refused. Picture: the 24 captures are the same
scenes as `g15-walk`'s (016-pier compared side by side: same lighting, bloom and prompt; the
frames differ by the camera's and the hair's motion only).

Two things the run shows that are not the pier's steady state:

- The level's load (windows 15–19) took five windows at 220–770 ms a frame against the
  baseline's two at 150–310 ms. Every CPU timer there is two to three times its baseline cost a
  draw (prepare 45 µs against 15 µs), the guest's own render thread was 84% busy, and the
  machine's load average was 13.6. Not explained; the next run says whether it repeats.
- The game's own event that the baseline had in windows 30–31 (five live-read batches a frame,
  250–290 ms) came in windows 39–42, and the walk's street view (windows 43–46) was 320 ms
  against 470 ms. Windows are compared by what the game is doing, not by number.

### What the 122 ms is made of (profile of `fl1` at 340 s; 39.6 samples a frame)

The time the texel read and the GDS waits gave back went mostly into the next wait: the frame
is bound by the device, not by those two CPU costs.

| Where the submit thread is | Samples | ms a frame |
|---|---|---|
| busy in `Renderer::draw` (1,535 draws) | 512 | 39 |
| busy in `Renderer::dispatch` | 182 | 14 |
| busy queueing draws to the recorder | 111 | 9 |
| **waiting: `Recorder::finish` for a draw that reads guest memory live** (once a frame) | 451 | 35 |
| waiting: wave stream retired in a lane dispatch | 104 | 8 |
| waiting: `Recorder::device` drained for a dispatch | 55 | 4 |
| waiting: wave stream retired at a label's landing | 46 | 4 |
| waiting: wave stream retired after a wave-model dispatch | 26 | 2 |
| waiting: recorder drained to record a draw | 22 | 2 |
| waiting: a GDS transfer taking back the oldest run | 18 | 1 |

The device's own time in a window is 6.6 s of 10 s (3,186 buffer-end batches 3.8 s, 2,372 wave
runs 2.0 s): 56 draw batches and 31 wave runs a frame, 176 render passes a frame (64 because a
batch began, 54 for a part copy, 53 for other attachments).

**A second bound, outside the GPU crate.** The guest's own render thread (the one that builds
the command buffers) is busy 60% of the wall clock at the pier in both runs: 73 ms of lifted
code a frame (579 samples in `f_…` functions, 316 in the lift runtime's `lx_add_ps128`,
`lx_vec_move`, `lx_mul_ps128`, `lx_round_mode` and the like). The submit thread's 122 ms is the
longer of the two today; below about 73 ms the frame is the translator's code, not the GPU's.

### Step 5: a submission's buffers share their batches

Hypothesis: 41 of the 56 batches a frame end only because a command buffer ended
(`Flush::BufferEnd`); a submission is about 12 buffers, run one after another with nothing
between them that the guest can see. Each end closes the render pass (a tile GPU stores and
reloads every attachment), submits a command buffer and sends the wave stream's run. Only the
last buffer of a submission needs to send. Expected: fewer batches, passes and wave runs;
disproved if the device's time a frame does not fall.

Files: `executor/pair.rs` (`run_one`), `executor/mod.rs`, `executor/renderer.rs` (`finished`),
`submission.rs`. Test (`tests/overlap_carry.rs`): three buffers of a submission send once, at
the last; an end-of-pipe write in an earlier one still sends for its proof and lands when its
batch is done; a buffer run by itself sends.

### Step 6: a host write waits for a live-read draw only where the draw reads

Hypothesis: the 35 ms a frame above. A draw that binds guest memory itself (`Bound::Guest`)
reads it when it runs, so any host write of guest memory finished every draw first
(`Flush::LiveRead`, once a frame, waiting for the whole backlog). The write is a 4-byte copy
out of the GDS or a data write; the draws read their own buffers. The renderer now keeps the
guest ranges the unfinished draws read (`renderer/live_reads.rs`, merged intervals) and the
executor says where it writes: only an overlap finishes. Disproved if the `live read` batches
stay at one a frame (the write is into a buffer a draw reads).

Files: `renderer/live_reads.rs` (new), `renderer/guest_range.rs` (the range's guest address),
`renderer/bound.rs`, `renderer/execution.rs`, `executor/renderer.rs` and `operation.rs`
(`guest_writing(written)`), `submission.rs`. Tests: `live_reads.rs` (a write waits only where a
draw reads; past the most ranges kept every write waits), `executor/tests/gds_queued.rs` (the
executor names the range of a copy out of the GDS and of a data write).

### Step 7: a label lands after the runs begun before it, not after every run

Hypothesis: 4 ms a frame. A put-off label's landing retired the whole wave stream
(`label landing`, 3,013 retirements in `fl1`). The stream numbered its runs; a label
remembered how many had begun when it was put off, and its landing waited for those only.

**Reverted, not landed.** In `fl2` the `label landing` retirements were 56 a window, as in
`fl1` (54): at the pier no run begins between a label being put off and its landing, so the
whole stream is what the label waits for either way. The code is not in the tree.

### Steps 5–7 measured (run `build/play/20261211-122632-fl2-steps57`)

Load average 8.7 at the start, 5.7 at the pier (a system storage scan at 96% of a core and a
browser at 83% beside the game). Steady pier windows 23–33 and 35–40: median **127 ms**
(125.7–131.2), against 122 ms in `fl1`: no drop, 5 ms worse.

| A pier window (10 s)            | `fl1` w26 | `fl2` w24 |
|---------------------------------|----------:|----------:|
| batches                         | 4,787     | 2,125     |
| batches ended `buffer end`      | 3,521     | 0         |
| batches ended `live read`       | 342       | 156       |
| DMA timer                       | 2,973 ms  | 50 ms     |
| packet runs timer               | 2,657 ms  | 3,871 ms  |
| recorder drains                 | 420       | 32,459    |
| recorder drain time             | 1,626 ms  | 2,756 ms  |
| batch waits                     | 4,631 ms  | 3,763 ms  |

Step 5 did what it said (the batches halved) and step 6 halved the `live read` batches, but
step 6 as built made each dispatch after a live-read draw send the draws and wait for the
recorder again: `send_live_reads` asked whether any such draw was unfinished, and now they
stay unfinished for the whole frame. 416 sends a frame, 1.1 s of a window. Step 10 is the fix.

What the frame is made of now (profile of `fl2` at 340 s): the guest's render thread runs
lifted code for 67% of the time (85 ms a frame) and waits on an event flag for the GPU for the
other 33% (41 ms). The submit thread is 59% busy. So the frame is the guest's 85 ms plus what
is left of the GPU's work when the guest has finished: both are worked on below, and the
guest's own time is now the larger part.

### Step 8: the renderer's own maps hash without SipHash

Hypothesis: 7 ms of submit-thread time a frame (SipHash under `Kept` and `Flight`, several
look-ups a draw). `services/key_hash.rs` (`KeyMap`, a rotate, exclusive or and multiply a
word); `kept.rs` and `single_flight.rs` use it. Tests in `key_hash.rs` (equal keys alike,
page-apart addresses spread over index and tag bits, a map finds what was put in).

### Step 9: the lane's pool and rings hold a frame

Hypothesis: 8 ms a frame. A lane dispatch's descriptor set and scratch copy are freed only at
a settle with nothing in flight; 256 sets and 32 MiB of scratch both ran out at the pier
(`lane sets full` and `lane rings full`: 14 and 60 more retirements between two counts in
`fl2`, against 341 for `runs all in flight`), each a wait for the whole stream. The pool now
holds a set for every dispatch the stream's runs hold (4,096 with step 12's sixteen runs),
the scratch ring 128 MiB, the word ring 4 MiB, and the count names which ring was full.
Files: `platform/wave_lane_parts.rs`, `wave_lane.rs`; tests `platform/tests/wave_lane_parts.rs`.
Disproved if the two causes do not fall in the next run's counts.

### Step 10: a dispatch sends the live-read draws once

The fix for step 6's cost above: `LiveReads::unsent` is set by a draw that reads guest
memory and cleared when a dispatch sends, so the next dispatch sends nothing until another
such draw is recorded; the ranges stay for host writes. Test in `renderer/live_reads.rs`.
Expected: recorder drains back near 420 a window.

### Step 12: sixteen wave runs in flight, not four

Hypothesis: the `wave settles` timer is the submit thread's largest wait (1.3 s of a 10 s
window, 17 ms a frame) and `runs all in flight` its commonest cause (341 between two counts
in `fl2`, four a frame): a run is sent at each batch's end, 27 a frame, and with four owned
the thread stops for the oldest. `RUNS` is 16 (the params ring and the lane's pool grow with
it). Disproved if the cause's count or the timer does not fall. Measured with steps 8–10.

### Step 13: the process is not napped when its window is covered

Run `build/play/20261211-124818-fl3-unsent-lane-hash` (steps 8–10 and 12) fell to 195 ms a
frame from window 16 on. Every unit of CPU work cost two to three times as much there (a
free lock with its timer 62 ns against 31 ns, a command read 3.1 µs against 1.1 µs), and
`ps -M` on the running game showed every thread at priority `4T`: the background band,
throttled. macOS naps an application whose window is covered or that is not active, and the
game had never told it otherwise. The same doubling marks stretches of every earlier run
(`fl0` windows 45–49, `fl1` 15–20 and 39–46, `fl2` 41–49, and the reference
`20261211-110531-g15-walk` 6–17 and 36–50): what was taken above for a heavier scene at 250–
400 ms a frame was the nap. The steady pier windows compared so far were not napped (31 ns).

Fix: `psxrs_stay_awake` (`crates/front/adapter/appkit.m`), called when the application is
made, begins an `NSProcessInfo` activity (user initiated, latency critical, idle system sleep
still allowed) and holds it for the life of the process. Test:
`crates/front/src/services/platform/tests/awake.rs` (the activity is held, and held once).
Proved only by a run: no window of the next runs may show the doubled unit costs, and
`ps -M` at the pier must not show `4T` (recorded in each run's `load.txt`).

In `fl3` only windows 13 and 15 were at the pier and not napped: medians 92 ms and 117 ms,
against 120 ms and 165 ms for the same windows of `fl2`. Not a result yet.

### Steps 8–10, 12 and 13 measured (run `build/play/20261211-131029-fl5-awake-oldimage`)

The binary with steps 1–6, 8–10, 12 and 13, on the main tree's game image. Load average 4.6
at the start, 5.6 at the pier (the storage scan at 97% of a core, a remote-desktop client at
59%). No window of the run shows the nap's doubled unit costs (28–32 ns a free lock in every
level window), and `ps -M` at the pier shows the threads at priority 46, not 4.

Steady pier windows 23–33: median **94.8 ms** (94.0–96.3), against 127 ms in `fl2`: 32 ms
less. The game now makes two submits a frame at the pier, not five (it did so in `fl3` too,
from the level's first window on); the draws a frame are the same (1,415).

The steps' own counts: no retirement for a full lane pool or ring in the whole run (step 9),
`runs all in flight` 268 and not growing over the pier, where `fl2` added 341 between two
counts (step 12), 817 recorder drains in a window, where `fl2` had 32,459 (step 10), and the
`wave settles` timer 749 ms a window against 1,315 ms. What still retires the stream at the
pier: a label landing and a wave-model dispatch alone.

### Step 11 measured (run `build/play/20261211-130158-fl4-awake-translator`)

The same binary on the image rebuilt in this worktree (`games/FirstLight`, 4 min 19 s). Load
average 9.4 at the start (the image build before it), 5.0 at the pier. Steady pier windows
23–33: median **94.5 ms** (93.9–94.9); windows 35–40: 92.8 ms. **No drop in the frame**: it
is bound by the submit thread now, not the guest. What the change does show, from the two
runs' profiles at 340 s: the guest's render thread is busy 44.7% of the time on the new image
(42 ms a frame) against 74.7% on the old (71 ms a frame); the image has no out-of-line
`lx_vec_move` left (98 copies before) and is 7% larger. The guest's floor is 42 ms, not 71.

The walk's last windows (42–49, the street: 3,550 draws a frame) were 156–164 ms and not
napped; in `fl1` and `fl2` the same windows were napped at 320–370 ms.

### What the 94.5 ms is made of (profile of `fl4` at 340 s; 27.3 samples a frame)

The submit thread (`gpu-commands`) is 64% busy and is the frame's bound:

| Part of the submit thread                                  | ms a frame |
|------------------------------------------------------------|-----------:|
| Draw packets, CPU (1,415 draws, 34 µs each)                | 47.8       |
| of that, reading the clock for the detailed timers         | 13.7       |
| Dispatches: waiting for put-off labels' batches (`sections`)| 10.1      |
| Dispatches: waiting for the recorder (`send_live_reads`)   | 10.2       |
| Dispatches: wave stream retirements                        | 2.0        |
| Dispatches: CPU                                            | 6.5        |
| `Recorder::finish`                                         | 2.2        |
| Other (packet reads, present, idle)                        | 15.5       |

The clock reads are the detailed timers `PSXRS_LIFT_PROGRESS` turns on (785,000 timed spans a
second): the walk pays them, a player does not. `PSXRS_DIAG_PLAIN_PROGRESS=1` leaves them off
so a run can say what they cost.

**The profile overstates them.** Run `build/play/20261211-132826-fl7-plain-progress` (the
binary of `fl6`, timers off, load average 5.4 at the start): steady pier windows 23–32 median
100.4 ms against `fl6`'s 103.7 ms with them on. The timers cost 3.3 ms a frame, not 13.7:
the sampler charges the clock's instruction with work before it. So the walk's medians are
about 3 ms above a player's, and a cheaper clock is not the next step.

### Step 14: a lane dispatch lands only the labels its ranges reach

Hypothesis: the 10.1 ms above. Each lane dispatch asked for guest memory's sections, and
that lands every put-off label first, each a wait for its batch on the device. A lane
dispatch reads and writes only the ranges it binds: it now takes the sections with no label
landed and lands the labels within 256 bytes of its ranges (`renderer/compute_lane_labels.rs`,
`compute_lane.rs`, `compute_lane_run.rs`); the wave model, which reads by any address, still
lands them all. Tests: `renderer/tests/compute_lane_labels.rs`, and
`executor/tests/overlap_deferred.rs` (no bytes asked lands nothing). Disproved if the label
wait under `DispatchState::dispatch` is still in the next profile.

**Disproved and reverted** (run `build/play/20261211-132004-fl6-lane-labels`, new image, load
average 5 at the pier, no napped window): steady pier windows 23–30 median **103.7 ms**
(100.6–104.6), 9 ms worse than `fl4`. The wait was doing the guest's work: a label that lands
raises the end-of-pipe interrupt the guest's render thread is waiting for, and a label lands
only when the submit thread asks (`Ordered::through`, or `land_done` at a buffer's end for
those already done). Without the dispatches' wait fewer labels had landed by the end of a
buffer, and the guest was released later. So the label's time to land is in the frame, and
the next step there is to land a label when its batch is done on the device, on a thread of
its own, not when the submit thread next asks; that needs the interrupts raised from outside
the run, which is not built here. The code is not in the tree.

### Step 11: packed float32 and vector moves at the call site (translator)

Hypothesis: 15–20 ms of the guest thread's 85 ms. In the `fl2` profile 251 of its 1,031 busy
samples are in out-of-line helpers: `lx_vec_move` 107, `lx_add_ps128` 79, `lx_mul_ps128` 56,
`lx_sub_ps128` 9 (and `lx_round_mode` 25, `lx_fp32` 23 under them). `lx_vec_move` is now
always inlined (its registers and width are constants at the call), and a 16-byte packed
add, subtract, multiply or divide takes `LX_PS`: `lx_normal_ps` at the call site on the
registers, in the guest's nearest mode, the helper for anything else (as `LX_SS` does for the
scalar forms). Files: `crates/translator/src/c_simd.rs`, `c_arm64_fp.rs`, `simd_core.rs`.
Tests: `tests/arm64_vec_cases.c` (the call-site form against independent scalar lanes, values
and MXCSR flags, register and memory operand, 16 modes), `tests/core.rs`,
`tests/simd_generated_c.rs`. Needs the game image rebuilt (in this worktree,
`games/FirstLight`); measured on the same binary against the main tree's image.

## Where it stands

| Run (steady pier windows, none napped)          | Tree                               | Median  |
|-------------------------------------------------|------------------------------------|--------:|
| `20261211-112102-fl0-base`                      | base 4d6d4db0                      | 133 ms  |
| `20261211-115703-fl1-steps14`                   | steps 1–4                          | 122 ms  |
| `20261211-122632-fl2-steps57`                   | + steps 5–7 (6 with its fault)     | 127 ms  |
| `20261211-131029-fl5-awake-oldimage`            | + steps 8–10, 12, 13; 7 reverted   | 94.8 ms |
| `20261211-130158-fl4-awake-translator`          | the same binary, image of step 11  | 94.5 ms |
| `20261211-132004-fl6-lane-labels`               | + step 14 (reverted after it)      | 103.7 ms|
| `20261211-132826-fl7-plain-progress`            | as `fl6`, detailed timers off      | 100.4 ms|

The pier is at 94.5 ms, not 16.7 ms. The walk's last windows (the street) went from 320–370
ms, napped, to 156–164 ms.

The WIP of a640230a: part (b) is step 3 and is kept with its test. Part (a), `oldest` taking
back only the oldest run, is kept, counted under `runs all in flight` and locked by the device
test `platform/tests/wave_stream_oldest.rs`; with sixteen runs it is reached 268 times in a
whole walk, so it has no measurable part in the pier's frame and was not compared by itself
(`PSXRS_DIAG_RUNS_WHOLE=1` is there for that).

What bounds the frame now, largest first:

1. The submit thread's own work on draws: 34 µs a draw, 1,415 draws, 45 ms a frame after
   the timers' 3 ms. It is spread thin (looking up reads, programs and pipelines, describing
   streams and bindings, queueing for the recorder); no single function is above 3 ms. Two
   ways down: do less per draw when its state repeats the last draw's, or split the work
   over two threads.
2. The submit thread's waits in dispatches: 10 ms for the recorder to submit the draws that
   read guest memory live before a dispatch that may write it, 10 ms for labels' batches.
   The first goes when a wave run is closed where it is and submitted by the recorder in the
   queue's order, so nothing waits for the recorder. The second is the guest's own wait
   (step 14): a label should land when its batch is done, from a thread of its own.
3. The guest's render thread, 42 ms a frame on the rebuilt image (71 ms on the old one): the
   floor under everything above.
4. The device: 48 ms of work a frame, one submission after another on the queue's timeline.
