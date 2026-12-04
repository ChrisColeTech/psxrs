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

## Built

| Commit | What | CPU evidence |
|---|---|---|
| `cbf4402` | `fe98465` transfer-only views | `image_allocation` unit test |
| `82a7887` | `9ab9c8d` per-image ownership, close gate, detach before `DestroyWindow` | gpu/front/cli tests, clippy, style |
| `288c83b` | `2655cca` typed `LifecycleStop`, without `RenderUse` | same, plus `present_close`, close-gate and graphics close tests |
| `ae41469` | G40 close-order lines; fixture reply contract | `reply_ends_at_disconnect_only_when_terminated` |
| S4 commit | P07b: `present/fill.rs`; `Swapchain::present` records the fill before the blit; the fill runs alone only when nothing was acquired; `present_image` seam; `Commands` submission count (test builds only) | gpu tests; the fixture part `tests/one_submit.rs` is device-only |

**Device-unproven until the granted fixture run:** 1,000+ presents with resizes, minimizes
and close and no `00067` or new VUID; the close-order lines in the fixture's output; one
submission per target and per surface present (32 frames each per lifetime, plus 2 while
minimized); retained read-back byte-equal to the frame just presented, every frame.
