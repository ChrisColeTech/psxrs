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

### Side finding (gfx7, not changed)

X7.md's two unknown encodings in a Gravity Rush 2 program, operand 249 and class prefix
110011, have the numbers of SDWA and of gfx10's VOP3P. Not checked any further.
