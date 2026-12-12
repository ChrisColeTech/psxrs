# FEED-FL: WP2, prove a batch by its own timeline value; the image dispatch off the command thread

Worktree `/Users/chris/Projects/psxrs-feed`, branch `feed` from `macos` at `04819695` (WAIT-FL
merged). Title CUSA00575 (inFAMOUS First Light), `lift` backend on MoltenVK, M2 Ultra. Owned: the
submit thread and its joins (`platform/resources/command_joined.rs`, `command_handoff.rs`,
`command_submit.rs`, `commands.rs`, `completion.rs`, `fence_state.rs`), the render flight's
retirement (`platform/render/flight.rs`), the wave stream's retirement
(`platform/wave_stream_retire.rs`), the image wave dispatch's path (`renderer/execution.rs`,
`compute.rs`, `compute_wave*.rs`, `binds.rs`, `recorder*.rs`), their tests, this doc.

## Gate (docs/18, WP2)

"same labels/interrupts, `WAIT_REG_MEM` results, CPU/GPU coherency and shutdown; no premature
reuse, no new fault or image difference; interleaved A/B reduces the identified critical-path
interval and improves or preserves scene-matched frame distribution."

Falsifier: "capacity increases merely grow residency/input latency, or waits move elsewhere
without throughput improvement. Stop increasing limits; fix the consumer/dependency instead."

## Where it starts (WAIT-FL's final, `c2577dec`, merged as `04819695`)

Pier 43.8 ms (43.0 to 45.6), GPU about 28 ms a frame, device idle 16.4 ms a frame, 21.5
`vkQueueSubmit` calls a frame; `batch-waits` 13.8 ms a frame (24 a frame), `bind-waits` 7.2 ms a
frame, of which the image dispatch's drain is 4.6 ms (two a frame of about 497 draws).

## How it is measured

- One walk per change, `scripts/play.py firstlight-walk` with `PSXRS_DIAG_GPU_GAPS=1`, under the
  machine lock, from this worktree's own `target/` and image (`games/FirstLight`, built once from
  the base binary; no change here touches the translator). Each walk is stopped by PID once
  `lift progress graphics:` window 41 is written.
- Pier: windows 22 to 40, median of the windows' median frame times. Over the same windows, a
  frame's `batch-waits` and `bind-waits` (phase rows), `vkQueueSubmit` calls and the device's
  busy and idle time (the gap line).
- Picture: `016-pier.png` against the first walk's (the old wait worktree is gone).

## Plan

1. **A joined batch proved by its own timeline value; the group's fence only before reuse.**
   The submit thread's join (`command_joined.rs`) sends each reserved submission as its own
   `VkSubmitInfo` of the one `vkQueueSubmit`: each waits for the value before it and signals its
   own, the last one also the fence. A waiter for a batch's results (`Done::wait`, `wait_sent`)
   waits for that value on the timeline, not for the batches joined after it or for MoltenVK's
   completion handlers. The fence (the group's) is waited where the command buffer, its
   timestamp queries or a query pool is reused or destroyed: `Commands::begin`, its drop, and a
   render slot whose draws hold queries. The timestamps are read there, after the fence, and
   counted for the reason the batch ended (the read is the same, exact one as before; MoltenVK
   fills a timestamp pool from its completion handler, after the timeline). `vkCmdCopyQueryPool
   Results` was not chosen: on MoltenVK a counter pool is resolved by a blit in the same
   command buffer, whose samples at stage boundaries are not proved complete there.
2. **The image wave dispatch recorded off the command thread.** Today a wave-model dispatch
   with images drains both binding stages and then the recorder on the command thread before
   it runs (4.6 ms a frame). It goes instead in stream order behind the draws already handed
   off, as a draw does; its guest reads are made where a draw's are, so they see every write
   ordered before it, and nothing on the command thread waits for it until it next needs the
   wave runner or the device.
3. **The largest remaining interval** the walk after 1 and 2 shows in the submission or wait
   path, named with numbers, and its fix.

Files expected: `platform/resources/{command_joined, command_handoff, command_submit, commands,
completion, fence_state}.rs`, a new `completion` sibling if a file passes 200 lines,
`platform/render/flight.rs`, `platform/wave_stream_retire.rs`, `renderer/{execution, compute,
compute_wave, compute_wave_images, binds}.rs`, their tests.

## Steps
