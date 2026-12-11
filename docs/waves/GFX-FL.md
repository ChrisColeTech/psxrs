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

### 2. The whole picture washed out, white outlines on every silhouette, white blobs on lights

Seen: greys where the console is black, heavy visible grain, a white line round each
character and ledge and white dots on the small city lights.

Root cause: one missing piece of sampler state. `SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA` (S# word
0, bit 20) makes the console decode sRGB in what the sampler reads, whatever the T#'s number
type; it was ignored. Two passes of the frame depend on it:

- The last pass (pixel 529286b5) samples the finished frame 0x86bd88000 through S# word 0
  `0x100892`, which has the bit, and then encodes sRGB itself. Undecoded, the finished picture
  was encoded a second time: the washed look, and the grain lifted with it.
- The anti-aliasing pass (pixel 9c75f6a3, FXAA) writes a pixel it finds no edge at as it read
  it through the plain sampler in `s[8:11]`, and a pixel on an edge as what it read through a
  second sampler (`s[28:31]`, from its table) encoded to sRGB. That is the same value only if
  the second sampler decodes. Undecoded, exactly the edge pixels came out encoded: in the pass
  dump 85 % of the pixels the pass changed are `encode(input)` to within 0.05.

Fix: where a draw's stage is compiled for its T#s (`renderer/stage_second.rs::degamma`), the
samplers whose S# has the bit are listed by binding, with the images whose T# is sRGB already
(`ShaderRegisters::degamma`, in the module key). The module decodes the red, green and blue of
a sample through a listed sampler, unless its image is listed
(`crates/shader/src/backend/spirv/image_degamma.rs`). In the module and not in the view
because one T# is sampled through both kinds of sampler in one program.
reference-matched: shadPS4 keeps `force_degamma` and decodes in the shader when the image is
not an sRGB one; no code taken.

Tests: `crates/shader/tests/sampler_degamma.rs` (three powers for a listed sampler, none
otherwise, never twice), `crates/gpu/tests/device_degamma.rs` (device: a draw through a
forcing sampler shows the decoded colour; an sRGB T# is decoded once).

Capture: `build/play/20261211-102036-g5-degamma/game/captures/005-boot.png` (black sky, no
outlines; before: `build/play/20261211-100458-g3-order/game/captures/005-boot.png`).

### 3. Characters and ledges lit as flat black shapes

Seen: the man on the title's ledge and the ledge itself black with no shading; the same in
the pier cutscene.

Root cause: the G-buffer's second target (0x8fa200000, `16_16_16_16` UNORM, the normals) is
written by a compressed export whose registers `v_cvt_pknorm_u16_f32` packed: two unsigned
normalized 16-bit integers each, as `SPI_SHADER_COL_FORMAT` says for that target (5,
`UNORM16_ABGR`). The gfx7 translator read every compressed export as halves
(`translate/export.rs`: "16-bit floats in every program seen"). A word of 0x3c00 or more is a
half of 1.0 or more and a word of 0x8000 or more a negative half, so the target held 0 or
65535 nearly everywhere (on a character's back: 23788 of 36000 texels 65535 in the first
channel, 34308 exactly 0 in the second) and the lighting dispatch had no normals.

Fix: a gfx7 pixel module is compiled for the targets whose format in
`SPI_SHADER_COL_FORMAT` (0xa1c5) is a normalized 16-bit one
(`crates/gpu/src/services/renderer/module_key_pixel.rs`), and the translator reads such a
target's compressed export as normalized integers, with the code gfx10 already had
(`translate/gfx10/color.rs::packed_channels`). Every other field of the register is cleared
in the key, so no new module is compiled for a format that changes nothing.

Tests: `crates/shader/tests/gfx7_normalized_exports.rs` (what the target receives for format
0, 4, 5 and 6, and that a field is its target's own),
`module_key_pixel.rs::tests::only_the_normalized_targets_are_kept`.

Capture: `build/play/20261211-103343-g7-norm/game/captures/005-boot.png` (the hoodie's print
and the ledge are lit; before: `build/play/20261211-102036-g5-degamma/...`). After the fix the
same patch of the character's back reads as a smooth spread in all four channels.

Not covered by defect 2's fix: a compute dispatch's samples (the lane path and the wave
model do not read the bit), a sampler the program builds in registers, and a bindless table of samplers.

### 4. Patches of pure green (a triangle between the title's two figures; blobs in cutscenes)

Seen: a flat bright green triangle at about (1526..1554, 742..755) of the title, and larger
green blobs on hair in the pier cutscene (`build/play/20261211-102426-g6-walk` captures 009,
010).

Where: not the lighting dispatch. Dumping the HDR target after every forward draw
(`PSXRS_DIAG_PASS_DUMP_EACH`) names one draw, a hair card (pixel 573f4807, additive blend):
red and blue of the texels it covers do not change, green changes by about -510, a smooth
ramp. -510 is the world position's y.

Root cause: the program sets `v4..v6` to 0, alpha-tests (`s_and_saveexec_b64`), and inside the
narrowed EXEC interpolates attributes into registers it reuses, `v5` among them, before the
lit colour is written to `v4..v6` and exported. The hardware writes a VGPR only in the lanes
EXEC has, so a lane that failed the test still holds 0 and adds nothing. The translator's
`v_interp_p1_f32` puts a half-way value in the register that replaces it whole
(`translate/access.rs::replaces`, so the `p2` can check its partner), and the `p2` then
replaced that: the pair wrote every lane. A failed lane's green was the interpolated
attribute (in the module: `OpSelect %113 <lit green> <attribute 3.y>` where red and blue
select 0).

Fix: `crates/shader/src/translate/interpolate.rs`: a `v_interp_p1_f32` under a mask that is
not known true remembers the word the register holds (`Registers::interpolating`), and the
`p2` writes the attribute in the lanes that run and that word in the others.

Test: `crates/shader/tests/masked_interpolation.rs` (a failed lane exports what the register
held; an instruction between the halves changes nothing; an unmasked pair is the attribute
alone). It fails without the fix with -510 for 0.25.

Capture: `build/play/20261211-110344-g14-interp/game/captures/005-boot.png` (no triangle;
before: `build/play/20261211-103647-g8-green/game/captures/005-boot.png`).

## Looked at and not a defect

The hair at the pier under the flashlight is pink-red in this port
(`build/play/20261211-103905-g9-walk/game/captures/016-pier.png`) and in the console's own
picture of the same scene; out of the light it is dark in both. What the "pink hair" report
showed was defect 1 (red and blue exchanged over the whole lit scene) and defect 2.

## The walk with all four fixes

`build/play/20261211-110531-g15-walk`, captures 001 to 024: the
opening cutscene (006, 007: skin, hair and the grey hoodie shaded, no green), the pier
cutscene (009, 010), the pier in play (012 to 024). No capture has a green patch; what a
green count still finds in 020 to 024 is the city's own lights.

Still open, seen in that walk and not explained:

- 018 to 024: pale upright bands across the picture, as of a see-through sheet (about a
  sixth and a half of the way across in 020).
- 017: one frame during the camera turn where the hair is bright pink and the rest of the
  scene nearly black.
- docs/16's see-through faces, 16-pixel hair blocks and halos were not looked for one by
  one; none shows in these 24 captures.

## More tools (off unless asked for)

- `PSXRS_DIAG_PASS_DUMP_EACH=1` with the pass dump: every draw in the range is written, not
  only a change of targets, so the draw a wrong texel first shows after can be named. Draw
  numbers move by a few tens between runs: take a wide range.
- `PSXRS_DIAG_SHADER_SPIRV` now also writes a draw module the module store already held
  (`modules_compile.rs`); before, a second run wrote none.
