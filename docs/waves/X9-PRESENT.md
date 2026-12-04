# X9-PRESENT — P07a present ownership, then P07b one-submit present

Brief: lead, 2026-12-03. Base `2fbd5e6` (main), branch `wave-x9-present`,
worktree `D:\Projects\psxrs-x9-present`. CPU work only; every device/window run is a lead
grant. Not owned: renderer `R/mod.rs`, `R/batch.rs`, gfx10 htile, docs/05-LEDGER.md.

Closes (when device-verified): G33 (`VUID-vkQueueSubmit-pSignalSemaphores-00067` in
`present_in_window`), G40 (`VK_ERROR_SURFACE_LOST_KHR` near window shutdown), G34 (stop
panel hidden by the swapchain after a stop in a window that presented frames). Then P07b.

## History carried in

The first P07a attempt is preserved at tag `archive/2026-12-03/wave-playability`
(code `2655cca`, docs to `325254e`); its wave doc of the same name there holds the full
source facts, Khronos references and the failed fixture record. In short: per-image
render-finished semaphores and maintenance1 present fences, one acquire semaphore/fence for
the one synchronous CPU slot, generation-owned recreation retirement, a GPU close gate,
front `close_ready` that detaches presentation before `DestroyWindow`, typed
`LifecycleStop`, transfer-only images without views (04441). Its single granted fixture run
stopped after 1.05 s on the fixture's own control-pipe read (`read_to_string` -> os error 233
after the server's reply-and-disconnect), before any lifecycle assertion; no Vulkan error.

Main since then gained P05 overlap (`uncertain` completion in `Commands`), the H02 host
action work and `061cf4b` (pipe replies end with a terminator; full-reply read before
disconnect) plus `69b945e` (Python client validates complete replies at disconnect).

## Plan

1. **Port by review.** Cherry-pick the archived code commits in order — `e071ddb`
   (fixture), `fe98465` (transfer-only views), `9ab9c8d` (ownership + close order),
   `2655cca` (uncertain renders, typed cancellation) — skipping `bd08d9e` (a merge of
   already-merged main). Resolve each conflict against main's host changes (H02 message loop,
   commands, `play/run.rs`, `resources/commands.rs` uncertain completion) by reading both
   sides; keep main's behaviour where the archive only predates it.
2. **Fixture reply.** Make the lifecycle fixture read the control reply by main's
   terminated-reply contract (EOF/109/233 allowed only after a complete terminated reply),
   instead of `read_to_string(..).expect`.
3. **G40 order first.** Before claiming the fix, the close path logs timestamps for: close
   request, presentation stop, detach complete, `DestroyWindow`, and every present/surface
   query error, so the granted run shows the order. Errors stay reported, never suppressed.
4. **G34.** Confirm by source that the stop panel goes through `present_panel` after a stop
   in a window that has a swapchain (the panel must be presented through the swapchain, not
   GDI), and that close/detach doesn't hide it. Fix only what the source shows is missing.
5. **P07b (separate commit).** `present_target`: record target→retained copy and
   retained→swapchain blit in one command buffer, one submit, one completion wait. Retained
   image stays the last completed frame for `last_surface`. `present_surface` keeps its
   upload. Count submissions per present in a CPU test (2→1).
6. Gates: focused crate tests, `cargo fmt --all --check`, clippy `-D warnings` on the
   changed crates, `cargo test --workspace` once at the end. Then a GRANT REQUEST for the
   lifecycle fixture (>=1,000 accepted presents, resize/minimize/close, validation layer).

Expected files: `gpu/src/services/platform/present/*`, `present_support.rs`, `context.rs`,
`device_name.rs`, `resources/{commands,image_allocation}.rs`, `gpu/src/services/{host,
close_gate,shown}.rs`, gfx10 submission/effects/device (typed cancellation only),
`front/src/services/platform/{closing,commands,message_loop}.rs`, `front/model/host.rs`,
`build/src/cli/play/{closing,panel,run}.rs`, `build/src/cli/lift_run/graphics.rs`, tests.

Acceptance (P07 row): 1,000 presents incl. resize/minimize/close: 0 `00067`, 0 new VUID;
copy+blit 2→1 submit; retained captures byte-equal and no stale capture.

## Plan update (lane 1 take-over, roadmap docs/11 S3 → S4 → S2 → R4)

Branch re-checked at take-over: 2 commits plus `fe98465`'s two files staged. The staged hunks
are identical to `fe98465`; only render targets (attachments) read an allocation's whole
view (`render/record.rs:28`), so dropping views on transfer-only images is safe. Committed
as `cbf4402`; main `4710b8f` merged (`3693422`, docs only).

**S3 decisions.**

- `9ab9c8d` ported with main's host changes kept (Pacer, `run/host.rs`, action-table keys,
  `cancel_host_wait` in `quit_requested`).
- `2655cca` ported **without `RenderUse`**. Main's P05 `Commands::submit` already ends the
  process on an error after a send (`resources/uncertain.rs`), so an error that returns from
  `Commands::run` proves nothing is in flight. `RenderUse` would also abort on those certain
  errors and lose the reported error and the stop panel.
- Fixture reply (step 2): `window_host::reply` reads to EOF or disconnect (109/233), then
  requires a non-empty LF-terminated reply, as `front::services::reply` writes it and
  `scripts/play_control.py` checks it. Any other read error fails. CPU test covers both codes,
  a truncated reply and an unrelated error.
- G40 order (step 3): every close step writes `close-order <unix s.ms> <thread>: <event>` to
  stderr (the player's `player.out.txt`), with the front also writing its own run log:
  close requested, presentation stop, detached or detach failed, DestroyWindow before and
  after, and every `Swapchain::present` failure (surface query, acquire, present). Errors are
  still returned; nothing is suppressed.
- G34 (step 4), settled by source, no change: PS4 flips (`os/src/video_out_flip.rs:97`) and
  PS5 flips (`os/src/ps5_hle/shown_buffers.rs:36`) both go through `service.host`, which is
  the same `Graphics` → `gpu::Host` → `Presenter`. After a stop in a covered window,
  `window_shows` gives `PanelWaiting`, the tick invalidates, and `WM_PAINT` sends the painted
  panel to `Presenter::present_panel` through the swapchain (`f7d92db`). Later frames are
  kept for captures, not shown. The fixture presents the panel 32 times per lifetime and
  captures it. Not yet observed in a stopped title window.

**S4 plan (P07b, one submit per present).** Today `present_target` and `present_surface`
each run the copy into the retained image (one submit + wait), then `show` runs the blit
(second submit + wait), then queue-present.

1. A `Fill` (render target → retained image copy, or staging → retained image upload) is
   handed to `Swapchain::present`, which records it in the same command buffer before the
   clear+blit, so copy and blit are one submission that waits on the acquire semaphore,
   signals the image's render-finished semaphore and has one fence wait.
2. When no back buffer is acquired (no window, panel shown, minimized, timeout or out of
   date), the fill runs alone: still one submit. The retained image stays the last completed
   frame, so `last_surface` never reads a frame that was not copied.
3. `present_target`'s body takes the target image (`present_image`) so the window fixture
   can drive the real target path with an image it cleared to known bytes.
4. `Commands` counts accepted queue submissions. The fixture asserts exactly one submission
   per present of a target and of a surface, and that every retained read-back is
   byte-equal to the bytes written. Acceptance: 2→1 submits, captures byte-equal.

## S2 plan (P06, PS5 counted-clear batching)

**Characterization (from recorded evidence; CPU only).** docs/09 E-T row: 2,696 frames,
target-shown 2,696 batches (1 a frame), alone 32,352 (12.000 a frame). Today every HTILE
clear runs `alone()`: it first finishes the open batch (counted as `alone` too when it holds
draws), then the clear by itself. So 12 alone batches a frame is either 12 clears with no
recorded draw between them, or fewer clears each after a draw (the boot frame of run 17 had
14 clears, 7 colour and 7 depth). Batch counts cannot tell these apart. What makes P06 safe
either way is that it never relies on adjacency: a clear joins the open batch whatever came
before it, and dependence, not position, decides when the batch must end. Tetris's A/B
settles the count: `alone` batches a frame should fall from 12 to 1 if nothing between the
clears depends on them.

**What depends on a pending clear.** The query wraps only the clear draw, so other draws in
the same batch never change its count (the queue order is the same as before). The cleared
record is read only by `Cleared::check`, which a depth test on a surface with HTILE runs. So
pending clears are settled before: any such test; any draw whose depth target is a pending
surface; a second clear of the same surface. Settling = finish the batch (`Flush::Alone`),
then in queue order: take each clear's own count, read HTILE again (after), and `add` the
record only if the exact count is width × height of one 3-vertex rectangle and before ==
after. A pending clear is never "cleared". Its point is the queue-time point, so a point
between the clear and a test refuses the test exactly as before. A late after-read can only
find more changes (a refusal), never fewer.

**Device side.** Each counted draw already owns its occlusion pool (`DrawObjects.samples`);
only `ending::queries` collapsed them to one count. Now each counted draw carries a token,
`queries` returns every (token, count) in record order, and the device keeps them until taken,
whatever ended the batch (full, target shown, buffer end, alone). `record_counting` returns
the token; `count(token)` takes it. A count that is missing (a batch sent on the overlap path,
which PS5 does not use) is unknown, so coverage is not proven. `draw_counting` stays for the
device tests only. Query-pool reuse is not part of this slice (a pool a counted draw, as
today).

**Tests.** CPU: pending/settle order, same-surface clear, partial clear, missing count and
HTILE changes, over a fake count source. Device (folded into the grant):
`gfx10_htile_batches` and `gfx10_batches` expectations updated (a clear no longer adds its own
batch; alternating clear/test still ends one batch per test), plus a new case: 12 clears on 12
surfaces, then 12 tests, give one `alone` batch, 12 HTILE tests accepted (each proves an exact
count) and an all-green frame.

## R4 (G35, sRGB display buffers on PS5): decided from the registers, no path change

**Registers.**
- **Display buffer:** Tetris registers its buffers with the 64-bit format word
  `0x8000_0000_0000_0000` (`os/src/ps5_hle/display_buffers.rs:33`). That is rps5e's
  `FMT2_B8G8R8A8_SRGB` (`ps5gpu/src/format.rs:23`): B, G, R, A bytes, sRGB-encoded.
- **Render target:** `CB_COLOR0_INFO` for every PS5 colour target is format 10 (8_8_8_8) with
  number type 0, UNORM (`renderer/gfx10/color.rs:56-62`). Any other number type, sRGB (6)
  included, is refused by name. Tetris runs, so its display target is UNORM.

**What the console shows.** The display engine scans the stored bytes out as sRGB-encoded
values. A UNORM target stores the shader's values with no encoding, so the bytes in the
display buffer are exactly what the screen shows. rps5e documents the same rule: "display
formats keep their encoded (gamma) values, so 8-bit … formats are passed through as stored"
(`ps5gpu/src/format.rs:5-11`). It shows them through a UNORM swapchain in the sRGB colour
space (`hdr.rs:108-115`).

**Our path already does that.**
- The target is copied bit for bit into the B8G8R8A8_SRGB retained image (`fill.rs`; a copy
  never converts).
- The blit goes to a B8G8R8A8_SRGB swapchain (`surface_choice.rs:28-33`), and an sRGB-to-sRGB
  blit keeps the bytes at 1:1. When the picture is scaled, only the filter runs in linear
  light.

So G35 needs no conversion step. Adding one, such as encoding UNORM values on the way to the
screen, would brighten every frame. A future sRGB target (number type 6) would store
sRGB-encoded bytes, and the same bit copy would still be right.

**Proof.**
- `one_submit::check` copies a B8G8R8A8_UNORM target into the Bgra8Srgb display and reads it
  back byte-equal.
- `one_submit::grey` shows a 0x80 grey UNORM target in the window, and the fixture captures
  the window centre and requires 0x80. A decode with no re-encode would show 0x37; an extra
  encode would show 0xbc. Red and green cannot show this, because 0 and 255 survive any sRGB
  conversion.

**Open, not changed.**
- If a window surface offers no B8G8R8A8_SRGB, `surface_choice` takes the first format. If
  that is UNORM, the blit would decode the bytes (darker). Nothing has shown such a surface on
  this machine; the swapchain format is in the device log.
- Docs/11 also asks for a Tetris capture compared to a console reference capture. No console
  capture exists (ledger W-AGC), so that comparison stays open.

## Built

| Commit | What | CPU evidence |
|---|---|---|
| `cbf4402` | `fe98465` transfer-only views | `image_allocation` unit test |
| `82a7887` | `9ab9c8d` per-image ownership, close gate, detach before `DestroyWindow` | gpu/front/cli tests, clippy, style |
| `288c83b` | `2655cca` typed `LifecycleStop`, without `RenderUse` | same, plus `present_close`, close-gate and graphics close tests |
| `ae41469` | G40 close-order lines; fixture reply contract | `reply_ends_at_disconnect_only_when_terminated` |
| S4 commit | P07b: `present/fill.rs`; `Swapchain::present` records the fill before the blit; the fill runs alone only when nothing was acquired; `present_image` seam; `Commands` submission count (test builds only) | gpu tests; the fixture part `tests/one_submit.rs` is device-only |

| S2 commit | P06: `render/samples.rs` `Counts`, `record_counting`, `count`; `ending::queries` keeps every (token, count); `gfx10/pending.rs` waiting clears and `settle`; `htile.rs` queues clears and settles before tests, draws on a waiting surface and a second clear of one; `draw_counting` is test-only | 4 CPU tests in `gfx10/tests/pending.rs`; gpu tests, clippy, style; device expectations updated in `gfx10_htile_batches`/`gfx10_batches`; new device test `render/tests/counted_batches.rs` |

P06 deviation from the plan above: the 12-surface case runs at the `RenderDevice` level
(12 counted draws among 13 normal ones: one batch, 12 exact counts, each taken once), not as
a title of 12 HTILE surfaces, which do not fit the 1 MiB title fixture. The CPU test covers
12 waiting clears settled by one finish, each recorded.

**Device run (lead grant, bus 04 / PCI `00000000:04:00.0`, RTX 5090, after merging main
`c066109`; validation layer 1.4.363 from `VK_LAYER_PATH`, loaded per loader log):**

| Run | Result |
|---|---|
| Lifecycle fixture (PID 40204, 6 s) | pass: 1,359 accepted frames, 12 sizes, 3 minimizes, 96 panel presents, 3 lifetimes; 18 captures incl. 3 grey at 0x80 (R4); P07b 1 submit per target and per surface present (32 + 2 minimized, ×3), retained read-back byte-equal every frame; **0 VUID lines (0 `00067`, 0 `04441`)** |
| Close order | close requested `.116` → presentation stop `.117` → detached `.137` → destroying window `.146` → DestroyWindow returned `.149`; no present failure line |
| `gpu` lib `services::platform::render::` | 67 passed, incl. `counted_batches` (12 counted draws, 1 batch, 12 exact counts); 0 VUID |
| `gfx10_htile_batches` | passed with the new P06 batch counts; 0 VUID |
| `gfx10_batches` | passed; 0 VUID |

G40: the fixture's close shows detach completing before `DestroyWindow`, with no
surface-loss error. The title-run occurrences (P03/P04) predate this ordering; a title close
is not yet observed with it.

**Still device-unproven:** the Tetris A/B for P06 (alone batches 12 → 1 per frame, 0 pixel
differences), a stop panel in a stopped title window (G34), a title close (G40).

Superseded note, before the run: 1,000+ presents with resizes, minimizes
and close and no `00067` or new VUID; the close-order lines in the fixture's output; one
submission per target and per surface present (32 frames each per lifetime, plus 2 while
minimized); retained read-back byte-equal to the frame just presented, every frame.

## Present regression follow-up (lane 3's Tetris finding, 2026-12-04)

Lane 3 measured after P07: host present mean 0.47 → 0.73 ms, p95 0.56 → 1.96 ms, PS5 flip
1.84 → 1.44 ms.

**Built:**

| Commit | Change |
|---|---|
| `b5c4111` | `present split` progress line: acquire, acquire wait, image wait, submit, queue present, each with count, total, longest and number over 1 ms |
| `c1c2606` | Acquire fence retired at the next acquire; two render-finished semaphores per image, used in turn (G33 still holds) |
| `ff3869c` | The retained-image fill runs in an early batch of the same submission, not waiting for the swapchain image |

**Window fixture** (`90da15b` binary, validation on): 1,359 frames, 0 VUID, one submit per
present, byte-equal, grey 0x80 captures; present mode MAILBOX.

**Tetris A/B 1** (A `b5c4111` timers only, B `ff3869c`; `tetris-gameplay`, 240 s,
`PSXRS_LIFT_PROGRESS=1`; load 6–7% in both; last 8 progress rows):

| Per frame | A | B |
|---|---|---|
| acquire | 4.6 µs | 4.4 µs |
| acquire wait | 0.9 µs | 1.8 µs |
| image wait | 0.9 µs | 1.2 µs |
| submit | 190 µs | 174 µs |
| queue present | 39 µs | 42 µs |
| any part over 1 ms | none | none |
| present phase (own) | 0.254 ms | 0.244 ms |
| target-shown / alone waits | 0.69 / 0.77 ms | 0.73 / 0.84 ms |
| gfx10 flips | 1.43 ms | 1.29 ms |
| rows: frames | steady 580–587 | 4 of 8 rows 416–485 |

**Diagnosis.** The swapchain present was never the spike: its CPU waits are about a
microsecond in both builds. On PS5, the `present` phase includes `DeviceRenderer::present`,
which first finishes the frame's last batch (`Flush::TargetShown`) and waits for the GPU.
P06 (merged with P07) moved the counted clears into the open batch. The present therefore
now waits for more of the frame's GPU work, while the whole flip got shorter (one alone
batch a frame instead of 12; confirmed above: 587 alone batches in 587 frames). That is
work moved, not a present regression.

**Repeat pair** (A2 load 6–7%, B2 load 8–10%; last 8 rows):

| Per frame | A2 | B2 |
|---|---|---|
| acquire wait / image wait | 0.9 / 0.9 µs | 1.8 / 1.1 µs |
| submit / queue present | 185 / 39 µs | 165 / 43 µs |
| any part over 1 ms | none | none |
| present phase (own) | 0.249 ms | 0.235 ms |
| target-shown / alone waits | 0.74 / 0.77 ms | 0.68 / 0.77 ms |
| gfx10 flips | 1.34 ms | 1.04 ms |
| row frames; medians; p95 | 573–586; 17.0–17.4; 18.2–18.5 | 563–584; 17.1–17.7; 18.1–18.9 |

**Conclusions:**
- B1's dips did not recur in B2. They were not reproducible.
- **Kept:** the present fix. Flip time is lower in both pairs (1.43 → 1.29 and 1.34 → 1.04 ms),
  and submit is lower (about −20 µs). The waits it removes were already about a microsecond
  here: MAILBOX on this machine releases images at once.
- **Unchanged:** frame rate, within load noise (B2 ran at 2–3 points higher load).
- **Cause of lane 3's "host present" growth:** the P06 batch move described above, not the
  swapchain present.

## Tetris residual: why frames land at 17.0–17.7 ms, not 16.68 (CPU, from B2's rows)

**Not vblank pacing.**
- Since lane 2's S7b (`6bed5b9`), a flip that is due completes at its submit; only an early
  flip waits for the next tick (`os/src/video_out_flip/pacing.rs`). The interval is 16.683 ms
  (59.94 Hz, `video_out_constants.rs:38`).
- A frame whose work runs past one interval therefore completes when it is submitted, and
  the frame time is the work time.
- The PS5 path shares this code (`ps5_hle/shown_buffers.rs` → `service.host.present_rendered`
  → the same flip completion).
- No guest pacing wait: S1's T2 sampler had thread 4 busy (86% `sceAgcDriverSubmitDcb`, 7.5%
  transport).

**The work** (B2, 563 frames in 10.0 s, 17.76 ms a frame):

| Thread 4, per frame | ms |
|---|---:|
| `sceAgcDriverSubmitDcb` buffer | 15.0 |
| ↳ draw building (32 draws, 204 µs each; module lookups and code reads 0.33 of it) | 6.6 |
| ↳ device (draws, buffers, pipelines, 2 batches waited: alone 0.77 + target shown 0.68) | 7.3 |
| ↳ flips (present split 0.25 + the target-shown wait) | 0.96 |
| Import transport: 570 imports (top: `sceAgcSetCxRegIndirectPatchAddRegisters` 152, `UcReg…Patch` 44, `CbSetShRegisterRangeDirect` 43, `DcbSetCxRegistersIndirect` 42) × ~3 µs | ~1.7 |

To reach 16.68 ms, about 1.1 ms has to go.

**Ranked fixes:**
1. **Lane 2, about 1.7 ms or less:** answer the AGC register-patch and state calls inside
   the runner image, as `scePthreadSelf` already is (`runner_transport_c/self_id.rs`), when
   all they do is write the guest's own command and patch memory. That makes 570 transport
   round trips a frame in-image calls. Each function needs its reference-matched behaviour
   kept, so a census of what the top five write comes first.
2. **Lane 1, ≤ 0.68 ms:** don't wait on the CPU for the target-shown batch before presenting.
   Send it (as P05's `send` does) and let the present's submission follow it in queue order.
   The fill's layout barrier already orders after it, and the present's own fence wait then
   covers the target. The batch retires as the P05 overlap path retires.
3. **Lane 1, unknown size, profile first:** gfx10 draw building is 6.3 ms unattributed
   (≈200 µs a draw). One `PSXRS_LIFT_SAMPLE=4` Tetris run names it before any change.
4. **Kept as is:** the counted-clear settle wait (0.77 ms). The first depth test needs the
   exact counts, and speculative tests are rejected (docs/09 §6.3).

**Fix 2 built** (`30a7472`): the flip sends its batch instead of finishing it; sent batches
keep counted-draw counts at retirement.

**Slot of 2026-12-04, 02:00 (bus 04).** Lane 2's CPU test ran throughout, at 10–48% load.

- **Device tests, validation on, 0 VUID:** `gfx10_batches`, `gfx10_htile_batches`,
  `device_batch_scenes` (300 × 40 byte-equal), and the window fixture (1,359 frames,
  byte-equal).
- **Neptunia `watch_many`, A `ff3869c` vs B `90da15b`, last 3 rows:**

  | | A | B |
  |---|---|---|
  | Load | 27–48% | 21–24% |
  | Look calls | 3,045 | 2,784 |
  | Look time | 5.17 ms | 6.68 ms |
  | Reads phase | 12.7 ms | 14.6 ms |
  | Submit | 28.0 ms | 29.4 ms |
  | Row medians | 49.5–50.6 ms | 50.6–51.3 ms |

  B is slower at lower load. Watch checks show 0 disagreements and 0 unknowns in all kinds.
  So the batch is correct but loses: it reported about 260 fewer looks a frame, yet each
  batched report costs more than the singles it replaces. The likely cause is that stream
  ranges follow each draw's own index range, so most planned ranges miss. **Not for merge**
  as is; count the hit rate before any redesign.
- **Tetris fix 2, A `90da15b` vs B `30a7472`, last 8 rows:**

  | | A | B |
  |---|---|---|
  | Load | 10–12% | 11–18% |
  | Median | 17.1–17.5 ms | 17.2–18.0 ms |
  | p95 | 28.6–30.7 ms (half-rate frames every row) | 18.2–19.3 ms |
  | gfx10 flips | 1.33 ms | 1.08 ms |
  | Submit (present split) | 185 µs | 163 µs |
  | Present phase own | 0.253 ms | 0.241 ms |

  Under background load the medians don't separate. The flip difference (0.25 ms) is within
  the 0.3 ms spread seen between earlier pairs. The batch-times "waited" figure is the
  fence-observed time, not CPU blocking, on the send path. **Unproven**; it needs a quiet
  pair.

**Quiet pair** (quiet window, nothing else running; Tetris package relinked in this worktree,
image `9fd224eb…`, S7a runner, without S8a; A `90da15b`, B `30a7472`; load 6–8% both; last
8 rows plus the per-second CSV over 150–240 s):

| | A | B |
|---|---|---|
| Flips per 10 s | 572–591 | 570–579 |
| Median | 16.9–17.2 ms | 17.2–17.4 ms |
| p95 | 18.0–18.7 ms | 18.3–18.7 ms |
| Longest frame per row | 21.2–33.5 ms (5 rows at 31–34) | 21.9–26.0 ms |
| Mean fps; slowest rolling 60 s | 57.65; 57.59 | 57.52; 57.42 |
| gfx10 flips | 1.42 ms | 1.08 ms |

The progress rows give no per-frame count over 17.5 ms; this scenario writes no frame rows.

**Fix 2's effect.**
- It removes the flip's CPU wait (flips −0.35 ms) and the 31–34 ms single frames.
- It does not lower the median or the p95: the median rises about 0.2 ms. The batch's
  completion is waited for later instead (its slot retires at the frame's next batch end), so
  the frame total doesn't shrink.
- **Not a tail fix**; keep it out of the Tetris acceptance path. Merge it only if the outlier
  removal is wanted, and re-measure on S8a.

**`watch_many` (`90da15b`), device:** `device_batch_scenes` (300 × 40, byte-equal), validation
on, passed. Its Neptunia A/B did not fit this slot's 40 minutes after the repeat pair.

## S8c: Tetris tail profile (plan, before the run)

Base: main `4711c91` (S8a: AGC answered in the image). Lane 2's figures at that base: median
16.7 ms, p95 18.0, about 59.2 fps over 150-410 s. The section 7.4 gate wants p95 <= 17.5 ms and
every rolling 60 s >= 59.5 fps.

**Instrument (`a27a82c`).** Draw building gets two nested gfx10 parts, vertex stages and pixel
stages, printed in the building group. Building was 6.6 ms a frame with only 0.7 ms named.

**Run.**
- Host: `target\ab-prof` (main `4711c91` plus `a27a82c`, `e15d4aed...`).
- Package: this worktree's `tetris-slots`, relinked with main's host (image `58f5a12b...`, S8a
  runner).
- Scenario: lane 3's `tetris-sampled`: frame rows (`PSXRS_LIFT_FRAMES`), progress, thread 4
  sampled, a capture every 15 s. The window ends at the first game over.

**Questions it answers.**
1. What draw building's 6.6 ms is: vertex stages, pixel stages, and the rest (fixed state,
   indices, checks), with the reads and lookups inside them.
2. What makes the tail: frame rows over 17.5 ms against the median rows. For each, whether
   the time is in its submits (`submit_ms`) or its flip (`flip_ms`), and whether it falls
   within 3 s of a capture. Those are excluded and counted apart, since captures stall the
   guest (S1 T1).
3. Thread 4's sampler split (HLE, transport, lifted code, outside) on the same window.

Then the cut, chosen from 1 and 2.

### S8c result (run `20261204-034033-s8c-profile`, quiet window, exit 0)

Last progress row: 599 frames in 10 s, median 16.6 ms, p95 18.0. Thread 4's sampler: 98.9%
`sceAgcDriverSubmitDcb`; lifted code 0.2%, runner 0.4%. After S8a the transport is gone from
the frame.

| Per frame | ms |
|---|---:|
| SubmitDcb buffers | 16.2 |
| ↳ draw building (26 draws) | 5.1 |
| ↳↳ **vertex stages** (165 µs a draw) | **4.29** |
| ↳↳ pixel stages | 0.49 |
| ↳↳ code reads + module lookups | 0.26 |
| ↳ device | 5.5 |
| ↳ safe-buffer waits (until the display buffer has no queued flip: the vblank pacing) | 2.54 |
| ↳ flips (present + target-shown wait) | 2.81 |

**Tail.** Frame rows over 150–560 s; frames within 3 s of the 28 captures are left out
(9,077 of 22,742).
- Median 16.69, p95 18.01, p99 18.45; **2,216 frames over 17.5 ms (16.2%)**.
- Against frames at or under 17.0 ms, tail frames (mean 18.09) spend +0.9 ms in the flip
  (2.64 vs 1.76, the last batch's GPU wait) and +1.0 ms elsewhere in the submit.
- They recur about every 83 ms (median gap), about every fifth frame. That fits a periodic
  heavier frame whose work runs past one interval; since S7b it completes at submit, at about
  18 ms.
- The frame rows don't count PS5 submits (C3 gap), so the submit split per frame comes from
  the progress rows only.

**Cut.** Vertex-stage building: 4.3 ms of the 16.2. Taking about 1.5–2 ms off it lets the
heavier fifth frame fit one interval. Before changing it, split `stage::vertex` itself (fetch
decode, formatted-load reads, module key and lookup, interpolants) with nested timers, CPU
only, from a fixture where possible.

### Vertex-stage split and first cut (7c6394a and the next commit)

**Timers.** A new progress line, `gfx10 vertex stage`, gives each part's count, total and
mean per call:
- program (registers and code read);
- fetch plan (formatted loads);
- module (key, lookup, compile);
- bound (resources);
- relink (SPIR-V into set 0);
- geometry (a rectangle list's module).

**Cut 1: the set-0 relink is kept on the module.** Before, every draw parsed the module's
SPIR-V, copied it, rewrote its set decorations, and hashed the copy into a new `Shared`. A
pipeline lookup then compared the copy word for word, because two copies never share
storage.
- A vertex relink uses the module's own input locations, so its words depend on the module
  alone.
- `Module::in_set_zero` makes the words at first use and keeps them (`OnceLock`).
- The draws of one module now share one `Shared`, and the pipeline key compares it by
  pointer.
- Pixel relinks route inputs through registers and stay per draw (0.49 ms in all).
- CPU test: `set_zero_is_made_once` (same storage twice, equal to a fresh relink).

**Gate.** A Tetris A/B, interleaved A, B, A, B on one relinked image (quiet windows are
retired): the vertex-stage line on B, and the share of frames over 16.7 and 17.5 ms in
active play. If the relink isn't the larger part, the next cut follows the line's largest
part.

**Next cuts, ranked from the source (to be confirmed by the timer line):**
1. **The relink (cut 1).** Per draw it parsed the whole module into a `Vec` of instructions,
   copied it, and hashed the copy with `DefaultHasher` (SipHash) for `Shared`. A pipeline
   lookup then compared it word for word. On a vertex module of tens of KB, the hash and the
   compare alone could be most of the 165 µs a draw. This is an estimate from the code, not
   a measurement.
2. **The module key.** `Input::new` clones the whole `ShaderBinary` (code and registers)
   and SipHashes the code every draw. A kept module is then found by comparing all of it.
   Code reads and lookups are 0.26 ms a frame, so the clone and the hash outside them are
   the part still unmeasured. A cut keeps the key and drops the clone: look up by
   reference, and clone only on a miss.
3. **Bound resources** (`resources::bound` for the vertex stage). Its guest reads are timed
   apart (about 0.4 ms a frame). What's left is descriptor decoding, which has no cut until
   the line shows its size.
4. **The fetch plan.** Its formatted-load reads are small in the S8c rows. Last.

### Cut 1 A/B (2026-12-04, interleaved, bus 04)

Hosts: A = main 7e251c4; B = A + a27a82c, 4940de7, 7c6394a, 125b4d6, c29da1c. One Tetris
image (`e93a1e23…`) relinked with A, 360 s per run. Rows are active play (from the route's
end + 10 s), with frames within 3 s of a capture left out.

| Run | Frames | Median | p95 | p99 | > 16.7 ms | > 17.5 ms | Load at start |
|---|---:|---:|---:|---:|---:|---:|---|
| A1 | 6,677 | 16.93 | 18.36 | 32.99 | 56.1% | 22.0% | Chrome only |
| B1 | 7,779 | 16.72 | 18.05 | 30.90 | 51.2% | 17.4% | lane 2 cargo, lane 2 game on bus 02 |
| A2 | 7,359 | 16.82 | 18.14 | 32.55 | 54.9% | 20.3% | lane cargo clippy (12 rustc) |
| B2 | 6,662 | 16.92 | 18.30 | 31.45 | 60.1% | 23.2% | my own cargo clippy/test in its first minutes |

**Verdict: no gate.** B's mean over 17.5 ms (20.3%) equals A's (21.2%) within the spread
between runs. Cut 1 saved about 15 µs a draw (vertex stage 165 → 150 µs), about 0.4 ms a
frame. It is kept because it costs nothing, but it doesn't make the heavy frame fit.

**B's vertex-stage line** (B1, per call): program 5 µs, **fetch plan 120 µs**, module 3,
bound 16, relink 0, geometry 6. The fetch plan is 80% of the stage: 3.1 ms a frame.
- It decodes the program's loads (`shader::fetch_plan`) every draw, and that decode is the
  same for the same code.
- It also reads each V# word with its own 4-byte guest read (`plan.evaluate`).
- 11fae1e times the decode apart. The cut is to keep the decoded plan on the module, if the
  decode dominates. If the word reads dominate, they are a read path and wait for F2/F3
  (owned by the wave-audit-exec agent).

The heavier fifth frame (+0.9 ms in the flip, +1.0 ms elsewhere) is checked against the
per-call means. If its draws cost the same, it has more draws, and cuts 1–2 still apply per
draw.

## F1: command thread (docs/12 §3 F1; owner-approved 2026-12-04)

The guest's submit enqueues and returns. One host thread runs the command buffers in
submission order, with one frame in flight.

**Queue.** `gpu::CommandThread` (new, `gpu/src/services/command_thread.rs`):
- One worker thread and a FIFO of jobs (`FnOnce() -> Result<(), RegistryError>`).
- A job may be marked as a frame boundary.
- `push`, `push_frame`, `wait_ahead(n)` (block while more than `n` boundaries are queued),
  `drain`, and a sticky first error.
- A call that is made *on* the worker thread runs inline, never queued. PS5's flip and
  safe-buffer callbacks run inside a buffer and reach the host again.
- PS4 and PS5 share the one thread. A title uses only one of them.

**Lifetimes.**
- A job owns what it needs: the buffer descriptors (address, size), copied at submit. The
  command words aren't copied; the console GPU also reads them later.
- Jobs reach the host through `Arc<Graphics>` (the runner's wrapper), and guest memory
  through the runner's `Arc<dyn GuestAccess>`.
- The thread lives in `Graphics`, beside the lazily made `gpu::Host`. `Host` itself is
  unchanged: its locks still order executor, renderer and presenter.

**Labels, EOP and interrupts.**
- The executor, P05's flight slots and the deferred end-of-pipe writes all run unchanged on
  the worker, in packet order, so labels are written from there.
- `submit`'s returned events go to an event sink that the os attaches, raised from the
  worker in order.

**Waits that stay.**
- PS4: `sceGnmSubmitDone` (`frame_done`) blocks while more than one flip is queued ahead.
- PS5: `sceAgcSuspendPoint` queues the frame's end (the state reset) and blocks the same
  way.
- The flip itself is queued: the os's flip completion runs from the worker after the present.
- PS5 safe-buffer waits and `WAIT_REG_MEM` block the worker, not the guest.
- Nothing else drains: captures read the presenter's last frame as now.
- Teardown and close drain, see below.

**G37.** No new queue user. The worker replaces the import thread as the device's submitter,
and the `VkQueue` stays behind `Context::queue.with`.

**Failure and teardown.**
- A job's error is kept (the first one), printed at once, and returned by the guest's next
  host call. The run stops as today, one call later.
- `close_window` stops intake, discards queued jobs, waits for the running one, joins the
  worker, then closes the presenter as now.
- A job blocked in a memory or safe-buffer wait ends through those waits' own limits (5 s).
- Lifecycle stops pass through like other errors.

**Measurement.** The frame rows' `submit_ms` becomes enqueue time. The GPU work moves into
the worker's own phases.

### Steps (lane 1, gpu and runner files)

| Step | Files | Tests |
|---|---|---|
| 1 | `gpu/src/services/command_thread.rs` (+ tests), `gpu/src/lib.rs` export | order, inline-on-worker, `wait_ahead`, drain, sticky error, stop with queued jobs (CPU) |
| 2 | PS4: `build/src/cli/lift_run/graphics.rs` (async submit/execute, queued flip, `frame_done` back-pressure), its tests | a fake host: events in order through the sink, flips completed after their submits, errors returned on the next call (CPU) |
| 3 | PS5: `gpu/src/services/gfx10.rs` (submit enqueues; `frame_done` queues the reset and back-pressures) | `gfx10_*` fixtures unchanged (CPU) |
| 4 | device suite, then one Neptunia and one Tetris play run: no faults, correct pictures | GPU, by grant |

### Step 4 result (2026-12-04, bus 04, host from 118b02f, then 85e65e8)

- **Device suite** (`PSXRS_VULKAN=1 cargo test -p gpu --no-fail-fast`): 1,470 passed. The
  one failure is `device_batch_label`'s draw counts (G45, already on main).
- **Neptunia** (`20261204-055107-f1-nep`, observe):
  - Completed with no runtime faults; the route passed through part 3.
  - Combat captures are correct (enemies, effects, HUD).
  - Guest submits took 0 ms (queued), but frames are still a median 46.5 ms: the command
    thread's submit work is about 29 ms a frame, and the title waits on the GPU's
    completion each frame. Making that thread faster is F2–F5's work.
- **Tetris** (`20261204-055704-f1-tetris`): active play reached at 142.7 s with correct
  captures, at about 60 fps, with no runtime faults.
  - It hung at quit (exit 1): `close_window` held its lock while waiting for a PS5 job that
    asks for the device.
  - Fixed in 85e65e8, with a test that reproduces the hang.
  - Rerun `20261204-060654-f1-tetris-quit`: completed, play reached at 125.5 s, exit 0.

### os side (lane 2), all with synchronous defaults so either side can land first

1. `GraphicsHost::attach_events(&self, sink: Arc<dyn Fn(GraphicsEvent) -> Result<(),
   RegistryError> + Send + Sync>)`, default no-op. `register_gnm_submit` attaches
   `driver.raise`. Returned events stay raised as now; an attached host returns none.
2. `GraphicsHost::present_then(&self, surface: Option<Surface>, memory: &dyn GuestAccess,
   then: Box<dyn FnOnce(Result<(), RegistryError>) + Send>)`, default: `then(present(..))`.
   - `video_out_flip::submit` moves the pending push and `complete` into `then`.
   - A flip handed to the GPU but not yet presented must count toward `FLIP_QUEUE_FULL`.
3. `AgcQueue::attach(&self, display: Arc<dyn AgcDisplay + Send + Sync>, memory: Arc<dyn
   GuestAccess>)`, default no-op, called by `register_agc_submit`. `AgcDisplay`'s
   callbacks (flip packet, safe-buffer wait, labels) must be callable from the worker
   thread.
4. Teardown: the runner's quit path calls `Graphics::close_window` before the os tears down
   memory (as now).

## F4: interpreter and recorder (docs/12 §3 F4) — plan

**Where the command thread's time goes** (F1 Neptunia run, combat, 208 frames in 10 s):
29.2 ms a frame.

| Side | Part | ms/frame |
|---|---|---:|
| interpreter (reads, prep) | reads phase (watch looks 6.7 inside) | 14.6 |
| | programs | 2.3 |
| | DMA, constant engine, packet runs, draw packets | 2.6 |
| | pool takes, buffers, texture set-ups, kept streams | 2.6 |
| | **total** | **≈22** |
| recorder (record, batches) | device set-ups (descriptors, targets) | 1.6 |
| | draws (recording) | 1.7 |
| | pipelines, batch sends, present, frees | 1.2 |
| | batch waits | 3.5 |
| | **total** | **≈8** |

The split puts the bound at about 22 ms (from 29), and F2/F3 then shrink the reads side.

**The cut:** `DeviceRenderer::draw` once its `DrawRequest` is built. The interpreter (the
F1 command thread) runs the packets, programs, reads and bindings. A bounded FIFO hands
requests to a recorder thread, which owns `RenderDevice`: targets, objects, pipelines,
recording, batch send and retirement, and present.

**What prep asks the device, and how each is answered:**
1. **Is this address a target** (`has_target`, gfx10 `check_memory`)? A draw's target
   addresses are known in its request, so the interpreter keeps the target set itself and
   adds to it when it queues a draw. The recorder makes the images as now.
2. **What textures are kept** (`kept_texture`)? The kept-texture index (keys, stamps,
   counts) moves to the interpreter, which decides on reads as now. The recorder holds the
   images, keyed the same way.
3. **Things that need the GPU's results** (`read_target`, `drawn_targets`,
   `record_overlapped`, present, read-back): the interpreter drains the FIFO, then asks.
4. **`send` and `finish`** (end of pipe, flushes): queued in order. `send` returns a `Done`
   at once. A new `Completion` waits first for the recorder to submit that batch, then for
   its fence, so P05's deferred label writes keep packet order.

**Bound:** about 2 frames of draws, a cap on request count and bytes. The interpreter waits
when the FIFO is full.

**Failure and teardown:** a recorder error is kept and answered by the next draw, send or
drain, as with F1. Close stops the interpreter (F1), then the recorder, then the presenter.

**G37 and G33:** the recorder becomes the only submitter. A present on the interpreter's
side drains first, and the `VkQueue` lock stays.

**PS4 first:** Neptunia's `renderer/` path. Then gfx10 (Tetris's `renderer/gfx10` building
5.1 ms vs device 5.5 ms), the same way.

### Steps

| Step | Files | Tests |
|---|---|---|
| 1 | new `renderer/recorder.rs` (thread, FIFO, sticky error, drain); `completion.rs` (queued `Done`) | order, back-pressure, drain, error, a `Done` that waits for its submit (CPU) |
| 2 | target set and kept-texture index on the interpreter side: `platform/render/{mod,targets}.rs`, `renderer/{mod,bound}.rs` | answers match the device's for queued draws (CPU) |
| 3 | `renderer/mod.rs` split; `executor/renderer.rs` send/finish through the recorder; `host.rs` lock order (executor, renderer, recorder, presenter) | `device_batch_scenes` 300 × 40 byte-equal (GPU) |
| 4 | gfx10 the same | `gfx10_*` device tests (GPU) |
| 5 | device suite, one Neptunia and one Tetris run | GPU, by grant |

Reads paths aren't restructured: F3 (audit-exec) changes them underneath. I merge main
before each step.

### As built (46152f2f), and where it differs from the plan

- The recorder is a second `CommandThread`. Draws count as its items, and the queue holds
  at most 640 (`renderer/recorder.rs`).
- **The kept-texture index stays on the device**, read under its lock. A queued upload
  that isn't kept yet only costs a re-read. Moving it to the interpreter wasn't needed for
  correctness.
- **gfx10:** draws that neither test nor clear HTILE, and whose depth surface has no
  waiting clear, are queued. The others drain the queue and run against the device as now
  (counted clears and checks).
- **The executor's `finish` at each buffer's end still waits** for the recorder and its
  batches. So the overlap is the recording during the buffer, and the buffer-end batch wait
  (3.5 ms a frame on Neptunia) stays on the interpreter. Moving that wait is the next step,
  if the device runs show it matters.

### Step 5 result (2026-12-04, bus 04, host 3b7f6e9c from 539945d4)

- **Device suite:** 1,471 passed. The first run also failed `device_batch_order`'s
  `a_refused_draw_in_the_middle`. The recorder refused the draw later than before: the
  interpreter had run past it, and the failure stayed for the next submit. Fixed in 539945d4
  (the check runs before queuing). The batch tests and the 300 × 40 `device_batch_scenes`
  then pass. G45 remains.
- **Neptunia** (`20261204-063550-f4-nep`): no runtime faults, ran to the limit and closed
  cleanly, with correct captures (title, combat).
  - Frames are a median **41.8 ms (from 46.5 on F1)**, p95 46.8.
  - Per frame (229 frames in 10 s): the interpreter's submit time is 24.3 ms, including its
    buffer-end waits. The recorder's phases are about 6.2 ms (draws 1.5, pipelines 0.4,
    sends 0.2, batch waits 3.6, present 0.3), plus device set-ups not timed on that thread.
  - The reads phase rose to 17.8 ms a frame (14.6 on F1): to look at next (the kept-texture
    lookup takes the device's lock).
- **Tetris** (`20261204-064217-f4-tetris`): no runtime faults; play reached at 126.6 s at a
  steady 60 fps (median 17.0 ms), with correct captures; closed cleanly.
- **Both runs are marked failed** by a harness edge: the last watch capture was asked for
  within 50 ms of the time limit (359.94 of 360 s, 329.97 of 330 s). The quit cancelled its
  pipe, and Neptunia's report then crashed on the missing reply. That's lane 3's
  `play.py`, not F4.

### Lock-free looks (46df3976) and G42's V# loads (72d9b510): correctness pair, bus 02

- **Device suite:** 1,500 passed (`PSXRS_GPU_BUS=02`). The first try ran on bus 04 by
  mistake: the tests opened `Context::create(PHYSICAL_DEVICE_INDEX)`.
  - Fixed in 757c51e8: every test device goes through `selected_index`, and
    `tests/device_selection.rs` guards it.
  - The two tests that asserted index 1 were updated (a8f86194).
  - G45 remains.
- **Neptunia** (`20261204-071937-f4b-nep`, host `06641aba`): no runtime faults, completed,
  with correct captures (title, story, combat). No program refused its V# format.
  - Frames: a median **29.9 ms** (from 41.8 on F4), p95 32.7.
  - The reads phase is 12.5 ms a frame (17.8 on F4); the interpreter's submit time is
    17.9 ms.
  - Machine load: audit-exec's game on bus 04, no builds.

### Interpreter cuts: end-of-shader put off, pool by capacity, second passes kept (bus 02)

Host 93bb8284 (6f646a61, 9b87c2f8, c6cf0dc7).
- **Device suite:** 1,503 passed. G45 is the one failure, now `[(3, 1), (0, 0), (1, 2),
  (0, 0)]` against the test's `[(2, 1), (1, 0), (0, 1), (0, 0)]`: an end-of-shader write no
  longer ends a batch.
- **Neptunia** (`20261204-074551-g3-nep`; audit-exec's game on bus 04, no builds while it
  played): no runtime faults, completed, with correct captures.
  - Frames: a median **28.9 ms** (29.9 before), p95 33.6. The interpreter's submit time is
    16.9 ms a frame (17.9).
  - Fences are 0.01 ms a frame (2.06). Memory waits rose to 1.1 ms (0.01): the title's next
    `WAIT_REG_MEM` now waits for what the end-of-shader write waited for. The net is about
    1 ms.
  - Pool takes are 0.61 ms a frame (0.95).
  - The programs phase is 1.32 ms (1.17): **the kept second pass doesn't hit.** The table
    words a draw reads change between draws (addresses inside the descriptors), so a word
    match is too strict. It costs nothing measurable; a narrower key (shape bits only, as
    `Key::with_tables` masks) is the follow-up.

### Masked second pass (3d5f4735) and G45 (59c51a7e): correctness pair, bus 02

- **Device suite:** 1,507 passed, 0 failed. `device_batch_label` passes, so G45 is closed.
- **Neptunia** (`20261204-080447-g4-nep`, host 1b84db13 on main with audit-exec's look and
  patch work): no runtime faults, completed, with correct captures.
  - Machine load during play was 27-28% (12-17% on the last run), with audit-exec's game
    on bus 04. Frames are a median 32.1 ms, p95 35.2, not comparable with the last 28.9.
  - **Interpreter ranking**, per frame (308 frames, submit time 18.1 ms):

    | Part | ms/frame |
    |---|---:|
    | watch looks (2,835 a frame, 2.95 µs each) | 8.4 |
    | programs phase | 1.85 |
    | memory waits (the title's `WAIT_REG_MEM`) | 1.03 |
    | draw packets | 0.90 |
    | buffers phase | 0.90 |
    | buffer reads (654 MB in 10 s) | 0.55 |
    | pool takes | 0.47 |
    | packet runs, kept streams, texture set-ups, DMA, constant engine, descriptors | about 1.9 |

  - Texture reads are 0 and streams are 42 MB in 10 s (G47's patching works). The looks
    didn't get cheaper per look in this run (2.95 µs, against 2.5 before). This host
    predates audit-exec's look-scan fix (04d463a4: 2.84 → 1.06 µs in its runs), so on main
    the looks should be about 3 ms.

## F5: remember each prepared draw (docs/12 §3 F5) — plan

**Why.** The interpreter is about 18 ms a Neptunia frame (about 15 with the look fix)
across about 300 draws. Every draw repeats the same work:
- two program lookups and the second-pass keys;
- descriptor and buffer reads, about 9 watch looks, pool takes;
- building the request.

Most draws repeat from one frame to the next with the same state; only memory behind them
may change.

**The recipe.** A draw's prepared request is kept with everything it was made from:
- its **signature**: both programs' addresses, both stages' user data, and the register
  words `request()` reads (targets, viewport, scissor, raster, blend, depth, primitive),
  hashed with the words kept for an exact compare;
- its **reads**: every guest range read to make it (descriptors, buffers, streams,
  indices, image tables, V#s), with the look stamp from before each read.

**A draw that matches a kept signature:**
1. One batched look over all of its ranges (audit-exec's tracking API: one call, many
   ranges, as `watch_many`).
2. If every range is unchanged, the request is made from the kept one: the same modules,
   bindings and stream sources, with buffers shared, not copied, and new pool buffers only
   where a range changed (read and compared as now).
3. Otherwise, the draw is prepared as now, and its recipe replaces the kept one.

**What doesn't change.** Equality is never taken from a hash, and any range the look can't
vouch for is read. The device still records every draw (F4's recorder).

**Steps** (lane 1; gpu `renderer/`):

| Step | What | Size | Check |
|---|---|---|---|
| 0 | Count the repeat rate: per frame, draws whose signature matches a kept recipe, and of those, how many had all ranges unchanged. A progress line, no reuse. | S | one correctness run gives the rate. **Steps 1-3 only if it is high** (most draws repeat) |
| 1 | Shared request buffers: bound and stream bytes as `Arc<[u8]>` (now `Vec<u8>` from the pool), so a request can be made again without copying. `request.rs` is audit-exec's: I name the change to them first. | M | the 300 × 40 batch scenes, byte-equal |
| 2 | The recipe store and the batched look on a hit (`renderer/recipe.rs`, `renderer/mod.rs::request`). | M | CPU: a hit, a changed range, a changed register; device suite |
| 3 | gfx10 the same, for Tetris's vertex stages. | M | `gfx10_*` device tests |

**Not in this plan.** Push descriptors and addresses as push constants (the rest of docs/12
F5) change the device side; they come after, if the recorder becomes the bound.

**Binding constraints** (audit-exec, 2026-12-04; it reviews the `request.rs` diff):
- **Shared buffers:**
  - A kept or shared buffer is never changed; patched bytes go into a new buffer.
  - Pool reuse never hands out a buffer that a request or a kept copy still holds.
- `TextureBytes::{Kept, New}` keep their meaning (`New` is bytes read or patched after this
  use's look), and `KeptTexture::bytes()` and `stamp()` stay.
- **Stamps:** each recipe range's stamp is the look made before that range was read. Recipe
  code never compares stamps itself: "unchanged" comes only from the tracker.
- **One batched look per draw,** never across draws or across a CPU-visible point.
- **A changed range** goes through the existing read paths, or is read whole; nothing goes
  around them. Those paths are `kept_patch::changed_bytes` / `watched_range` and
  `texture_patch::texture_bytes_since`.
- `written_since` is called after the batched look, before that range is read.
- The `Ordered` and `Checked` wrappers keep forwarding `watch_many` and `written_since`.

### Step 0 result (2026-12-04, bus 02, `20261204-083351-f5s0-nep`): the gate is not met

Per 10 s window (7440b05f, reverted in 1acba406):

| Scene | Signature made before | Same bytes as well |
|---|---:|---:|
| Title, menus | 94-100% | 83-96% |
| Story, animated | 98-100% | about 22% |
| Story, still | 83-99% | 74-90% |
| **Combat** | **40-68%** | **10-45%** |

- The counter hashed every bound byte, kept textures whole, on every draw: about 620 µs a
  draw. Combat fell to 5 fps and the route's tutorial check failed. No runtime faults.
  Reverted, so it can't slow anyone's progress runs. The combat figures are from those slow
  frames.
- **F5 as planned (reuse a whole request when nothing changed) is a no-go:** in combat, at
  most 45% of draws keep their bytes.
- Most draws do keep their **signature** outside combat (83-100%), and 40-68% in it. A
  narrower recipe would still pay: signature → modules, second passes, read plans and
  binding layout, with every range read as now (through the patch paths). It saves the
  programs phase (1.85 ms) and the per-draw plan work, not the reads.
- Watch looks in the same run: 160-180 ms per 10 s with audit-exec's look fix (2.6 s before).

## What separates Neptunia's combat from 16.7 ms (2026-12-04, bus 04, `20261204-084015-rank-nep`)

`neptunia-play`, host f3ddda74 (main b82c4587), progress and the thread-1 sampler on,
nothing else of mine running. Combat windows have a median of 26.3-27.7 ms. Two stalls
(5.8 s and 8.7 s), and the audio check failed on them (325 underruns); no runtime faults.

**One steady combat window (379 frames in 10 s, 26.4 ms a frame):**

| Who | What | ms/frame |
|---|---|---:|
| guest thread 1 | its own code (lifted 45%, runner 8%, outside 1%) | **14.2** |
| guest thread 1 | waiting in `sceKernelWaitEqueue` (45%, one call site) | 11.9 |
| interpreter | submit time | **11.6** |
| recorder (beside it) | draws 1.6, batch waits 1.9, pipelines 0.4, other 0.6 | 4.5 |

**The frame is serial:** the guest's own work, then it waits for its own buffer while the
interpreter runs it (11.9 ms of wait against 11.6 of interpreter). Even an interpreter of 0
leaves about 14.2 ms of guest work plus the GPU. **16.7 needs both:** the interpreter down to
about 2 ms, or work that overlaps the guest's.

**The interpreter's 11.6 ms:**

| Part | ms/frame |
|---|---:|
| watch looks (2,820 a frame, 1.0 µs each) | 2.83 |
| programs phase | 1.32 |
| memory waits (`WAIT_REG_MEM`, for the GPU) | 0.97 |
| draw packets | 0.71 |
| pool takes | 0.43 |
| buffer reads (774 MB in 10 s) | 0.51 |
| tracking | 0.52 |
| packet runs, kept streams, texture set-ups, DMA, constant engine, descriptors | about 1.6 |
| the rest of the phases (reads and buffers bookkeeping) | about 2.7 |

**Next cuts, each with an upper bound on the frame:**
1. **One batched look per draw** instead of about 9 (audit-exec's API, `watch_many` with the
   tracker's own answer). Bounded by the 2.83 ms of looks; about 2 ms if a batched look costs
   about two single ones.
2. **The narrower recipe** (signature → modules, second passes, read plans, binding layout;
   every range read as now). Bounded by programs 1.32 plus the plan work, about 1.5-2 ms in
   all.
3. Both cut the wait one for one, which takes the frame to about 22-23 ms. **The rest, past
   16.7, is the guest's own 14.2 ms**: lifted code and the runner, which is the recompiler's
   and the runtime's work, not the GPU lanes'.

**The two stalls (5.8 and 8.7 s) were CPU starvation.**
- In the stall window: 4 submits and 187 ms of our submit work in 10 s. Thread 1 was
  sampled 696 times instead of about 6,000.
- Machine load was 81-100% (12-43% around it): audit-exec's game on bus 02 and other lanes'
  builds. Lane 2's bus-04 launch (08:49:17) came after both.
- The 780 textures (503 MB) re-read after it came from a host older than audit-exec's
  in-flight fix (1258ec05). They are to be checked again on a host from main.

## Cut 2 result: dropped

`20261204-085932-cut2e-nep` (bus 04, host b2ff98af):
- **Correctness:** the route passed and there were no runtime faults. The audio check failed
  on 4 stalls of 1.2-3.6 s (99 underruns).
- **Combat:** a median of 26.8-29.0 ms. The interpreter's submit time is 12.4 ms a frame.
- **The programs phase was 1.46 ms a frame (1.32 before),** with the new "program checks"
  timer taking 0.26 ms out of it. Building and hashing the key wasn't the cost, so the
  recipe is out (removal committed after b27d2812); the timer stays.
- What the phase still holds, by the code: the fetch pointer's read, the image-table
  second pass (table reads and their comparison), both stages' links (route vectors, their
  hash and lookup), and the draw's start of measuring. Not separated yet.

## Cut 1 plan: one exact-range look per draw (for audit-exec's review; no code in its files until it agrees)

**Now.** Each binding's read makes its own look: textures (`texture_watch::since`), streams
(`kept_streams`), buffers (`bound.rs`). That's about 9 looks a draw, 2.83 ms a combat
frame. The per-draw batch (`look_batch.rs`) guesses ranges from the last draw of the same
programs, and hits about 18%.

**Two passes, in `bindings.rs` and `bound.rs`:**
1. **Ranges.** Read the draw's descriptors (as now) and work out every range it will read:
   each T#'s bytes, each V#'s reach, each stream's reach, the indices. Nothing is read from
   those ranges yet.
2. **One look.** A single `watch_many` over exactly those ranges, each with the stamp its
   kept copy was made after. One call per draw, never across draws or a CPU-visible point.
3. **Reads.** Each binding takes its own answer.
   - Unchanged means the kept bytes are used, as now.
   - Changed means `written_since`, then the existing paths: `kept_patch::changed_bytes` /
     `watched_range`, `texture_patch::texture_bytes_since`, or a whole read.

**What changes in audit-exec's files.** `texture_watch::since` and the `kept_streams` lookups
take an answer the caller already has, instead of looking themselves. The present form
stays for every other caller. The stamps, `TextureBytes::{Kept, New}` and the patch paths
don't change.

**Bound and check.** The upper bound is 2.83 ms a combat frame, about 2 ms if one batched
look costs about two single ones. Checks: `watch_check`'s disagreements stay 0, the 300 ×
40 batch scenes stay byte-equal, and a Neptunia correctness run.

## Cut 1 result (2026-12-04, bus 04; be15260e, 3ce56d2f)

As planned, with these details:
- The first pass (`renderer/draw_looks.rs`) reads each plan's descriptor words once for both
  passes, and keeps each texture's set-up with the kept texture it looked since
  (`draw_words.rs`). The recorder can keep a newer stamp between the passes; without this
  the second pass's look differed from the batched one.
- A stream's reach uses the index ends kept with the kept index bytes; when the indices
  changed, a stream whose range moved looks by itself. Those are timed as **lone looks**.
- The learned per-program plans (`LOOK_PLANS`) are gone.

**Exactness** (`20261204-093526-cut1-check2`, `PSXRS_WATCH_CHECK=1`): route passed, no
runtime faults; **0 disagreements and 0 unknown in every kind** (textures 1.35 M uses,
streams 3.12 M, programs 0.85 M, indices 0.48 M; patched streams 297 k, 0 different). Lone
looks 0-7 per 10 s. Device suite: 1,508 passed, 0 failed.

**Speed** (`20261204-094456-cut1-nep`, plain; combat 235-300 s at load 13-17%):

| | rank-nep (before) | cut 1 |
|---|---:|---:|
| looks a frame | 2,820 | 755 (300 draws: 1 batch each, the rest program looks) |
| look time a frame | 2.83 ms | 1.74 ms (2.3 µs a call) |
| lone looks a frame | — | 0.1 |
| interpreter submit time a frame | 11.6 ms | 11.2 ms |
| combat median | 26.3-27.7 ms | 25.4-26.5 ms (p95 30.5-31.1) |

- From 310 s another load took the machine to 55-74%; our process fell to 32% CPU and
  frames to a 93 ms median (starvation, as in rank-nep's stalls), so only 235-300 s counts.
- What is left of the looks is mostly the programs' (`sources.rs`, about 1.5 a draw, in
  the programs phase before the descriptors are known). The average call is 2.3 µs against
  1.0 before, as a batched call covers several ranges; batched and program looks share one
  timer, so their split isn't measured.

## The interpreter after lift speed (2026-12-04, bus 04, main's lift build)

Package `neptunia-slots` built again from main (lift speed), new timers (0390550b, ac09d740,
c6d5ab0f). Combat rows 230-470 s, load 9-12%.

**Ranking** (`20261204-101429-rank2-nep`, 12,537 frames; combat median 17.6 ms, p95 32.3):

| Part (interpreter) | ms/frame | per frame |
|---|---:|---:|
| submit time | **10.48** | |
| batched looks | 1.54 | 284 calls (5.4 µs each) |
| first passes (own) | 1.46 | 305 draws |
| bindings (own) | 1.02 | 609 |
| wait flushes (draws done before a wait) | 0.98 | 1 |
| phases (own) | 0.98 | |
| draw packets | 0.74 | 305 |
| streams (own) | 0.70 | 305 |
| tracking | 0.52 | |
| program looks | 0.43 | 482 (0.9 µs each) |
| pool takes | 0.42 | 2,713 |
| packet runs, texture set-ups, program checks, DMA, kept streams, constant engine | 1.5 | |

- **Batched looks are page-bound, not gap-bound** (`PSXRS_WATCH_GAPS`): over the last
  100,000 calls, 941 k looks over 61.0 M pages, and the reports queried 43.7 M pages: about
  440 pages a call, fewer than the looks' own because they overlap. The cost tracks pages
  queried and compared (about 12 ns a page), so a smaller merge gap would not help.
- Wait flushes: every combat frame has one wait whose word is met before the draws finish.
  Skipping the finish there (534cd23c, reverted in 23b89141) only moved the same GPU wait
  to the buffer's end (10.48 → 10.38 ms, median unchanged).
- The end-of-pipe batches were waited for almost whole: 6 a frame, GPU 0.32 ms each,
  waited 0.31 ms. Each started on the GPU only when its end-of-pipe write ended it.

**Cut: 16-draw batches** (`20261204-103704-batch16-nep`): the device starts on a buffer's
draws while the rest are still read, so a wait or an end-of-pipe write finds at most 16
left. Route passed, no runtime faults.

| | 128 draws | 16 draws |
|---|---:|---:|
| interpreter submit time | 10.48 ms | **9.86 ms** |
| wait flushes | 0.98 ms | 0.21 ms |
| end-of-pipe batch waits (10 s) | 973 ms | 253 ms |
| GPU time (10 s) | 1,748 ms | 1,727 ms |
| combat median | 17.57 ms | 17.37 ms |

**Past 9 ms.** What is left over 9 ms is mostly the batched looks' 1.58 ms, which is the
tracker's per-page work (audit-exec). The rest is spread out with no single part over 1 ms:
bindings 1.02, first passes 0.94 (descriptor words 0.44, kept-texture lookups 0.17), draw
packets 0.71, streams 0.65.
