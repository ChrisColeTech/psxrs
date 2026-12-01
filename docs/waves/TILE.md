# W-TILE - tiled textures and their formats in the renderer

Branch `wave-tile`, base `1017b12`. Owns `crates/gpu`; nothing outside it changed. No title was
built, relinked or run.

## Goal and plan (written before the code)

The renderer draws with the textures PS4 titles use: the base console's thin tile modes, BC1-7
and the common uncompressed formats, mips, layers, cubes and volumes. A tiled display buffer
nothing was rendered into is shown detiled. What is not built is refused by name. In order: a
census, tiling, formats, renderer, proof. What would disprove the approach: a GNF whose data
size differs from the computed layout, or a detiled picture with blocks or seams.

## What the titles use

`evidence/tile-census-20261201.txt` (`gpu/tests/texture_census.rs`): 139,642 textures in GNF
headers, loose and inside containers. Neptunia has 13,225. All are 1D thin (mode 13), except
52 volumes of 16 x 16 x 16 in 1D thick (mode 19). Formats: BC1, BC2, BC3, BC6, BC7, RGBA8,
R8 and RGBA32F; BC1 and BC3 also in sRGB. Chains have up to 13 levels; 671 are cubes. No
title uses a PS4 Pro layout. Estival Versus keeps its textures in `.tpk` files that look
compressed, and Gravity Rush 2 is two packages: for those the proof file has what the
references say, labelled so.

## What was built

- `model/tiling*`: the mode's arrangement and element order, the macro tile (pipe, bank, slice
  and split rotation, the swizzle in the address's low bits), each level's place and size, an
  element's address, a level read out as rows. `model/texture_format.rs`: element sizes and
  the surface a T# describes.
- **Modes:** linear (8, 31), 1D depth, display, thin and thick (5, 9, 13, 19), and 2D depth,
  display and thin (0-4, 10, 14). A level of a 2D mode that is smaller than a macro tile is 1D.
- **Formats** (`renderer/textures.rs`): BC1-7; 8, 16 and 32-bit float and normalized channels
  as the table lists them; 10-10-10-2 (data format 9), 11-11-10 float (6), 5-6-5; sRGB for the
  8-bit formats and BC1, BC2, BC3 and BC7. BC is decoded by the GPU (`textureCompressionBC`).
- **Renderer:** every level; 2D, 2D-array (cube faces are layers, as the shader crate
  addresses them) and 3D views by the program's image shape, with the T#'s first level and
  layers. Sampled render targets get the T#'s selects, taken as places in memory (a BGRA
  target's first channel is blue), and a depth and stencil target is viewed as depth alone.
- **The texture cache** (`platform/render/textures.rs`): an image per address, surface and
  format, with the bytes it was made from. Every use reads the texture's bytes and compares
  them all, so a change is never missed; a hash could miss one and reads as much. It keeps at
  most 2 GiB of source bytes and lets the longest unused go.
- **Samplers** now use the S#'s least and greatest level and its bias. Without a mip filter
  only the first level is read. Both were ignored, which did not show with one level.
- **A block-compressed texture at a former target's address** is read from memory.
- **Tiled display buffers** (`tiled_display.rs`) are detiled (mode 10); the one-value special
  case is gone.

**Refused by name:** partially resident, 3D and 2D thick modes; PS4 Pro layouts; 1D, 1D-array
and multisampled textures; integer, scaled and every other format; a T# with a least level; a
swizzled 2D surface with levels (which levels share the swizzle is not known); an image shape
that does not match the T#; a target read as layers or a volume; a display buffer whose
address has swizzle bits; formats and sizes the device does not have. Anisotropic filters and
border clamps are refused as before.

## Provenance

Each file names its reference lines. All are reference-matched: shadPS4Plus (`bd9aa7ec`) for
modes, parameters, addresses, sizes, formats and descriptors. AMD's address library (Mesa)
settles the 16-byte display order and the pipe swizzle. Titles' headers settle level-0 and
layer padding (the references disagree). Nothing was transcribed; the fixture
`gpu/tests/data/tiling_reference.tsv` is checksums of addresses.

## Proof

`evidence/tile-proof-20261201.txt` says what each mode was checked against, the device tests,
the pictures and the costs. Opt-in runs, all on physical device 1:

- `PSXRS_VULKAN=1 cargo test --release -p gpu --test device_textures --test present_window`
- `PSXRS_TEXTURE_CENSUS=<titles> [PSXRS_EVIDENCE=1] cargo test --release -p gpu --test
  texture_census`
- `PSXRS_VULKAN=1 PSXRS_TEXTURE_CENSUS=<titles> PSXRS_TEXTURE_PICTURES=<folder under target>
  cargo test --release -p gpu --test real_textures`

## The cache's cost

An unchanged texture costs about 0.4 to 0.8 ms a MB at every use (the read and the compare),
and a first use 2 to 120 ms. A draw call that uses 20 MB of textures so costs 8 to 16 ms, every
time, even if the last one used the same ones. Only write tracking would make that fast:
knowing that nothing wrote to the pages since the last check. That needs another wave (the
guest's memory is not the renderer's), so it is not built. Detiling is one element at a time
on one thread; copying whole micro tiles would make first uses cheaper.

## Not proven, and limits

- No title texture uses a 2D or linear mode, and no 2D array was found: their addresses are
  checked against the references (linear by reading only), their drawing by synthetic tests.
- Formats no picture shows (the proof file lists the ones that do) follow the table only.
- An uncompressed texture whose address was once a target's is still taken as that target,
  even after the game reused the memory. Only write tracking can tell the two apart.
- A target is sampled in the format it was rendered in, not the T#'s (sRGB, or other bits).
- A cube's sampling does not filter across its edges (its faces are layers).

## Slips

- Read-only listing commands at the start (`ls`, `fd`, `rg`, `du`, `wc`, `cat`) ran at normal
  priority, and some later ones did. Builds, tests, scripts and ImageMagick ran Below Normal;
  `curl` and some searches ran under `nice`.
- Some files were read in the shell (`cat`, `sed -n`), not with Read. No file was changed there.
- Clippy ran once with `--release`, which built its dependencies again for nothing.

## Side findings (for the lead's ledger)

- The validation layer reports `VUID-VkImageViewCreateInfo-image-04441` whenever a frame is
  presented: `Image::create` always makes a view, and the presenter's frame image is only for
  transfers (`platform/present/mod.rs`). Seen in a run; older than this wave.
- Anisotropic samplers are refused, and games use them often: likely the next refusal once a
  scene draws. Suspected, not seen.
