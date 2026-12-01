# W-RDNA - PS5 shaders (gfx10)

Wave agent doc (docs/04 sections 3-5). Branch `wave-rdna`, worktree `D:\Projects\psxrs-x7b`,
base `193eb8c`. Source, read-only: the Tetris Forever folder (PPSA25646 01.007.000).

## Slice R1: decode every program Tetris Forever ships

**Goal:** read the programs out of the title's files, decode every gfx10 instruction in them,
and compare each one with LLVM. No translation rules are written.

**What would disprove the approach:** a program whose length its file does not state, or an
instruction whose fields cannot be settled by LLVM or a second source.

### Plan

1. **Containers** (`formats/agc/`, `model/agc.rs`): the `.ags` ELF, the RIFF `SHDR` file's
   `agc ` chunk, and the shader objects and footers inside an executable image.
2. **Decoder** (`formats/gfx10/`, `model/gfx10/`): its own model, not the gfx7 one. The table
   `data/gfx10_opcodes.tsv` holds each opcode's gfx10 number, operand widths, and the forms
   (short, SDWA, VOP3) that were compared with LLVM. Anything else is refused by name.
3. **The X3 slice** keeps its three instructions: they are decoded by the new decoder and
   lowered to the canonical (gfx7) records the translator takes. Nothing else is lowered, so
   a gfx10 meaning cannot reach a gfx7 rule by name.
4. **Comparison** (opt-in, `PSXRS_GFX10_TITLE`; the older `PSXRS_DUMP_PS5*` names mean GTA VI
   to other crates' tests): our decoded instruction is printed in
   LLVM's syntax and must equal `llvm-mc`'s text, and the lengths must match, for every
   instruction of every program.
5. **Default tests**: bytes assembled by `llvm-mc`, one test per class.

### Expected files

`crates/shader`: `build.rs`, `data/gfx10_opcodes.tsv`, `src/constants/{agc,gfx10}.rs`,
`src/model/{agc,error}.rs`, `src/model/gfx10/`, `src/formats/agc/`, `src/formats/gfx10/`
(replaces `gfx10.rs`), `src/formats/{mod,dialect,fetch}.rs` (gfx7 behaviour unchanged),
`tests/gfx10_*.rs`, `tests/agc_*.rs` and their support files.

### Result (2026-12-01)

**66 of 66 programs in the shader files and 62 of 62 in the eboot decode to their end and
equal LLVM**: 4,913 and 1,570 instructions. Two instructions are outside LLVM and settled
below. 4,913 is TETRIS.md's 4,466, plus those two, plus 445 `s_code_end` that the programs'
stated lengths include.

Command (6.7 s; it needs `llvm-mc`, at the MSYS2 path or `PSXRS_LLVM_MC`):
`PSXRS_GFX10_TITLE=<title folder> cargo test -p shader --test gfx10_dumps -- --nocapture`

For each instruction the decoded record, printed in LLVM's syntax, must equal LLVM's text; its
length must match; and LLVM's re-encoding must equal the title's bytes. One field without a
meaning is excepted: the unused third source of a two-source VOP3, which the title leaves 0
and LLVM writes as 128. With VOP3's negate bits deliberately read from the wrong source, 11
programs failed, naming the instruction and its word; the change was reverted.

### How the programs are stored

This corrects TETRIS.md section 4, which put 40 `barefoot` bytes before the shader object.

- `.shader_header` is the object itself, from byte 0.
- `.shader_text` is the code, zeros up to a multiple of 16, the `sl00` debug block, and a
  **48-byte footer** that starts with `barefoot`. Footer `+8` is a hash and **`+20` the code
  size in bytes**, with the `s_code_end` padding.
- The object's checksum register (compute `0x22a`, pixel `0x006`, geometry `0x080`) occurs
  twice: the footer's offset (low 24 bits; the top byte's meaning is unknown), then its hash.
- The `agc ` chunk starts with four offset and size pairs that cover the rest of it: the
  vertex stage's names and ELF, then the pixel stage's. An odd RIFF chunk has a padding byte.
- **The eboot's programs can be found reliably.** An object is matched to a footer by hash,
  offset and size, and the code size and `sl00` must agree. All 62 objects and 62 footers
  match, with none left over. Where several footers match one object, their code is identical.
  Which copy the title passes to `sceAgcCreateShader` is only known when it runs; the reader
  gives the first. No program has to be found by scanning for `s_endpgm`.

### The four dwords LLVM does not decode

They are two instructions in `crt_bloom_bezel`'s pixel program (words `0x81` and `0x88`):
`v_mov_b32` in SDWA form, all dword selects, with only the first source's **absolute** bit set:
`v19 = |v16|` and `v18 = |v11|`. LLVM gives a move no float modifiers. Without that bit LLVM
reads the rest as we do, and the test checks this. What the bit does is settled by:

- the title's GL source of the same effect: `suv = abs(mod(suv+1.0f, 2.0f) - 1.0f)`. The two
  results are the coordinates of the `image_sample`s that follow;
- both references: rps5e reads the move's source with its float modifiers
  (`translate/vector.rs:622`), and AnyPS5 lists the move as a float-source opcode and so
  accepts the bit on a dword source (`RdnaVectorOpDecoder.cpp:820,1240`).

Only the absolute bit is accepted on a move. A negated one is refused: nothing here shows it.

### Which GPU

LLVM 23.1.5, `-mcpu=gfx1013`, wave64. AnyPS5's `HW_ORACLE.md` says the console's GPU **is
gfx1013**; rps5e calls it "gfx10 / RDNA2" and assembles its tests for gfx1013. Over all 128
programs (from a scratch script):

| LLVM target | Programs with the same listing | Dwords not decoded |
|---|---|---|
| gfx1013 | 128 | 4 (the moves above) |
| gfx1010 (RDNA1) | 128 | the same 4 |
| gfx1030 (desktop RDNA2) | 88 | 834: the lost opcodes are `v_mad_f32`, `v_mac_f32`, `v_madmk_f32` and `v_madak_f32` (and one `s_mov_b32`, not looked into) |

**So tables for desktop RDNA2 do not fit this title.** Where LLVM's gfx1013 and the console
differ: the absolute bit above. No instruction that is only on gfx1013 (ray tracing) occurs, so
these programs cannot tell gfx1013 from gfx1010. Nothing was run on gfx10 hardware.

### What the decoder refuses

An opcode, form or flag the programs do not use, by name and word offset: SOPK, VOP3P, DS,
FLAT and MTBUF; DPP (none of the 128 programs has it); 16-bit operand halves and SDWA sign
extension; a literal as a 64-bit operand; `lds` and `tfe` on buffers; `r128`, `tfe`, `lwe`,
`a16` and `d16` on images; cube and 2D MSAA images (the MSAA array is read); exports to the
depth and null targets; any source or result modifier the table does not give the opcode.
`buffer_store_dword` is in the table only for the X3 slice. An opcode's VOP3 or SDWA form is
read only if the title uses it.

A wave's mask registers are one dword in wave32 and two in wave64. The wave32 decoding has
three tests with `llvm-mc`'s bytes and no program.

### For R2 and R3

Printed by `cargo test -p shader --test gfx10_survey_dumps -- --nocapture` (same variable).

**Wave size: all 128 programs are wave64.** A set bit means 32 lanes: for compute, bit 15 of
the object's dispatch modifier (specials `+0x10`); for pixel, bit 15 of context register
`0x1b6` (`SPI_PS_IN_CONTROL`); for geometry, bit 22 of register `0x2d5`
(`VGT_SHADER_STAGES_EN`, in the specials). Reference-matched: rps5e `agc/shader.rs:70`,
`agc/shader.rs:222-243`, `created.rs:165`.

**No rule.** Only the X3 slice's three instructions are lowered to the translator; everything
else is refused until R2 adds a rule. The table compares **names** with the gfx7 rules, as a
work list. It does not say that the gfx7 rule fits. Uses in the shader files (S) and in the
eboot (E); `-` is none:

| Form | S | E | | Form | S | E |
|---|---|---|---|---|---|---|
| `s_code_end` (padding) | 445 | 250 | | `s_bfe_u32` | 284 | 1 |
| `s_bfe_u64` | 65 | - | | `s_lshl4_add_u32` | 65 | - |
| `s_inst_prefetch` (hint) | 50 | 25 | | `s_lshr_b64` | 48 | 2 |
| `s_sendmsg` | 24 | 1 | | `s_mul_hi_u32` | 1 | 4 |
| `buffer_load_format_x`/`xy` | 2/22 | 14/- | | `buffer_load_format_xyz`/`xyzw` | 5/40 | -/2 |
| `buffer_store_format_x`/`xy`/`xyzw` | 2/-/4 | 18/4/6 | | `image_store`/its NSA form | 9/- | 25/10 |
| `v_lshl_add_u32` | 24 | 102 | | `v_add_nc_u32`/its SDWA form | 3/- | 15/12 |
| `v_sub_nc_u32`/`v_subrev_nc_u32` | 5/2 | 7/8 | | `v_fmaak_f32`/`v_fmac_f32` | 3/1 | - |
| `v_readfirstlane_b32` | 1 | 5 | | `v_cvt_flr_i32_f32` | 1 | - |
| `v_mul_hi_i32` | 2 | - | | `v_add_co_ci_u32` short/VOP3 | - | 2/2 |
| `v_and_or_b32`/`v_or3_b32` | - | 110/33 | | `v_lshl_or_b32`/`v_xad_u32` | - | 28/15 |
| `v_add_lshl_u32`/`v_xor3_b32`/`v_add3_u32` | - | 5/4/1 | | `v_cvt_pk{norm,}_{i16,u16}_*` (4 opcodes) | - | 2 each |
| `v_movrels_b32` | - | 4 | | | | |

**Changed or new on gfx10** (uses / programs; a gfx7 rule must not be reused without this):

| What | S | E |
|---|---|---|
| `v_cmpx_*` writes EXEC only, not VCC | 11 / 5 | 2 / 2 |
| Scalar loads: signed offset in **bytes**, with an optional register (gfx7: dwords) | 218 / 47 | 14 / 7 |
| The null register as an operand (number 125) | 153 / 47 | 14 / 7 |
| SDWA form; of those, with a scalar or constant source | 90 / 13; 60 / 11 | 43 / 17; 37 / 17 |
| A literal in VOP3 | 18 / 5 | 74 / 9 |
| Inline constant 1/(2 pi) (number 248) | 6 / 5 | none |
| SCC as a source operand | none | 1 / 1 |
| Image dimension is in the instruction, not `da`: 1D | 5 / 3 | 12 / 6 |
| ... 2D | 89 / 28 | 25 / 10 |
| ... 3D | 6 / 4 | 14 / 8 |
| ... 1D array; 2D array; 2D MSAA array | none | 1 / 1; 1 / 1; 10 / 4 |
| Image addresses in separate registers (NSA) | 21 / 7 | 16 / 10 |
| Buffer access: gfx10 V# (stride and format words) | 75 / 28 | 56 / 21 |
| `s_waitcnt` counters are in other bits | 265 / 66 | 51 / 32 |
| Primitive export, and `s_sendmsg(GS_ALLOC_REQ)` before it | 24 / 24 | 1 / 1 |

**The primitive (NGG) prologue.** `s3` holds the wave's counts: bits 0-7 vertices, bits 8-15
primitives (read from how the code uses them). It ends at the second `s_lshr_b64`, which
leaves EXEC with the vertex lanes. The 24 vertex programs have **three sequences of two
shapes**:

| Toolkit shape: `vex_clear_vv`, `vexbg_vv` (and the eboot's one) | Game shape: the 22 effects |
|---|---|
| `s_inst_prefetch` (`0x1` in `vex_clear_vv` and the eboot's, `0x2` in `vexbg_vv`) | `s_inst_prefetch 0x3` |
| `s_bfe_u32 vcc_hi, s3, 0x80008` | `s_bfe_u32 s0, s3, 0x80008` |
| `s_and_b32 s0, s3, 0xff` | `s_mov_b64 exec, -1` |
| `s_lshl_b32 vcc_lo, vcc_hi, 12` | `s_lshl_b32 vcc_lo, s0, 12` |
| | `v_sad_u32 v5, s16, 0, v5` |
| | `v_sad_u32 v8, s17, 0, v8` |
| | `s_and_b32 vcc_hi, s3, 0xff` |
| `s_or_b32 m0, s0, vcc_lo` | `s_or_b32 m0, vcc_hi, vcc_lo` |
| `s_nop 0` | `s_nop 0` |
| `s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)` | `s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)` |
| `s_sub_i32 vcc_lo, 64, vcc_hi` | `s_sub_i32 vcc_lo, 64, s0` |
| `s_lshr_b64 exec, -1, vcc_lo` | `s_lshr_b64 exec, -1, vcc_lo` |
| `exp prim, v0, off, off, off done` | `exp prim, v0, off, off, off done` |
| `s_sub_i32 vcc_lo, 64, s0` | `s_sub_i32 vcc_lo, 64, vcc_hi` |
| `s_waitcnt expcnt(0)` | `s_waitcnt expcnt(0)` |
| `s_lshr_b64 exec, -1, vcc_lo` | `s_lshr_b64 exec, -1, vcc_lo` |

**The game shape is not only prologue:** its two `v_sad_u32` instructions add `s16` and `s17`
to `v5` and `v8` in every lane. R2 must keep them. That `v5` and `v8` are the vertex and
instance index is an inference, not checked.

### Provenance

| Fact | Tag | Source |
|---|---|---|
| gfx10 opcode numbers, operand numbers, widths and fields | reference-matched | LLVM 23.1.5's gfx1013 tables, by the comparison and `llvm-mc`'s bytes |
| The absolute bit on an SDWA move | reference-matched, and seen | rps5e, AnyPS5 and the title's GL source (above) |
| Shader object, specials and semantics layout | reference-matched | rps5e `agc/shader.rs:8-27`, `shader_dump.rs:15-26`; AnyPS5 `SceShaders.hpp` |
| Wave size bits | reference-matched | rps5e (above) |
| Footer, checksum registers' use, `agc ` part table, RIFF padding | console-binary-sourced | all 128 programs |

## Slice R2: translate the graphics programs

**Goal:** the pixel programs and the toolkit's vertex programs become SPIR-V whose values are
right, and `vex_clear_vv` with `pix_clear_p` draws on GPU 1. Compute rules and the game vertex
programs' fetch (R3) are excluded.

**What would disprove the approach:** a prologue that does more than pass primitives through,
or a gfx10 result that differs from an interpreter written from the ISA.

### Plan

1. **Prologue** (`formats/gfx10/prologue.rs`): both shapes, compared as whole decoded records.
   The first record that differs is refused by name. The two `v_sad_u32` stay. The stage
   registers must also say "pass through".
2. **Lowering** (`formats/gfx10/lower/`): one table row per opcode whose gfx7 meaning was
   checked. An operation gfx7 lacks, or defines differently, gets the class `Gfx10`, which only
   `translate/gfx10/` reads, so a gfx7 rule cannot take it. Everything else is refused by name
   and word offset. The translator's control flow and registers are shared.
3. **Entry state** (`model/agc_entry.rs`, `translate/gfx10/entry.rs`): the user-data count, the
   pixel inputs and the colour formats come from the program's own register tables.
4. **Tests.** Default: one per rule, with `llvm-mc`'s words. Opt-in: coverage (title files), a
   gfx10 interpreter against the translated module on GPU 1, and the draw. The draw test uses
   gpu's own device layer through `#[path]`, so `crates/gpu/src` is unchanged and the test has
   no `unsafe` (docs/00 section 2).

### Expected files

`crates/shader/src`: the above, plus small changes in `translate/{mod,access,masks,compare,
descriptors,export,images,registers,coverage}.rs`, `backend/spirv/{interface,effects}.rs` and
`model/{binary,instruction,mod}.rs` (gfx7 behaviour unchanged). `crates/shader/tests`:
`gfx10_*.rs`. `crates/gpu/tests`: `gfx10_draw.rs`, `gfx10_arithmetic.rs` and their support.

### Result (2026-12-01)

Set `PSXRS_GFX10_TITLE=<title folder>` for the runs marked T, and `PSXRS_VULKAN=1` for the
ones marked V. All use `cargo test --release -p <crate> --test <name> -- --nocapture`.

| Run | Result |
|---|---|
| T `shader gfx10_coverage_dumps` (evidence: `rdna-shader-coverage.txt`) | **44 of 128 compile and pass `spirv-val`, 0 rejected: pixel 42 of 42, vertex 2 of 25, compute 0 of 61** |
| T `shader gfx10_values_dumps` (6.6 s) | the IR of all 44 equals the interpreter's exports in 20,000 made-up inputs each, and the lane ran every instruction |
| T `shader gfx10_gl_dumps` | `sprite` and `sprite_saturation`: 0 of 5,000 results differ from the GL source |
| T V `gpu gfx10_draw` | `vex_clear_vv` and `pix_clear_p` draw the right pixels (below) |
| V `gpu gfx10_arithmetic` | 66 operation cases, 0 wrong, and 12 of them with denormal differences; 16-bit float exports, 0 of 1,296 wrong |
| T `shader gfx10_dumps` (R1's) | still 128 of 128 equal LLVM |
| gfx7 coverage from the program cache | 1,389 of 1,615, 0 rejected. **The fingerprint over all modules is the same before and after: `0867de6bd88666e3`** |

The two GPU runs used physical device 1 (RTX 5090, raw driver version 2585198592). The loader
inserted `VK_LAYER_KHRONOS_validation`, and it printed **0 messages**. The older GPU tests
(`copy`, `vulkan`) print none either.

**First blockers.**

- **The 22 game vertex programs stop at their fetch (R3).** The first instruction without a
  rule is `s_lshl4_add_u32` (word `0x2e` in most). It is part of the scalar code that rebuilds
  each V#'s format. No format is guessed. Their prologue is accepted. Two more parts of the
  fetch have no rule: the V# load with a register offset before it, and
  `buffer_load_format_*`.
- The eboot's vertex program stops at `exp pos1`, which carries a layer number.
- Of the 61 compute programs, 30 stop at the existing 64 x 1 x 1 workgroup limit, 8 at 1D
  images, and 23 at opcodes only compute uses. No compute rule was written.

### The draw

`pix_clear_p` reads its colour with `s_buffer_load_dwordx4 s[4:7], s[0:3], null`: user words
0-3 are a V#, and the colour is the first 16 bytes of its buffer. The test supplies that V# and
that memory, with other values after the colour. `vex_clear_vv` gives vertices 0-3 the corners
(-1, -1), (1, -1), (-1, 1) and (1, 1). Into a cleared 16 x 10 RGBA8 target, with two colours:

| Draw | Pixels drawn |
|---|---|
| Strip, vertices 0-3 | all 160 |
| List, vertices 0-2 | the 80 with x + y < 0 |
| List, vertices 1-3 (first vertex 1) | the other 80 |

Every drawn texel has the colour's exact bytes, and every other texel is 0. **Interpolation:**
with `vexbg_vv` (w is 1) the largest difference from the formula is 6e-8. For a triangle with
w = 1, 2 and 3 it is 2.4e-7, where a linear interpolation would be off by 0.49. The title's own
topology and y direction come from draw state, which these tests choose themselves.

### The entry state

| What | How sure, and why |
|---|---|
| **`v5` is the vertex index and `v8` the instance index** | Sure. rps5e enters merged vertex programs this way. `RSRC2`'s ES_VGPR_COMP_CNT is 3 in all 25, which loads `v5`-`v8`. `vex_clear_vv` makes its corners from `v5`, and the draw shows it. No drawn program reads `v8`, so its use is only checked against the interpreter |
| **User data starts at `s8`** | Sure. rps5e and AnyPS5 agree. The game programs have ten user words, and the first registers they read without writing, apart from `s3`, are between `s8` and `s17` |
| **`s16` and `s17` are the draw's first vertex and first instance** | Very likely. AnyPS5 names draw-modifier bits 0 and 2 "start vertex offset" and "start instance offset". All 22 game programs set both, and none of the other three sets either. They are the last two user words. No running draw has shown it yet |
| Pixel user data is followed by the primitive mask | Sure, as on gfx7: the programs that move it into `m0` use that register, also after 32 words |

**How this maps to Vulkan.** `v5` is `VertexIndex` and `v8` is `InstanceIndex`. Vulkan's
include the draw's first vertex (`firstVertex`, or `vertexOffset` when indexed) and
`firstInstance`. The game shape adds `s16` and `s17` itself. **So a draw puts its base vertex
and base instance either in the user words the program adds, or in Vulkan's parameters, never
in both.** Vulkan's are for what the hardware adds before the program starts, such as its
index offset register. A program with no such words, such as `vex_clear_vv`, has only Vulkan's.

The user-data count is `RSRC2` bits 1-5 and bit 27 (compute has no bit 27; `video_blur`'s 32
words need it). A program is refused by the register's name when `SPI_PS_INPUT_ENA` and
`_ADDR` differ, when `SPI_BARYC_CNTL` moves a position or weight off the pixel center, when a
vertex program's `VGT_SHADER_STAGES_EN` is not exactly `0x2002000` (primitive generation and
pass-through), or when its float mode is not the one all 67 graphics programs have.

### The rules

Nearly every gfx7 rule that is reused was run through the interpreter comparison. **These have
their own rule**, because gfx7's lacks the operation or differs:

| Form | Rule on gfx10 |
|---|---|
| `v_cmpx_*` | writes EXEC only |
| Scalar loads | byte offsets; a constant or a register. A negative offset, one that is not a whole dword, or both kinds together is refused. `vcc_lo` and `vcc_hi` can be loaded as words |
| Null register | 0 as a source, refused as a destination |
| SDWA | whole-dword selects are the same as the short form with more operand kinds and modifiers. Byte and word selects, which only compute uses, are refused |
| VOP3 literal, 1/(2 pi) | the bits of the operand |
| Image shape | from the instruction: 2D and 3D. Coordinates may be in separate registers (NSA). A supplied T# of another type is refused. Descriptor words are passed on as they are: **the draw must read them in gfx10's layout** |
| `s_waitcnt`, `s_inst_prefetch` | nothing for one lane to do |
| `s_code_end` | dropped after the last `s_endpgm`, and refused anywhere else |
| Colour exports | by `SPI_SHADER_COL_FORMAT`: 32_R, _GR, _AR, _ABGR; 16-bit float, unorm, snorm, uint and sint. An export that its format does not describe is refused. uint and sint give integer outputs |
| `v_med3_f32` | the smallest number when an input is NaN |
| `v_fract_f32` | at most `0x3f7fffff` |
| `v_cvt_flr_i32_f32` | NaN gives the largest integer of its sign |
| `v_cvt_pknorm_*` | the exact product, rounded once |
| `v_cvt_pkrtz_f16_f32` | toward zero, in integer operations |
| `v_sin_f32`, `v_cos_f32` | any number of turns: `x - round(x)` first, which is exact |
| New operations | the `_nc_` adds and subtracts, `v_fmac_f32` (one rounding), `v_mul_hi_i32`, `v_lshl_add_u32`, the integer packs, `s_bfe_u32` |
| A mask and a word in one register pair | writing either half's word drops the mask, and a mask drops the high word. Reading the dropped one is refused |

A lane mask is still one bit for one lane, as in X7.md. SCC as a source is refused; only
compute uses it. gfx10 modules mark a buffer `NonWritable` when nothing stores to it.

### What the GPU showed

The interpreter comparison stops at the IR, and these two were right there:

- **16-bit float exports were wrong for 671 of 1,296 input pairs.** `OpQuantizeToF16` rounded
  to nearest on this driver, and a large value became infinity instead of 65504. The rule is
  now in integer operations. Nearly every pixel program exports this way.
- **`v_fract_f32` of infinity or NaN gave 0.99999994.** Without a float-controls mode a driver
  may assume there is no NaN, infinity or -0.0, and it had also given -0.0 for 0.0. gfx10
  graphics modules now declare `SignedZeroInfNanPreserve` for 32 bits. **This needs Vulkan's
  `shaderSignedZeroInfNanPreserveFloat32`**, which all three devices here have.

Before that, the IR comparison found the double rounding in `v_cvt_pknorm_*`. Validation found
the missing `NonWritable` in the first draw (VUID-RuntimeSpirv-NonWritable-06340).

Not all inputs show a fault. The first two values I used to test that double rounding were
guesses and were not near a half. The ones used now were found with exact fractions, and the
test fails on them with the old rule.

### Not proven

- **32-bit denormals.** The console flushes them in this float mode. This device flushes most
  of them, but not all: it can't be asked to (`shaderDenormFlushToZeroFloat32` is false). 12 of
  the 66 cases differ, all explained by which inputs were flushed, or by one product that
  rounds up to the smallest normal float. The most are in `v_min`, `v_max`, `v_med3` and
  `v_ceil`. That the console flushes the inputs of all four is rps5e's, or assumed for
  `v_ceil`.
- **Only the two clear programs were run as whole programs on a GPU.** The other 42 were
  checked as IR, and their operations one by one on the GPU. No GPU run used a texture, and no
  CPU or GPU run checks a pixel quad's derivatives. The values run's world answers each
  texture read with a hash.
- **The interpreter is independent of the translator, not of its sources.** If the ISA text or
  a reference is wrong, both can be. Nothing ran on gfx10 hardware. It follows one lane, with
  the others off, so it doesn't check what the "one lane" design approximates (X7.md).
- Inputs for which Vulkan leaves `log2` undefined (0 and below) matched on this driver only.
- A 32-bit export to an integer target needs the target's format, which is draw state. Today
  its output is always a float, so a clear of an integer target with `pix_clear_p` is wrong.

### Building the draw test

`crates/gpu/tests/services` compiles gpu's own device layer into the test through `#[path]`.
gpu's public API can't draw with a buffer bound, and `unsafe` may only be in
`services/platform`. **It depends on which modules of `gpu/src` that layer uses.** The branch
in `D:\Projects\psxrs-render` makes it use `services::phases`. When both are merged, add that
file to `tests/services/mod.rs` the same way, and anything else it then names.

### Provenance (R2)

| Fact | Tag | Source |
|---|---|---|
| Entry registers, pass-through bit, user-data count | reference-matched, and seen | rps5e `ps5gpu/src/shader/mod.rs:619-637`, `pipeline/provider.rs:1729-1744`, `pipeline/created.rs:154`; AnyPS5 `DrawDecode.cpp:27,130`; the programs |
| Draw-modifier bits 0 and 2 | reference-matched, and seen | AnyPS5 `SceShaders.hpp:30-41`; the programs |
| `v_mad`, `v_mac`, `v_madmk`, `v_madak` round twice; `v_fma`, `v_fmac`, `v_fmaak` once | reference-matched | rps5e `ps5shader/src/translate/float.rs:1631-1674` |
| `v_med3_f32` with NaN; the `v_fract_f32` limit; NaN in `v_cvt_flr_i32_f32` | reference-matched | rps5e `float.rs:1708-1724`, `:836-842`, `:1354-1363` |
| Integer packs saturate; `pknorm` rounds the exact product once | reference-matched | rps5e `translate/vector.rs:999-1017`, `float.rs:1365-1390` |
| A flushed product that rounds up to the smallest normal float stays it | reference-matched | rps5e `translate/mod.rs:213-215` |
| Scalar-load address parts each ignore their low two bits | reference-matched | AMD's RDNA ISA text, from memory and not looked up in this wave |
| `SPI_SHADER_COL_FORMAT` values | reference-matched, and seen | Mesa `sid.h`, from memory; all nine values from 1 to 9 occur, and every export fits its value. AnyPS5's test uses 7 for uint |
| T# types 9 and 10 | reference-matched | as on gfx7. Not compared with a gfx10 T#: the title's files hold none |

### Side findings (not changed)

1. **The gfx7 modules have the same faults in 16-bit float exports, NaN and infinity, and
   `NonWritable`.** gfx7 `v_med3_f32` and `v_fract_f32` also ignore NaN and the limit. The
   brief keeps the gfx7 modules as they are. These are from the code and the gfx10 runs: no
   gfx7 program was run to see them.
2. **`grayscale` is not the same effect on PS5 as in its GL source.** It multiplies the texel
   by the vertex colour first, and its weights are 0.2126, 0.7152 and 0.0722, where the GL
   source has 0.2125, 0.7154 and 0.0721. The translation equals the interpreter, so this is the
   title's. A GL source can't be assumed to match its effect's PS5 program.

## Slice R3: the game vertex programs' fetch, and the gfx7 check

**Goal:** the 22 game vertex programs compile and read the right vertices, `sprite` draws a
textured quad on GPU 1, and each fault R2 suspects on gfx7 is shown or ruled out there.

**What would disprove the approach:** a V# that depends on something only a lane knows, or a
format rule on which the references disagree.

### Plan

1. **Lowering and scalar rules:** `s_bfe_u64`, `s_lshl4_add_u32`, a table load at a computed
   byte offset (a new IR value, `PointerWord`), and `buffer_load_format_*`.
2. **Design (a): evaluate per draw, then specialise.** The program's own scalar code becomes IR
   like any other code. A formatted load keeps the IR values of its four V# words. For each
   draw, `FetchPlan` evaluates them on the CPU. The module is compiled for the **shape** of each
   V# (its format, component selects and range check). Its stride, record count and alignment
   are run-time words.
3. **Formats** (`model/gfx10/buffer_format.rs`): unified format numbers, checked with LLVM's
   names. `translate/gfx10/` reads and converts them.
4. **Tests.** Default: scalar rules with `llvm-mc`'s words, shapes, and range checks. The
   interpreter gets its own loads. GPU: a value run for every format, and the textured quad.
5. **The gfx7 check**, one commit per fault, with the fingerprint before and after.

### Expected files

`crates/shader/src`: `model/fetch_plan.rs`, `model/buffer_shape.rs`,
`model/gfx10/buffer_format.rs`, `translate/gfx10/{scalar,formatted,component}.rs`, and changes
in the lowering, the plan, the passes and the SPIR-V backend. `crates/shader/tests` and
`crates/gpu/tests`: `gfx10_fetch*.rs` and their support.

### Side finding from R1 (gfx7, not changed)

X7.md's two unknown encodings in a Gravity Rush 2 program, operand 249 and class prefix
110011, have the numbers of SDWA and of gfx10's VOP3P. Not checked any further.
