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

All per pier frame, windows 22 to 40, median (range); `PSXRS_DIAG_GPU_GAPS=1`; each walk
stopped by PID once window 41 was written. "Batch GPU" sums the `batch times` rows' GPU time.

### 0. Base walk

`feed-0-base` (run `20261212-111236-feed-0-base`, `04819695`'s binary, window 41 at 452 s):
pier **45.0 ms** (43.5 to 45.9) on today's machine (WAIT-FL's `join-4` read 43.8). 38.7
submissions in 21.7 `vkQueueSubmit` calls; device busy 28.1 ms, idle 16.9 ms; `batch-waits`
14.5 ms, `bind-waits` 7.3 ms. Window 31's binding drains: 436 at a dispatch (216,592 draws,
998 ms: two a frame of about 497 draws, 4.6 ms), 403 at a DMA write (393 ms), 464 at a label,
218 at a wait, 806 at an event's write.

### 1. Joined batches proved by their timeline value (`287ef766`)

`feed-1-timeline` (window 41 at 416 s): pier **47.2 ms** (46.8 to 47.9), worse by 2.2 ms.
`batch-waits` 18.1 ms (+3.7), `bind-waits` 6.3 ms (-1.0); 38.4 submissions in 20.9 queue
submits (both slightly fewer); busy 27.8 ms, idle 19.4 ms (+2.5). Why: window 31's label waits
(`fences`) rose from 237 to 755 ms and the idle before `end of pipe` batches from 165 to 656
ms; the batch waits moved off the fence (`target replaced` waited 899 to 114 ms, `full` 1220
to 508 ms) but labels, now waiting on the timeline, waited longer. On MoltenVK
`vkWaitSemaphores` on a timeline value is woken through the shared event's listener, which
answered later than the fence's completion. Fix in the same change (`5d57f348`): the wait reads
the counter (`vkGetSemaphoreCounterValue`), yielding 200 us, then napping 20 us. Walked again
as 1b.

`feed-1b-counter` (`287ef766` + `5d57f348`, window 41 at 417 s): pier **46.8 ms** (46.5 to
47.1), flat against 1a; label waits 735 ms a window, unchanged. So the host wait was not it.
What else changed: each joined member had become its own `VkSubmitInfo` to signal its own
value, and MoltenVK makes a Metal command buffer, committed alone, of each `VkSubmitInfo`:
the join's one commit a group became one a member again (idle +2.3 ms, end-of-pipe batches'
idle before them 165 to 657 ms), which is the cost WAIT-FL joined to remove. Fix
(`c463baf3`): the group is one `VkSubmitInfo` again and its one timeline value proves every
member's results; the last member's fence still settles them all before reuse. The counter
read is undone (no gain). Walked as 1c, with change 2 off (`PSXRS_DIAG_IMAGES_LATER=0`, the
dispatch then waits for the draws' reads in `compute.rs`, as before).

`feed-1c-onebatch` (`c463baf3`, change 2 off, window 41 at 417 s): pier **45.0 ms** (44.3 to
45.5), flat against the base. Idle 16.0 ms (-0.9) but busy 29.0 ms (+0.9); `batch-waits`
15.5 ms (+1.0), `bind-waits` 7.2 ms. Window 31's label waits (`fences`) still 701 ms against
237, and 651 end-of-pipe batches against 464 (draws pending at a label: 20,221 against
9,720): a proof that answers earlier lets the guest go on sooner, and the labels after it
then find draws to send, as a batch of their own. The device's time does not shrink, so the
frame does not. Why it is flat: the timeline answers only the completion handlers' latency
earlier, which is not on the frame's path; the frame's path is the device (busy 29 ms) and
the waits for its batches.

**Change 1 reverted** (`7c9bda58`, flat after two fixes, as the brief says). The choice of
the hold and the join below stays; the joined form is WAIT-FL's again (the group's last
fence proves every member).

### 2. Image dispatches recorded on the recorder's thread (`066d3b74`, `a9553636`)

`feed-2-later` (`7c9bda58`'s binary: change 1 reverted, change 2 on; window 41 at 417 s):
pier **44.2 ms** (43.4 to 44.8) against 45.0. `batch-waits` 13.5 ms (-1.0), `bind-waits`
7.0 ms (-0.3), busy 27.9 ms, idle 16.2 ms (-0.6), 38.8 submissions in 21.4 queue submits.
The dispatch timer (window 31, `dispatches`): 42,568 for 2,399 ms (56.4 us each) against
41,273 for 2,611 ms (63.3 us) in the base. But window 31 still drained the binding stages
at 449 dispatches (220,624 draws, 961 ms) against 436 (216,592 draws, 998 ms): the two a
frame the change was for still drain. Why is measured next (`feed-2d-diag`).

`feed-2d-diag` (counters for each dispatch's outcome, stopped at window 25): per window
about 40,000 dispatches take the lane path (`compute_lane.rs`), which change 2 does not
touch, and about 212 wave-model dispatches with images write guest memory, which it refuses
by design (a host read would not wait for a write still on the binding stage). None was made
later. `feed-2e-diag` split the drain at a dispatch by path: per window, 213 lane-path
dispatches waited for 210,365 draws, 838 ms (one a frame, about 985 draws, **3.9 ms**); 212
wave-model ones waited for 1,272 draws, 19 ms (0.09 ms a frame). So the frame's wait at a
dispatch is one lane-path dispatch, not the wave-model one the change records later. Walk 2's
0.8 ms is not the change's (it made nothing later). The fix in the same change would be the
lane path made later the same way, which needs its compiled modules shareable across threads
(`DispatchState::lane.modules` holds them by value), its checks against the last compile
split from its run, and its stored targets' channel order (`lane_orders`) known without the
device; not built in this wave. **Change 2 reverted** (`42f01dd9`), with its counters.

### 3. The interval that holds the frame, named

With 1 and 2 reverted, the tree is the base plus the driver choice below. The largest
named interval in the submission and wait path, from `feed-2e-diag` and the base:
the one lane-path dispatch a frame that waits for the binding stages' backlog, 3.9 ms a frame
of the base's 7.3 ms `bind-waits` (Windows measured the same wait as 13 to 16 us of each
dispatch). Its fix: that dispatch made in stream order on the recorder's thread, as change 2
did for wave-model ones, or, where its stored ranges do not meet what the pending draws read,
not waited for at all. Next are the batch waits (14.5 ms a frame), which are waits for the
device (busy 28.1 ms of the 45.0 ms frame), not for the host. Not built here.

### Lead's item: the hold and the join chosen from the driver

Windows (RTX 5090) measured WAIT-FL's hold and join costing frames there: pier 29.4 to 29.7
fps with both, 30.9 to 31.4 with the join only, 31.8 to 32.2 with neither; buffer-end waits
129 to 140 ms per 10 s with both, 3 to 4 with neither. `c463baf3` makes them one choice,
`Queue::joins`, set once at device creation by `driver_settings::joins_submissions`: on for
`VK_DRIVER_ID_MOLTENVK` (read from the device's driver properties), off elsewhere,
KosmicKrisp included (not measured on). No cfg. Off, the submit thread submits each
reservation at once, alone (`apart`): early recording in its own `VkSubmitInfo`, its own
fence, which proves it; no hold; no thread counts itself waiting. That is the submit path of
before WAIT-FL. Test: `submissions_reserved_together_run_in_their_order_and_each_is_proved_done`
runs both forms on one device (`Queue::set_joins`, test only): order kept in each; joined,
some are proved by their group's last fence; apart, none is (each by its own). Run three
times in a row, passing each time. Not measured on Windows here (no such machine).

Also merged at a clean point between the changes, as the lead asked: `origin/gameplay-60fps`
at `154c9aca` (wave-flmovie: the Windows Media Foundation sceVideodec decoder,
`VideoDecoder::display_order()`), merge `7ce5e640`, no conflicts. It touches only `os`'s
videodec (Windows code and the display-order wrapper's default), docs and `AGENTS.md`.

### Final

Tree `6211c343`: the base, the merge, and the driver choice of the hold and the join (on
MoltenVK, so the same submit path as the base here). Gates: `cargo fmt --all --check` clean;
`cargo clippy --workspace --all-targets -- -D warnings` clean; the workspace tests with
`spirv-val`, under the lock, failed one test only: the style test's line limit
(`commands.rs` at 201), fixed in `6211c343`, and the style test then passed
(`cargo test --release --locked -p cli --test style`, 2 passed). The workspace tests were not
run again after that comment-only fix.

`feed-final` (window 41 at 417 s): pier **44.8 ms** (43.2 to 45.4) against the base's 45.0
(43.5 to 45.9), the same code path, so this is the walks' spread. `batch-waits` 14.5 ms,
`bind-waits` 6.7 ms, 38.6 submissions in 21.3 queue submits, busy 27.6 ms, idle 17.1 ms.
No fault, no device loss. `016-pier.png` matches the base's: same frame, same lighting,
same HUD; only Delsin's pose differs slightly, from when the capture fell in the animation.

Gate: labels, `WAIT_REG_MEM` results, coherency and shutdown are those of the base (the
code path is the base's on MoltenVK); no new fault or image difference. No change reduced
the identified critical path: both were reverted. The wait that holds the frame is named
in step 3, not built.
