//! Source-operand numbering shared by the scalar and vector encodings.

pub const OPERAND_SGPR_LAST: u32 = 103;
pub const OPERAND_VCC_LO: u32 = 106;
pub const OPERAND_VCC_HI: u32 = 107;
pub const OPERAND_M0: u32 = 124;
pub const OPERAND_EXEC_LO: u32 = 126;
pub const OPERAND_EXEC_HI: u32 = 127;
pub const OPERAND_ZERO: u32 = 128;
pub const OPERAND_POSITIVE_LAST: u32 = 192;
pub const OPERAND_NEGATIVE_LAST: u32 = 208;
pub const OPERAND_FLOAT_FIRST: u32 = 240;
pub const OPERAND_VCCZ: u32 = 251;
pub const OPERAND_EXECZ: u32 = 252;
pub const OPERAND_SCC: u32 = 253;
pub const OPERAND_LITERAL: u32 = 255;
pub const OPERAND_VGPR_FIRST: u32 = 256;
pub const OPERAND_LAST: u32 = 511;

/// Operands 240..=247: 0.5, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0.
pub const OPERAND_FLOATS: [u32; 8] = [
    0x3f00_0000,
    0xbf00_0000,
    0x3f80_0000,
    0xbf80_0000,
    0x4000_0000,
    0xc000_0000,
    0x4080_0000,
    0xc080_0000,
];

pub const SGPR_COUNT: usize = 104;
pub const VGPR_COUNT: usize = 256;
pub const USER_DATA_SGPRS: u8 = 16;
pub const SIGN_BIT: u32 = 0x8000_0000;
pub const SHIFT_MASK: u32 = 31;

/// Opcode offsets of the short vector encodings inside the VOP3 opcode space.
pub const VOP2_BASE: u16 = 256;
pub const VOP1_BASE: u16 = 384;
pub const VOP2_MADMK: u16 = 32;
pub const VOP2_MADAK: u16 = 33;

/// SOPP opcodes that branch: `s_branch` and the six conditional forms.
pub const SOPP_BRANCHES: [u16; 7] = [2, 4, 5, 6, 7, 8, 9];
pub const EXPORT_DEPTH: u8 = 8;

pub const EXPORT_RENDER_TARGET_LAST: u8 = 7;
pub const EXPORT_POSITION_FIRST: u8 = 12;
pub const EXPORT_POSITION_LAST: u8 = 15;
pub const EXPORT_PARAMETER_FIRST: u8 = 32;
pub const EXPORT_PARAMETER_LAST: u8 = 63;

/// T# word 3, bits 28..=31: the resource type. 9 is a 2D image.
pub const IMAGE_TYPE_SHIFT: u32 = 28;
pub const IMAGE_TYPE_2D: u32 = 9;
pub const IMAGE_DESCRIPTOR_DWORDS: usize = 8;
pub const IMAGE_DESCRIPTOR_SHORT_DWORDS: usize = 4;
pub const SAMPLER_DESCRIPTOR_DWORDS: usize = 4;

/// `SPI_PS_INPUT_ENA` bits, in the order the hardware packs the enabled inputs into VGPRs.
pub const PS_INPUT_BITS: u32 = 16;
pub const PS_INPUT_PULL_MODEL_BIT: u32 = 3;
pub const PS_INPUT_PULL_MODEL_REGISTERS: u8 = 3;
