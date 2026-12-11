# GFX2-FL: the remaining wrong pictures of inFAMOUS First Light on macOS

Worktree `/Users/chris/Projects/psxrs-gfx2`, branch `gfx2`, from `macos` at 4a653e77. Title
CUSA00575 (run from `/Users/chris/Projects/psxrs/games/FirstLight/FirstLight_data`), `lift`
backend on MoltenVK. Frame rate is wave FPS-FL's, not this wave's. Follows
`docs/waves/GFX-FL.md`; its method (per-pass and per-draw dumps, skip switches) is used here.

## The order, as given

1. Pale upright translucent bands across the picture in pier gameplay (`g15-walk` 018-024).
2. One frame with bright pink hair on a near-black scene during the camera turn (017).
3. The gpu device suite on MoltenVK: which failures beyond the known eight predate GFX-FL
   (base 917b201c) and which GFX-FL introduced; fix the latter.
4. GFX-FL's named gaps: `FORCE_DEGAMMA` for dispatch samples, register-built samplers and
   sampler tables; gfx7 Uint16/Sint16 compressed exports; a device test for the UNORM16
   export; the gfx10 masked interpolation pair.
5. Older rows of docs/16 (§0 C1-C3, §5.3) and docs/20 §7-§9: check against fresh captures,
   close or fix.

Each row ends as a committed fix with a test and a capture, or as proof the console draws it
that way.

## Tools added

- `PSXRS_DIAG_AT=<seconds>:<draws>` (`renderer/trace_window.rs`): the draw trace is quiet
  until that long after the first draw, prints that many draws, and the pass dump's range
  counts from the window's first draw. The pier is seven minutes into a run and its draw
  numbers differ from run to run; without the window a trace of it is tens of gigabytes.
- `scripts/scenarios.toml` `firstlight-turn`: the walk to the pier, then a camera turn with a
  capture every 0.4 s, twice, and a still.

Runs (all under `build/play/` of this worktree):

| run | what | binary |
|---|---|---|
| `20261211-113019-t1-turn` | trace and pass dump of 3200 draws at 462 s (`build/s1fl/t1/dump`) | base + tools |
| `20261211-114614-t2-larger` | plain | row 1 fix |
| `20261211-120645-t3-exposure` | trace of 40000 draws from 409 s (after the turn) | row 1 and row 4 fixes |
| `20261211-121711-t4-exposure` | trace of 30000 draws from 399 s (before the turn) | the same |

A traced window runs under one frame a second, so the captures of t3 and t4 inside it are
of nearly the same frame; `041-still.png` of each is after it.

## Rows

### 1. The pale upright bands: fixed

**What it was.** A see-through copy of the scene's upper-left quarter at twice the size,
over the whole picture (t1 `041-still.png`: the boat's rail and posts again, doubled, across
the dock).

**Cause.** The game reuses one block of memory for targets of several sizes inside a frame.
`0x8fd9d0000` is, in order: the lighting dispatch's 1920 x 1080 output (a2fcc356, 120 x 68
groups); a 1920 x 1088 colour target for glass (29c851e0) and hair (dd80372e); and a
1024 x 576 target of the half-size post chain (6ad2f056, 70b35125). The frame ends with the
1024 x 576 target there. The next frame's lighting dispatch then stores through its
1920 x 1080 T#. `Texture::part_of` takes a T# no smaller than the target as the whole target,
so the dispatch was bound the 1024 x 576 image and its store reached only that corner of the
lit scene. The two draws that read the result through the same 1920 x 1080 T# (c0edcaf3, the
half-size copy, and 0d08aae1, which blends the lit scene into the HDR target `0x8fc9e0000`)
sampled the small image with coordinates of the large one: the corner, stretched.

Evidence: t1 trace, `draw trace texture 2: 0x8fd9d0000 1920x1080` at draw 2629591 right
after `dispatch a2fcc356`, while the pass dump writes that address as
`2629591-in-8fd9d0000-R16G16B16A16_SFLOAT-1024x576.bin`, whose picture is the upper-left
1024 x 576 of the lit scene at full scale; `2629627-out-8fc9e0000` already holds the ghost.

**Fix.** `crates/gpu/src/services/platform/render/stored_larger.rs`: a dispatch that stores
through a T# wider or taller than the drawn colour target at its address replaces the target
with one of the T#'s size (sides rounded up to whole micro tiles, so the 1920 x 1088 draws
that follow keep it), zeros before the dispatch, as `RenderDevice::ensure` does for a draw
into a target of another shape. Commit 6060dff7.

**Test.** `services::platform::render::stored::stored_surfaces::tests::larger` (device):
`a_store_through_a_larger_texture_makes_the_target_that_size` fails without the change
(`the T#'s size`: the target stays 64 x 64); `a_store_through_a_texture_of_the_targets_size_
keeps_what_was_drawn` holds the other side.

**Captures.** Before `20261211-113019-t1-turn/game/captures/041-still.png` (and 019-040),
after `20261211-114614-t2-larger/game/captures/041-still.png` (019-040): no doubled copy; the
boat, rail and dock are drawn once.

### 2. The dark frame with bright hair in the camera turn

**Not a renderer defect: the game's exposure, and hair in the flashlight's beam.** With the
row 1 fix the frame is still there (t2 `018-turn.png`): the hair bright, the rest dim, the
reticle and the map at full brightness.

- The dimness is the exposure the game gives its tone map. The tone map draw (pixel
  46335d73) takes a scale in its second constant buffer's first word, written by the game's
  CPU code each frame. Traced with the flashlight's glare in view (t4,
  `20261211-121711-t4-exposure`, ten consecutive frames): 16.11, 16.26, 16.44, 16.61, 16.70,
  16.63, 16.37, 15.94, 15.38, 14.75. Traced on the dark dock after the turn (t3,
  `20261211-120645-t3-exposure`): 84.45 for fourteen frames, its ceiling, then 84.21, 83.59,
  82.70, 81.59, 80.37, 79.12 as the view brightens: a value the game moves a little each
  frame. The start of play looks into the flashlight, so the scale is about 16; the turn takes
  the glare out of view, and the first frames after it are drawn at a fifth of the scale the
  dark dock settles at.
- The captures follow it (t2, mean luma of the picture, one capture about every 1.8 s at this
  port's 10 frames a second): 71 (016, glare), 71 (017), 11.5 (018, the dark frame), 23
  (019), 37 (020, the beam crosses the floor), 31, 21, 20, 20 (settled). The scene in 018 is
  whole (rails, boats, the buoy, motion blur) and evenly dim; the reticle and map, drawn after
  the tone map, are not dimmed.
- The hair is bright because the flashlight is on it (016 to 018 look into the beam; 019 on,
  out of the beam, it is dark). GFX-FL compared this with the console's picture: pink-red in
  the light, dark out of it, in both (`docs/waves/GFX-FL.md`, "Looked at and not a defect").
- On the console the same recovery takes the same number of frames at 30 a second, a fraction
  of a second; here it lasts one or two captures because the port runs the pier at about
  10 frames a second (FPS-FL's row).

No fix. What is not held: the scale's values in the dark frames themselves (the trace slows
the game to under a frame a second and the game then turns the camera less, so the traced
frames of t4 stay in the glare), and a console capture of this very moment.

### 3. The device suite on MoltenVK: nothing GFX-FL introduced

The suite was run at HEAD with `--no-fail-fast` (139 test binaries; log kept in the session's
scratch folder, summary here) and compared with
`/Users/chris/Projects/psxrs/build/s1fl/device-tests2.log` of 05:44, four and a half hours
before GFX-FL's first commit (6c4efa28, 10:13).

Why 55 binaries fail and not eight tests: every `gfx10_*` binary, `gfx7_arithmetic` and the lib
compile the platform's sources and so run the platform's own tests again. The eight known
platform failures are counted once for the lib and again in each of those binaries
(15 binaries run all eight; 40 run the three that need no render device). They are, with the
device's reason:

| test | reason on MoltenVK |
|---|---|
| `device_order::every_device_is_placed...` | the test opens `libvulkan.dylib` by name, which this host does not have on its library path |
| `extras::a_device_that_has_them...` | no compute derivatives, no conservative raster |
| `depth_bias::a_conservative_draw...` | no conservative raster |
| `depth_ranges::...depth_clamp...`, `...depth_range...` | no depth clamp control, no unrestricted depth range |
| `barriers::a_draw_samples_its_own_depth_only_read_only` | the draw samples a copy of its depth (Metal cannot sample an attached depth, `docs/waves/M7.md` §23), so two layout changes are recorded where the test wants none |
| `stored_surfaces::a_store_through_the_srgb_view_is_refused_by_name` | the device reports storage for the sRGB format, so nothing is refused |
| `buffer::a_read_back_buffer_is_quick_to_read` | timing: shared memory reads both buffers equally fast |

Beyond those, 57 tests fail in their own binaries (51 in the old log, plus the six named
below), by four causes, each the device's:

| cause (the test's own message) | tests |
|---|---|
| `a rectangle list, which needs geometry shaders and pipeline statistics, on this device` | `device_batch_label`, `device_batch_order`, `device_constants`, `device_texture_reads`, `gfx10_batches`, `gfx10_frame`, `gfx10_htile*`, `gfx10_linear`, `gfx10_depth_*`, `gfx10_quad`, `gfx10_report_depths` and the like: 69 messages |
| Metal: `cannot reserve 'buffer' resource location at index 0` (compute pipeline creation, -3) | 17 wave tests: `gfx10_bcnt`, `_elect`, `_lane_zero`, `_load_after_store`, `_mbcnt`, `_shared_swap`, `_wave_or`, `_vccz`, `_typed_loads`, `_shared`, `_readlane`, `_range_checks`, `_first_lane`, `_cross_lane`, `_thread_private`, `_lanes`, `_buffer_atomics` |
| `a dispatch that binds a bindless table of images, on a device without arrays of them and null descriptors` | `gfx10_table_images` (2) |
| Metal's float results: `v_min_f32`, `v_med3_f32`, `v_min3_f32`, `v_cmpx_lg_f32`, `s_cbranch_vccnz`, `v_fract_f32` on NaN and signed zero | `gfx10_arithmetic`, `gfx7_arithmetic` (2) |

Against the 05:44 log: every failing test of that log fails now for the same message, and no
test that passed there fails now. Twelve binaries of today's run are not in that log
(`gfx10_bcnt`, `_elect`, `_formats_half`, `_guarded_access`, `_lane_zero`,
`_load_after_store`, `_loop_bcnt`, `_loop_exits`, `_mbcnt`, `_part_stores`, `_shared_swap`,
and GFX-FL's new `device_degamma`, `store_channel_order`); the six of them with a test of
their own failing (`_bcnt`, `_elect`, `_lane_zero`, `_load_after_store`, `_mbcnt`,
`_shared_swap`) fail with the Metal buffer-location message above, which the old log has
eleven times for their sibling tests; GFX-FL changed no buffer binding. `batch_timing::
gpu_time_grows_with_draws` failed then and passes now (flaky, as known). GFX-FL's own device
tests and this wave's pass: `device_degamma`, `store_channel_order`,
`device_normalized_exports`, `lane_path_images`, `wave_model`.

So: no failure is GFX-FL's; all are capabilities MoltenVK lacks or Metal's own behaviour,
and all predate it. Nothing to fix under this row. The base worktree build was not needed.

### 4. GFX-FL's named gaps

**`FORCE_DEGAMMA` for what a dispatch samples: fixed.** A dispatch's sample through an S#
with word 0 bit 20 was left encoded on both compute paths.

- Lane path: `renderer/degamma.rs` holds the one rule (the samplers that force it, the images
  whose views decode already) for a draw's stage (`stage_second.rs`) and a dispatch
  (`compute_lane_for.rs`); the list is part of the lane module's key (`LaneFor::degamma`,
  `compute_lane_run.rs`), and the module decodes as a draw's does. A gather is decoded too
  (`backend/spirv/image_degamma.rs` `degammaed_gather`: all four values when the gathered
  channel is a colour, none for a compare).
- Wave model: its modules read S# and T# words at run time, so the module tests bit 20 of the
  slot's S# and the T#'s number type itself (`wave/emit/image_degamma.rs`); no key.
- Tests: shader `sampler_degamma` (`a_wave_module_can_decode_each_sample_and_gather`), gpu
  device `lane_path_images::a_forcing_sampler_decodes_what_a_lane_samples` and
  `wave_model::a_forcing_sampler_decodes_what_the_wave_samples`. Both device tests fail
  with the change switched off (the sample comes back encoded: 0.1255, not 0.0144).
- Commit 28737a80. In game: t3 and t4 ran this binary through the pier with no refusal and
  the same picture (`20261211-120645-t3-exposure/game/captures/041-still.png`). Whether a First Light
  dispatch samples through a forcing S# was not traced, and no capture shows a change.

**Register-built samplers and sampler tables: refused by name, now locked by a test.** Both
exist only on the gfx10 path, and every gfx10 S# (a draw's, a dispatch's, a built one's, a
table's entry) goes through `model/gfx10/descriptors.rs` `sampler`, which refuses any bit
outside the fields it reads; bit 20 is one. So a gfx10 forcing sampler never samples
undecoded: it stops with `a sampler with the words [...]`. Test:
`gfx10/tests/sampler_tables.rs` `an_s_sharp_that_forces_degamma_is_refused_by_name` (a table
entry and a dispatch's S#). The lane module's lookup also knows a built S#'s binding, should a
list ever name one.

**gfx7 Uint16/Sint16 compressed exports: fixed in the translator.** `translate/export.rs`
read a compressed export as halves unless the format was UNORM16 or SNORM16; formats 7 and 8
now give each 16-bit word as an integer (zero- or sign-extended) to an integer output
(`interface.rs` `integer_channel`, both generations). Test: shader
`gfx7_normalized_exports::an_integer_target_takes_each_word_as_it_is`, which fails with the
change switched off. Commit 980bd705. On the gpu side no
gfx7 draw reaches it yet: `formats::color` has no integer colour target and refuses one by
name, and the module key keeps only formats 5 and 6 (`module_key_pixel.rs`), so nothing is
drawn wrong; First Light binds no integer colour target (no such refusal in any run here).

**UNORM16 export device test: added.** `crates/gpu/tests/device_normalized_exports.rs`
draws packed UNORM16 and SNORM16 exports into 16-bit normalized targets and reads the bytes
back.

**gfx10 masked interpolation pair: not a defect, now locked.** The gfx10 half interpolation
(`translate/gfx10/half_interpolation.rs`) writes its destination through the lane-masked
register write, not a whole-register temporary as the gfx7 pair did. Test: shader
`gfx10_half_interpolation::a_masked_pair_leaves_the_other_lanes_register_alone` (a pair under
`s_and_saveexec_b64`, compared with the interpreter over worlds with lanes on and off).
Commit f2604652.

### 5. Older rows, against `20261211-114614-t2-larger`

| row | then | now | capture |
|---|---|---|---|
| docs/16 C1: see-through faces and scalps | kernel read a zero stencil plane | closed: skin and scalp are lit and opaque (stencil planes, earlier waves) | `005-start.png`, `007-wait.png` |
| docs/16 C2: hair lit in 16 px blocks | open | closed: hair is smooth strand by strand in the cutscene and in play; no block shows in any of the 41 captures | `005-start.png`, `018-turn.png` |
| docs/16 C3 and §5.3: white halos at depth edges | open | closed: rails, posts and outlines have no light edge | `008-wait.png`, `041-still.png` |
| §5.3: flat green calf and shoes | probable C1 | closed: legs and shoes shaded | `007-wait.png` |
| §5.3: rips pale blue-grey | probable C1 | closed: skin shows through the rips | `007-wait.png` |
| §5.3: blue cast in a dark scene | probable C1 | closed: the pier is warm under the lamps and neutral in the dark (GFX-FL's channel order fix) | `008-wait.png`, `041-still.png` |
| docs/20 §7: which draw writes pink hair | open | answered by GFX-FL (red and blue exchanged); the hair is dark out of the light and pink-red in it, as on the console | GFX-FL §"Looked at" |
| docs/20 §8.1, §8.2, §8.4, §8.5 (write-back, `v_cvt_f64_i32`, packet cost, GPU time) | open | frame rate: wave FPS-FL's, not touched here | — |

## Commits and gates

| commit | what |
|---|---|
| 1316151d | diag: the trace window by time, the `firstlight-turn` scenario |
| 6060dff7 | row 1: a dispatch's store through a larger T# makes the target that size |
| 28737a80 | row 4: `FORCE_DEGAMMA` for what a dispatch samples; the gfx10 refusal held |
| 980bd705 | row 4: integer compressed exports; the normalized export's device test |
| f2604652 | row 4: the gfx10 masked half interpolation pair's test |

At f2604652: `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D
warnings` 0; `cargo test --workspace --no-fail-fast` with `spirv-val` 0 (6726 tests); the
gpu device suite on MoltenVK fails the same tests as before this wave's changes (row 3), and
`batch_timing::gpu_time_grows_with_draws` in one binary (flaky, as known); the harness's
scenario tests (`test_play`, `test_play_paths`, `test_play_references`) pass.

## Not done, and not known

- Row 2 has no console capture of its very moment, and the exposure scale was not read in
  the dark frames themselves (see the row).
- The 17 wave tests that Metal refuses (`cannot reserve 'buffer' resource location at index
  0`) predate GFX-FL and are gfx10's; why two buffers of those modules land on one Metal
  index was not looked into here.
- gpu has no integer colour target, so the integer export has no device test.
- Whether any First Light dispatch samples through a forcing S# was not traced.
- The glass draw (29c851e0) draws into `0x8fd9d0000` at 1920 x 1088 after the lighting
  result was read from it. The target the dispatch now makes has the shape that draw asks
  for, so it should keep the lit scene under the glass as the console's memory does; that
  was not checked in a dump, and no capture was compared for the glass itself.
