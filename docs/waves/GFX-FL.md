# GFX-FL: the picture of inFAMOUS First Light on macOS

Main tree, branch `macos`, from 0327d3fa. Title CUSA00575 (`games/FirstLight/FirstLight_data`),
`lift` backend on MoltenVK. Frame rate is not this wave's.

## Plan

1. Build the defect list from the capture sheets (`build/play/*/sheet-*.png`), docs/20 §7-9, §15
   and docs/16, against frames of the console's own picture.
2. Find where in the frame each defect first appears: dump every pass's targets of one frame
   (`PSXRS_DIAG_PASS_DUMP`, below) and look at them in order.
3. Fix in source, worst first; a test for each; a harness capture for each.

The title screen (scenario `firstlight-smoke`, 20 to 60 s) shows the scene defects, so a turn is
one to two minutes; `firstlight-walk` (9 minutes) is for the pier and the street.

## Tools added (both off unless asked for)

- `PSXRS_DIAG_PASS_DUMP=<folder>:<first>:<last>`
  (`crates/gpu/src/services/platform/render/pass_dump.rs`): for the traced draws numbered
  `first..=last`, at each change of target set, the raw level-0 bytes of the pass just ended
  (`out`) and of the targets the new draw samples (`in`), as
  `<draw>-<out|in>-<address>-<format>-<w>x<h>.bin`.
- The draw trace prints each dispatch: `draw trace dispatch <hash> groups [..] after draw <n>`
  (`crates/gpu/src/services/renderer/dispatch_trace.rs`).

## The frame at the title (about 370 draws)

Shadow depth (0x904200000, 0x900100000); G-buffer to 0x8f9a00000 (albedo), 0x8fa200000,
0x86bd88000, 0x8fb1f0000, 0x8fb9f0000 and depth 0x86b218000; the tiled lighting dispatch
(program a2fcc356, groups [120, 68, 1]) into the HDR target 0x8fc9e0000 (`16_16_16_16` float,
T# selects blue, green, red, alpha); forward skin and hair; particles; the bloom chain; exposure
(dispatch a8b68717); tone map (pixel 46335d73) to 0x8f9a00000; pixel 9c75f6a3 to 0x86bd88000;
UI; film grain (7569e7b0); pixel 529286b5 encodes sRGB into the display buffer 0x86cd78000.

## Defects

### 1. Red and blue of the lit scene change places (the "pink hair" report)

Seen: blue city lights and fog and a blue-grey dock where the console shows warm orange lights
and a brown dock; the hair's purple dye turned pink-red.

Root cause: a dispatch's `image_store` wrote the program's channels to the image's components in
order. A storage view takes no channel selects in Vulkan (`stored_surfaces.rs::shown_target`,
`stored_parts.rs::view`), and neither compute translator moved the channels itself, while every
sampled view of the same T# applies its selects (`textures/target_views.rs::target_channels`).
The lighting dispatch reads the HDR target through selects and stored it without: measured in
the pass dump, the target's mean (R, G, B) went from (0.557, 0.712, 1.694) before the dispatch
to (1.728, 0.733, 0.578) after it, and the per-channel maxima (12360, 19536, 61408) came out as
(61408, 19536, 12360).

Fix: the order of a stored image (`shader::store_order::StoreOrder`, per program channel the
view's component, or constant 0 or 1) is computed where the dispatch binds the image, from the
selects a sampled view over the same image would be made with
(`crates/gpu/src/services/renderer/textures/store_order.rs`,
`renderer/compute_store_orders.rs`; a blue-first device format over a swapped target gives the
plain order). The lane path's module is compiled for it (`ShaderRegisters::store_orders`,
`LaneFor::orders`; `backend/spirv/image_order.rs` moves a store's channels and the channels of
a read through the storage binding). The wave model reads it from the params at run time
(`PARAM_STORE_ORDER_WORD`, `wave/emit/image_order.rs`). reference-matched: shadPS4 applies the
inverse of the T#'s selects to an image write and the selects to a storage read; no code taken.

Tests: `crates/shader/tests/store_orders.rs` (the order's arithmetic; both translators' modules
validate), `crates/gpu/src/services/renderer/tests/store_order.rs` (order from T# and target
format), `crates/gpu/tests/store_channel_order.rs` (device: both paths store red third through
a blue-first T#).

Capture: `build/play/20261211-100458-g3-order/game/captures/005-boot.png` (warm lights and fog;
before: `build/play/20261211-093842-g1-trace/game/captures/`).

### 2-5: see the sections added below as each is diagnosed.
