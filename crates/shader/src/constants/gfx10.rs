//! gfx10 operand numbers and instruction fields. Numbers that gfx7 gives another meaning, or
//! none, are defined here and never shared with the gfx7 constants.

/// The scalar registers: two more than gfx7.
pub const SGPR_LAST: u32 = 105;
pub const VCC_LO: u32 = 106;
pub const VCC_HI: u32 = 107;
pub const M0: u32 = 124;
/// Reads as 0 and drops writes. gfx7 has no such register.
pub const NULL: u32 = 125;
pub const EXEC_LO: u32 = 126;
pub const EXEC_HI: u32 = 127;
pub const INTEGER_ZERO: u32 = 128;
pub const INTEGER_POSITIVE_LAST: u32 = 192;
pub const INTEGER_NEGATIVE_LAST: u32 = 208;
pub const FLOAT_FIRST: u32 = 240;
pub const FLOAT_LAST: u32 = 248;
/// Operands 240 to 248; the last, 1/(2 pi), is not an operand on gfx7.
pub const FLOATS: [u32; 9] = [
    0x3f00_0000,
    0xbf00_0000,
    0x3f80_0000,
    0xbf80_0000,
    0x4000_0000,
    0xc000_0000,
    0x4080_0000,
    0xc080_0000,
    0x3e22_f983,
];
/// The same operands as a 16-bit source reads them: the 16-bit float in the low half, 0 above
/// it (rps5e `translate/operand.rs` `src_f16_word`; 1/(2 pi) is LLVM's `0x3118`).
pub const HALF_FLOATS: [u32; 9] = [
    0x3800, 0xb800, 0x3c00, 0xbc00, 0x4000, 0xc000, 0x4400, 0xc400, 0x3118,
];
pub const DPP8: u32 = 233;
pub const DPP8_FETCH_INACTIVE: u32 = 234;
pub const SDWA: u32 = 249;
pub const DPP16: u32 = 250;
/// DPP16's patterns (`dpp_ctrl`, LLVM `DppCtrl`): quad_perm up to 0xff, then row_shl,
/// row_shr and row_ror by 1-15, row_mirror, row_half_mirror, row_share and row_xmask by 0-15.
/// gfx10 has no wave shifts or row broadcasts.
pub const DPP_QUAD_LAST: u16 = 0xff;
pub const DPP_ROW_SHL: u16 = 0x100;
pub const DPP_ROW_SHR: u16 = 0x110;
pub const DPP_ROW_ROR: u16 = 0x120;
pub const DPP_ROW_MIRROR: u16 = 0x140;
pub const DPP_ROW_HALF_MIRROR: u16 = 0x141;
pub const DPP_ROW_SHARE: u16 = 0x150;
pub const DPP_ROW_XMASK: u16 = 0x160;
/// The DPP16 dword: bit 17 is reserved.
pub const DPP_RESERVED: u32 = 1 << 17;
/// The second source's modifiers, which VOP1 has no source for.
pub const DPP_SECOND_MODIFIERS: u32 = 0x00c0_0000;
pub const SCC: u32 = 253;
pub const LITERAL: u32 = 255;
pub const VGPR_FIRST: u32 = 256;
pub const SOURCE_LAST: u32 = 511;

/// A register width in the opcode table that depends on the wave size: one bit per lane.
pub const MASK_WIDTH: u8 = u8::MAX;

/// Where the short vector opcodes sit in the VOP3 opcode space: VOPC below 256, VOP2 from 256,
/// VOP1 from 384 up to 512. The numbers from 320 to 383 and from 512 are VOP3's own.
pub const VOP3_VOP2_BASE: u16 = 256;
pub const VOP3_VOP2_END: u16 = 320;
pub const VOP3_VOP1_BASE: u16 = 384;
pub const VOP3_VOP1_END: u16 = 512;

pub const EXPORT_COLOR_LAST: u8 = 7;
/// `mrtz` and `null`, as on gfx7.
pub const EXPORT_DEPTH: u8 = 8;
pub const EXPORT_NULL: u8 = 9;
pub const EXPORT_POSITION_FIRST: u8 = 12;
pub const EXPORT_POSITION_LAST: u8 = 16;
/// The primitive a geometry stage draws. gfx7 has no such target.
pub const EXPORT_PRIMITIVE: u8 = 20;
pub const EXPORT_PARAMETER_FIRST: u8 = 32;
pub const EXPORT_PARAMETER_LAST: u8 = 63;

/// A vertex program's entry state (docs/waves/RDNA.md, "The entry state"): the first user
/// word's SGPR, then the registers that hold the vertex and the instance index.
pub const GEOMETRY_USER_SGPR: u8 = 8;
pub const GEOMETRY_VERTEX_REGISTER: usize = 5;
pub const GEOMETRY_INSTANCE_REGISTER: usize = 8;
/// The most user-data words a graphics stage has; gfx7 has sixteen.
pub const USER_DATA_SGPRS: u8 = 32;
/// The largest result of `v_fract_f32`, the float below 1.0.
pub const FRACT_LIMIT: u32 = 0x3f7f_ffff;

/// V# word 1: swizzled addressing. The stride is where it is on gfx7.
pub const V_SWIZZLE: u32 = 1 << 31;
/// The 48-bit address that a V#'s or a pointer's first two words hold.
pub const ADDRESS_HIGH_MASK: u32 = 0xffff;
/// V# word 3: four 3-bit component selects, the format, the flag that adds the lane number
/// to the index, the range check (`OOB_SELECT`) and the type, which is 0 for a buffer.
pub const V_SELECTS_MASK: u32 = 0xfff;
pub const V_SELECT_BITS: u32 = 3;
pub const V_SELECT_MASK: u32 = 7;
pub const V_FORMAT_SHIFT: u32 = 12;
pub const V_FORMAT_MASK: u32 = 0x7f;
pub const V_ADD_LANE: u32 = 1 << 23;
pub const V_RANGE_SHIFT: u32 = 28;
pub const V_TWO_BITS: u32 = 3;
pub const V_TYPE_SHIFT: u32 = 30;

/// `PA_CL_VS_OUT_CNTL` when the second position export is the misc vector (bits 21 and 24)
/// and its z is the target's layer (bit 18).
pub const POSITION_LAYER: u32 = 0x0124_0000;
/// The bits of that channel that are the layer.
pub const LAYER_MASK: u32 = 0x7ff;

/// The most address registers a MIMG instruction names: one, then four per NSA dword (three).
pub const IMAGE_ADDRESSES: usize = 13;

pub const FIELD_LAYER: &str = "layer export";
pub const FIELD_BUFFER: &str = "buffer descriptor";
pub const FIELD_BUFFER_SHAPE: &str = "buffer shape";
pub const FIELD_PROLOGUE: &str = "primitive prologue";
pub const FIELD_COLOR_FORMAT: &str = "colour format";
pub const FIELD_DPP: &str = "DPP";
pub const FIELD_SDWA: &str = "SDWA";
pub const FIELD_FORM: &str = "encoding form";
pub const FIELD_RESERVED: &str = "reserved bits";
pub const FIELD_ADDRESS: &str = "address registers";
pub const FIELD_DIMENSION: &str = "image dimension";
pub const FIELD_IMAGE_FLAGS: &str = "image flags";
pub const FIELD_BUFFER_FLAGS: &str = "buffer flags";
pub const FIELD_FLAT: &str = "global access";
pub const FIELD_PACKED: &str = "packed math";
/// VOP3P: bits 23 to 25 of the first word are clear (the prefix is nine bits).
pub const VOP3P_RESERVED: u32 = 0x0380_0000;
/// How many bytes from a global load's pointer the module binds: a design limit of this
/// translator, not a console value (`translate/gfx10/global.rs`).
pub const GLOBAL_WINDOW_BYTES: u32 = 0x1_0000;
/// The fourth word of the V# a global load reads through: range check 3 (raw), format 77
/// (32-bit float x4) and the selects x, y, z, w, which `BufferShape::of` takes.
pub const GLOBAL_CONTROL: u32 = 3 << 28 | 77 << 12 | 0xfac;
pub const FIELD_SHARED: &str = "shared memory";
pub const FIELD_LOWERING: &str = "translation";
pub const NOT_LOWERED: &str = "no gfx10 translation rule";
pub const NO_END: &str = "the program does not end at s_endpgm";
pub const NO_FETCH_SHADER: &str = "gfx10 programs have no fetch shader";
