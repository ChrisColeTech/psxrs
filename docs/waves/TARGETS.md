# W-TARGETS - PS4 targets of two 32-bit floats (2026-12-01, branch `wave-targets`, base `600e9f1`)

Neptunia x SK's first battle draws into a 3072 x 3072 target of data format 11, number type 7 and
swap 0, and its draws were refused. This wave ran no title, and it makes no claim about the
game's picture.

## Evidence

- Run 45 has ended (its log has the quit and the close). Its survey has 6,972 refused draws, **all
  into this target**: 6,596 triangle lists with depth info `0x80000003`, from three pairs of
  programs (2,836, 2,632 and 1,128), and 376 strips of 4 generated vertices with no depth, whose
  pixel program has no user words. **Those strips may be the clear, but that isn't proven:** the
  lines don't show their area. They don't show the export format, the masks, blending, fast
  clear or the T#s either. Draws that would sample the target ran without it, so the run says
  nothing about them.
- **The draws' programs aren't identified.** Their addresses were compared with the sizes of the
  programs in `tam_sys/Shader`, and no match was unique. In those files, 7 pixel programs have
  export format 2, shader mask 3 and an uncompressed export of red and green. Two have format 1.
  Target 0 of the other programs in the `.cat` files has format 4, four halves. Formats 2 and 4
  are built.
- Commit `4db41d8` adds the state missing above to the survey's lines, so the next run shows it.

## Facts

All are reference-matched to shadPS4Plus under `src/`, unless a row names another reference.

| Fact | Where |
|---|---|
| Data format 11 is 32_32, number type 7 is float; `R32G32_SFLOAT` | `video_core/amdgpu/pixel_format.h:26,74`, `renderer_vulkan/liverpool_to_vk.cpp:643-644` |
| Swap 0 of two channels is red, then green | `video_core/amdgpu/regs_color.h:217-227` |
| The target's view, info and attribute words; the logic operation | `regs_color.h:73-93,126-189` |
| The shader mask and export format registers | `video_core/amdgpu/regs.cpp:73,87` |
| Export formats: 2 takes red and green; 4 is four halves, whatever the target | `video_core/amdgpu/regs_shader.h:141-160`, `shader_recompiler/frontend/translate/export.cpp:30-94` |
| `BLEND_BYPASS`: not blended, with blending on | `renderer_vulkan/vk_pipeline_cache.cpp:387`; PS4Recomp `pkg/runtime/modules/libSceGnmDriver/ps4_gnm_resources.mm:2330` |
| Depth info `0x80000003`: 32-bit float, one sample, no HTILE; bit 31 is the range precision | `video_core/amdgpu/regs_depth.h:198-211` |
| **One source only:** with alpha left out of the shader mask, the hardware blends with a source alpha of 1 | `renderer_vulkan/vk_graphics_pipeline.cpp:329-349`. PS4Recomp `ps4_gnm_resources.mm:2344` says the same, but cites it |
| **Reference behaviour, not a console fact:** these targets are blended on the device when blending is on and not bypassed (the lead's decision, 2026-12-01) | `renderer_vulkan/vk_pipeline_cache.cpp:387`; PS4Recomp `ps4_gnm_resources.mm:2330` |

**Open:** how the console blends 32-bit floats: its rounding, NaN, infinity and 0 times
infinity. Neither the references nor any other source on this machine says. The
device side is from the Vulkan spec's framebuffer chapter,
<https://docs.vulkan.org/spec/latest/chapters/framebuffer.html>, the one page fetched:
`COLOR_ATTACHMENT_BLEND` says which formats blend; float blending has "no lower" precision than
the format and isn't clamped; rounding, NaN and infinity aren't defined there; MIN and MAX ignore
the factors.

## What is built (`renderer/float_pairs.rs`, `float_pairs/drawn.rs`)

**Only this format is checked.** PS5 draws never get here: `gfx10/color.rs` refuses every format
but 8-bit RGBA before it asks for a device format.

- **Drawn into:** export formats 2 and 4, when every colour export of the pixel program has that
  form and the channels the draw writes. Write masks work. The channels the target doesn't have
  are dropped. A full-target draw is a normal draw.
- **Blending** (`float_pairs/blend.rs`). Off, bypassed, or in a draw that writes neither
  channel, it changes nothing. Otherwise a source alpha factor becomes 1 when the shader mask
  leaves alpha out (the one-source fact above). A blend whose colour and alpha are then both
  source times one plus target times zero, with add, writes the source as it is, and is drawn
  without the device's blending (`1ecce31`; run 46's `0x40000504` with shader mask 3 is that).
  **Any other blend is the device's, in 32-bit floats** (the reference behaviour above), with the
  exported alpha as the source alpha: run 47's `0x40000504` with export format 4 and shader mask
  `0xf` is that. It needs the device's `COLOR_ATTACHMENT_BLEND` for the format. **Refused by
  name:** a factor of the target's alpha or the saturated source alpha, in either equation (the
  target has none); min or max with factors other than one; and a blend of the source's alpha,
  with alpha in the shader mask, whose exports aren't all four halves with their second pair.
  The rewrite is in the register's numbers, before the pipeline key.
- **Run 47** (W-BATTLE2's list, run ended): 2,032 refused draws, all `0x40000504` with export
  format 4, shader mask `0xf`, target mask `0xf` and no bypass, in three program pairs. The
  device's blend draws all of them.
- **A draw that writes neither channel** skips every state and export check, so its depth,
  stencil and kills work as before. The device must still have the format.
- **Refused when a channel is written, and what that protects:** a first slice (another slice's
  texels), an endian swap (swapped bytes), fast clear (texels that CMASK may say are cleared),
  compression and DCC (how the texels are read), a blend clamp (the values), more than one sample
  (partly covered pixels), another logic operation (the values), a written channel that the shader mask or the export leaves out (a value that
  isn't the program's), and any other export format or form.
- **Sampled:** a T# over the target must have format 11, type 7, one level, the 2D type, the
  target's pitch and tile mode, and no more than its size. It can't be a PS4 Pro layout or padded
  to powers of two. Any other is refused by name, in whichever draw it comes. Z and W selects
  read what Vulkan gives, 0 and 1, as for a texture from memory.
- **Device features:** colour attachment, sampling and both transfers for any target. Linear
  filtering only for a stage that samples one and has a sampler with a linear or anisotropic
  filter. The plan doesn't say which sampler reads which image, so any of the stage's may be it.

## The same address again

| Case | Now |
|---|---|
| A target in another tile mode, the same otherwise | Refused, when it holds written texels and the draw writes more. A draw that writes none keeps the old mode |
| A target of another size, pitch or format | **As for every target:** a new image that starts as zeros. The old texels are lost. Memory used again for another target looks the same, so this isn't refused |
| The CPU or a DMA packet writes there | **As for every target:** the renderer isn't told, and a T# at that address still shows the device's image. That is from reading the code; no test covers it |
| Something other than a T# at its address reads that memory | **As for every target:** it reads guest memory, which never gets the target's texels. A target is never tiled or written back |

**Whether the game does any of these with this target is unknown.** All 6,972 survey lines
describe the target at `0x997760000` the same way: its size, format, number type and tile mode.
But the survey shows only refused draws. It doesn't show draws that ran, CPU writes or DMA
packets, so it can't rule any of these out.

## Open items for every colour target

1. A target bound again with another size, pitch or format starts as zeros. If the game meant to
   reuse its texels, they are lost.
2. CPU and DMA writes to a target's memory aren't noticed, and reads of that memory that don't go
   through a T# at the target's address don't see what was drawn.

3. A new image is cleared only inside its first draw's render area, and the rest is undefined
   (G19, which W-BATCH is fixing). That area is the part the colour and depth surfaces share, not
   the scissor. **Nothing shows how large it would be for this target.** Run 45's first refused
   draw is a strip with no depth (`0x0`). If that draw runs first, the area is the whole 3072 x
   3072 target. But its scissor isn't shown, and a draw whose scissor is empty never reaches the
   device. The next draw is a caster, and the size of its depth surface isn't shown. The device
   tests don't rely on it: each one's first draw into the target writes every texel, and so does
   the first draw into its depth surface.

Flips and read-backs of this format aren't used. The tests read the target by sampling it into
an 8-bit BGRA screen and flip only that, and the frame dump reads back only 8-bit targets.

**Untested:** stencil, kills and sample counts in a draw that writes neither channel. They use the
same code as before. Only depth is tested.

## Proposed follow-up

These checks apply to every colour target, but **no other format has them today**: slices, endian
swap, fast clear and its metadata, compression, DCC, samples, blend clamp, `BLEND_BYPASS`, the
logic operation, the shader mask, the export format against the program's exports, and T#s of
another format, tile mode, pitch or type. A survey should first count how often working titles
use each. Refusing one outright could stop draws that work today.
