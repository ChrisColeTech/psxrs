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

### Change 3: a queued draw's pipeline resolved once (commit `f9fd3a9b`, reverted)

What it did: the queueing thread (the binding thread's recorder handle) made the draw's
`PipelineKey` and looked it up once under the bank's lock (`Flight::ready_or_queue`, which also
queued a build the bank lacked), and kept the last built pipeline it resolved; a draw whose key
equalled it (every field compared: the key is all a pipeline is made from, so equality is the
check and nothing else makes it stale) took it with no look. The recorder took the resolved
pipeline unless the draw's feedback layouts differed, instead of making the key again and
looking it up again. Tests: `Flight::ready_or_queue` (queued once, nothing while queued or
built, then the value) and two device tests (an equal draw takes the kept pipeline with no
look, a different one is looked up and leaves it; another feedback takes its own pipeline).

Walk `rec-3-resolved` (`build/play/20261212-052519-rec-3-resolved`, `"success": true`, no
trace: the change cannot move the device):

| | base | change 3 |
|---|---:|---:|
| pier windows 22 to 40, median (least, most) | 49.1 (48.6, 51.2) | 49.1 (48.3, 49.5) |
| recorder `pipelines` phase, ms a frame | 1.68 | 0.27 |
| binding thread `binds` phase, ms a frame | 4.35 | 3.80 |
| command thread `bind-waits`, ms a frame | 11.0 | 10.4 |
| busy (sample): binding / recorder / command, ms a frame | 26.4 / 22.7 / 17.9 | 26.3 / 21.6 / 18.7 |

The counters fell where the change acts, and the frame did not: the pier's median is the
base's. By the brief's rule (the target thread **and** the pier shorter) it is reverted
(`7623f144`). The 0.6 ms less of drain a frame is inside the frame's own spread: what the
command thread waits for at a drain is mostly the binding thread's reads.

### Change 1: the batch's encoding off the recorder (commit `4a6df16b`, kept)

**What the brief asked for, and why it can't be built on MoltenVK.** The brief's form, passes
recorded into separate command buffers on a worker pool, needs the Metal encoding to happen
where a buffer is recorded or ended. MoltenVK encodes inside `vkQueueSubmit`, on the
submitting thread, unless `MVK_CONFIG_PREFILL_METAL_COMMAND_BUFFERS` is set. That was built
first: the batch cut into segments after a closed pass, each segment ended on a 3-thread
`gpu-encode` pool, all sent in order in one submit. Every render device test then drew
nothing, and a raw test (one `vkCmdFillBuffer`, a plain submit and fence) showed why:

| prefill setting | `ONE_TIME_SUBMIT\|SIMULTANEOUS_USE` | `ONE_TIME_SUBMIT` | no flags |
|---|---|---|---|
| 0 (none) | written | written | written |
| 1 (deferred encoding) | **nothing** | **nothing** | written |
| 2, 3 (immediate encoding) | written | written | written |

MoltenVK's source at the SDK's commit (`db66022`) explains it.
`MVKDevice::shouldPrefillMTLCommandBuffers` is false on a device with any update-after-bind
feature on, and the kept tables turn `descriptorBindingSampledImageUpdateAfterBind` on. So no
buffer is ever prefilled on this device: styles 2 and 3 "work" because they do nothing. Style
1 also runs `checkDeferredEncoding` at every `vkEndCommandBuffer` without checking for a
prefilled buffer, so a one-time buffer's commands are freed at its end and an empty buffer is
submitted. That is a MoltenVK defect, and it is why the test drew nothing. Encoding cannot
move to the thread that records or ends a buffer here. The segmented form was not committed.

**What was built instead.** A batch's `vkQueueSubmit`, where MoltenVK encodes it, is made on
one `gpu-submit` thread while the recorder records the next batch:

- `Commands::send_ahead`, `resources/command_handoff.rs`;
- `Queue::reserve` and `Queue::submit_reserved`, `queue.rs`.

How the order and the failure paths work:

- The recorder reserves the batch's place in the stream's timeline.
- Every other use of the queue (`ordered`, `with`) waits until the reserved submits before it
  are made. So the host submits in the stream's order, as before, and no submission waits on
  the device for one not yet submitted (Metal can deadlock on that).
- A failed submit is replaced by an empty one that signals the fence and the timeline value,
  so nothing waits for it forever. The failure is reported at the next wait.
- If the thread cannot be reached, the submit is made inline.

The command thread already waited behind the recorder's encoding on the queue lock, so the
order of everything on the queue is unchanged. Test:
`a_batch_sent_ahead_runs_before_the_submissions_after_it` (20 rounds; a batch sent ahead,
then a submission made at once that overwrites half of what it wrote; the words prove the
order).

The render and resources device tests on MoltenVK fail the same five tests as the base
(`147 + 7` failed on the base; `149 + 6` on this, where a timing test that fails on the base
passed). The five are capability asserts (conservative raster, depth clamp control,
unrestricted depth range), `a_draw_samples_its_own_depth_only_read_only` and
`a_store_through_the_srgb_view_is_refused_by_name`. None is about submission.

Walk `rec-1-handoff` (`build/play/20261212-054516-rec-1-handoff`, `"success": true`, with
trace):

| | base | change 1 |
|---|---:|---:|
| pier windows 22 to 40, median (least, most) | 49.1 (48.6, 51.2) | 48.6 (48.1, 50.3) |
| recorder busy (sample), ms a frame | 22.7 | 17.7 |
| `vkQueueSubmit` on the recorder, ms a frame | 6.2 | 0.6 (on `gpu-submit`: 6.2) |
| binding / command thread busy, ms a frame | 26.4 / 17.9 | 27.5 / 17.8 |
| device union, ms a frame (Metal System Trace) | 27.15 | 26.48 |

The recorder is 5 ms a frame shorter and the pier 0.5 ms. The sheet's pier captures (009 to
015) match the base's; 007 and 008 are a cutscene taken at other moments (160 s against
162 s). Kept.

### Change 2: cheaper binds on the recorder (commit `ac1934ce`, reverted)

What the base sample priced, recorder ms a frame:

- `vkUpdateDescriptorSets` 0.69;
- set allocation about 0.5 (`vkAllocateDescriptorSets` 0.18, the arena's 0.33);
- the bind and set calls together about 0.5.

Inside the batch's encoding, the binds' own `encode` is under 0.1 ms: MoltenVK already skips
a Metal bind equal to the last. The most the change could take off the recorder is about
1.5 ms a frame.

Built:

- **Equal binds skipped** (`render/record_binds.rs`). Within a rendering pass a draw binds
  its pipeline, scissor, blend constants, streams and index buffer only when they differ from
  the draw before it. The bound state is held by the open pass, so a new pass binds
  everything again. Every draw pipeline has the same dynamic states, so a pipeline bind leaves
  them as set.
- **Push descriptors** (`render/push_sets.rs`, FLWIN-REF item 7). `VK_KHR_push_descriptor` is
  checked at device creation (`Extras::push_most`). MoltenVK has it: vulkaninfo reports
  `maxPushDescriptors` 287, and the device reported 159. A pipeline layout may hold only one
  pushed set (VUID-VkPipelineLayoutCreateInfo-pSetLayouts-00293). So only the draw's last
  stage set, the pixel set where there is one, was pushed as the draw was recorded. The
  vertex set was still allocated. Without the extension, every set is allocated as before.

Tests: two unit tests of the bound state. The render device tests failed only the base's
five; the sampling compare (`object_compare`) passed with the pixel set pushed.

Walk `rec-2-binds` (`build/play/20261212-055921-rec-2-binds`, `"success": false`): about 15
s in, during the intro, the device was lost. The log reads `Lost VkDevice after
MTLCommandBuffer ... execution failed (code 2): Caused GPU Hang Error
(kIOGPUCommandBufferCallbackErrorHang)`. There are no pier numbers. It fails the gate's
correctness part and is reverted (`3b92e78e`).

Which half hangs was not bisected. The pushed sets are the likelier one: they change how
MoltenVK binds the pixel stage's resources (its push-descriptor path) at the first title
draws. The skipped binds change nothing the device sees but repeated equal state. Even if
the skipped binds were kept alone, the price above puts them under 0.5 ms a frame on a thread
that does not set the frame.

### Final (`3b92e78e`: change 1 kept; changes 2 and 3 reverted)

Walk `rec-final` (`build/play/20261212-060944-rec-final`, `"success": true`, with trace; its
sheet's pier captures match the base's):

| ms a frame | base | final |
|---|---:|---:|
| pier windows 22 to 40, median (least, most) | 49.1 (48.6, 51.2) | 48.4 (48.1, 49.9) |
| binding thread (`gpu-binds`) busy | 26.4 | 27.2 |
| guest render thread busy | 24.9 | 29.8 |
| recorder (`gpu-commands`) busy | 22.7 | 17.5 to 17.9 |
| command thread (`gpu-commands`) busy | 17.9 | 17.5 to 17.9 |
| `gpu-submit` `vkQueueSubmit` | (on the recorder: 6.2) | 5.6 |
| lift-run busy | 16.5 | 16.8 |
| Metal queue dispatch busy | 14.5 | 26.7 |
| device union (Metal System Trace) | 27.15 | 26.67 |

The two `gpu-commands` threads are not told apart by name in the sample: both are 17.5 to
17.9. The recorder is the one under `record_overlapped` (14.8 ms inclusive).

The frame is still set by the command thread's drains on the binding thread's reads, which are
not this wave's (the device-buffer wave). The guest render thread's busy share rose. It is
sampled busy whatever it does, and with the recorder shorter it waits less; its own code is
WP6's. The Metal queue's dispatch share is a sample share of a thread sampled in fewer
windows (670 against 1,322), not comparable as ms.

