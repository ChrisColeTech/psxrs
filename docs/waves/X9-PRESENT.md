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

## Built

(filled as work lands)
