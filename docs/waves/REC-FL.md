# REC-FL: WP3, the CPU threads that set the pier frame (recorder work and binds)

Worktree `/Users/chris/Projects/psxrs-rec`, branch `rec` from `macos` at `4ff19922`. Title
CUSA00575 (inFAMOUS First Light), `lift` backend on MoltenVK, M2 Ultra. Owned: the renderer's
recorder and its device side (`crates/gpu/src/services/renderer/recorder*.rs`, `binds.rs`,
`platform/render/`), their tests, this doc. Not owned: the binding thread's reads (the
device-buffer wave on `gameplay-60fps`), the GPU kernels (WP4), the guest's code (WP6).

## Gate (docs/18, WP3)

"lower on-CPU work on the measured thread plus scene-matched frame benefit; correct
depth/stencil/aspect/format/layer behavior; resource lifetime bounded. If sampled overhead
does not reproduce in counters/microbenchmarks, do not optimize a sampling-skid artifact."

Each change is one commit, checked by one walk: pier windows 22 to 40 median, the target
thread's busy ms a frame, the GPU frame from one trace when the change could move it, the
capture sheet against the base's. Kept when the target thread and the pier frame are shorter
and the picture unchanged; otherwise reverted with its numbers recorded here.

## How it is measured

- `scripts/play.py firstlight-walk` under the machine lock (scratch `rec/walk.sh`): the pier
  median is windows 22 to 40 of `lift progress graphics:`.
- Threads' busy ms a frame: `sample <pid> 5` at harness time 300 s (the pier); a thread's busy
  samples are those whose innermost frame is not a blocking call (`__psynch_cvwait`,
  `semaphore_wait_trap`, `mach_msg2_trap`, `__ulock_wait`, `kevent` and the like), times the
  pier's median frame (scratch `rec/busy.py`). Sampling skid on the clock reads is known
  (FPS-FL); the renderer's phase rows (`lift progress renderer:`) are the counters that
  have to agree.
- GPU frame: one Metal System Trace of 4 s at 345 s, `metal-gpu-intervals` by encoder, frames
  cut at the lighting dispatch (scratch `rec/enc.py`, DEV6-FL's).

## Plan (order set by step 0)

0. One walk on the base: each thread's busy ms a pier frame (the game's render thread, the
   command thread, the binding thread, the recorder thread, the submit thread).
1. **The recorder on several threads**: independent render passes recorded into their own
   command buffers on a small fixed pool of workers, submitted in the original order, the
   barriers and pass order unchanged; each worker's pools bounded.
2. **Cheaper binds on the recorder**: a bind equal to what the command buffer already has
   bound is skipped (pipeline, descriptor sets, vertex and index buffers, scissor, blend
   constants); push descriptors where MoltenVK offers `VK_KHR_push_descriptor`, checked at
   device creation, the current path kept where it is absent.
3. **Resolved state kept between frames** for draws whose inputs did not change (same
   program, same descriptor words, no write-watch hit), by explicit generation.

Files expected: `platform/render/record_draw.rs`, `record.rs`, `batch.rs`, `flight.rs`,
`sets.rs`, `objects.rs`, `descriptor_*.rs`, `platform/driver_settings.rs`,
`platform/context*.rs` (capabilities), `renderer/recorder*.rs`, their tests.

## Steps

### Step 0: the base, thread by thread (walk `rec-0-base`, binary and image from `4ff19922`)

Run `build/play/20261212-051104-rec-0-base`, `"success": true`. Load 6.2 at 300 s (the player
302% of a core, a browser 84%, WindowServer 46%). Pier windows 22 to 40: median **49.1 ms**
(48.6 to 51.2). One trace at 345 s, 81 whole frames: the device busy **27.15 ms** a frame
(render passes 14.49, the two large dispatches 6.34, the lighting lane 3.54, image copies 3.07,
other dispatches 2.01).

`sample` at 300 s, 5 s, 1,347 samples a thread (one sample is 0.036 ms of a 49.1 ms frame):

| Thread | busy ms a frame | waiting, ms a frame (on what) |
|---|---:|---|
| command thread (`gpu-commands`, `Host::submit_ahead`: also the submit thread on this host) | 17.9 | 14.3 drains for the binding thread (`reads_done`), 2.5 the recorder sending (`queue_pending`), 2.3 the recorder's drain before a dispatch (`live_reads::before_dispatch`), 1.0 its `finish`, 4.9 fences, 1.8 wave runs (`before_host`), 1.5 room in the binding queue; idle 0.6 |
| binding thread (`gpu-binds`) | **26.4** | idle 19.4, wave runs 1.8 |
| recorder (`gpu-commands`, the second) | 22.7 | idle 22.3, fences 2.2 |
| the game's render thread (lifted, `guest_start`) | 24.9 | |
| the game's main thread (`lift-run`) | 16.5 | |
| Metal's queue dispatch (`com.Metal.CommandQueueDispatch`) | 14.5 | |

The renderer's own rows over a pier window agree: 1,420 draws a frame; `bind-waits` 11.0 ms a
frame, `binds` 4.35 ms a frame, `batches` 4.1 ms.

What sets the frame: **the command thread is the only thread with no idle time** (17.9 busy +
30.6 waiting of 49.1). No thread is busy more than 54% of the frame, and the game's render
thread (24.9 ms) does not set it. The command thread's largest wait is the binding thread
(14.3 ms): the binding thread's work at each drain is on the frame's path. Of the binding
thread's 26.4 ms, the reads are 15.2 (not this wave's: the device-buffer wave) and the
recorder's queueing 4.3 (`Recorder::record`: the pipeline's key and ask 1.5, the job's queue
and wake 1.5, the targets' note). The recorder is 22.7 ms busy and idle as long: its work is on
the frame's path only where the command thread waits for it (5.8 ms: sends, the drain before a
dispatch, `finish`). Its time: the draw's objects 11.4 ms (descriptor writes, draw memory,
textures, the pipeline's take 0.95, clock reads 2.5), MoltenVK's encoding in `vkQueueSubmit`
6.2 ms (`MVKCommandEncoder::encode`: render encoders 1.9, blits 1.0, draw state), the draw's
commands 1.6, targets ensured 1.5.

Order from this: **change 3 first** (the pipeline resolved once, as the draw is queued, and kept
for the draws after it: the only one of the three that shortens the binding thread), then
change 1 (the recorder's encoding on workers), then change 2 (binds on the recorder).
