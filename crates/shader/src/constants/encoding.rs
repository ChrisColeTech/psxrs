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
/// An operand number LLVM's tables leave unused. In the one program that has it, every
/// instruction using it is followed by a dword, the way a literal is.
pub const OPERAND_TAGGED: u32 = 249;
/// The bits below the six-bit class prefix.
pub const EXTENDED_PAYLOAD_MASK: u32 = 0x03ff_ffff;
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
/// `v_readlane_b32` and `v_writelane_b32` in the VOP2 encoding: VSRC1 holds a scalar source.
pub const VOP2_READLANE: u16 = 1;
pub const VOP2_WRITELANE: u16 = 2;

/// The vector opcodes below this are the compares. Their number is a group (bits 4 and up)
/// and an outcome mask (bits 0-3); the integer groups use eight of the sixteen masks.
pub const VOP_COMPARE_END: u16 = 256;
pub const COMPARE_GROUP_SHIFT: u16 = 4;
pub const COMPARE_MASK_BITS: u16 = 0xf;
pub const COMPARE_INTEGER_MASKS: u8 = 8;
/// Outcome masks: bit 0 less, bit 1 equal, bit 2 greater, bit 3 unordered.
pub const COMPARE_LESS: u8 = 0b001;
pub const COMPARE_EQUAL: u8 = 0b010;
pub const COMPARE_GREATER: u8 = 0b100;
pub const COMPARE_NOT_EQUAL: u8 = 0b101;
pub const COMPARE_UNORDERED_BIT: u8 = 0b1000;
/// A 64-bit mask constant with every lane set, as its low word.
pub const MASK_ALL_LANES: u32 = u32::MAX;

/// SOPP opcodes that branch: `s_branch` and the six conditional forms.
pub const SOPP_BRANCHES: [u16; 7] = [2, 4, 5, 6, 7, 8, 9];
pub const EXPORT_DEPTH: u8 = 8;
/// An export that writes no target: it still carries its flags (the ISA's `exp null`).
pub const EXPORT_NULL: u8 = 9;

pub const EXPORT_RENDER_TARGET_LAST: u8 = 7;
/// A colour target's channels as the program exports them (`ShaderRegisters::color_orders`).
pub const COLOR_IN_ORDER: [u8; 4] = [0, 1, 2, 3];
/// The channels of a four-channel colour target in the alternate component swap: blue, green,
/// red, alpha in memory, so the device's first channel takes the program's third.
pub const COLOR_SWAPPED_ORDER: [u8; 4] = [2, 1, 0, 3];
pub const EXPORT_POSITION_FIRST: u8 = 12;
pub const EXPORT_POSITION_LAST: u8 = 15;
pub const EXPORT_PARAMETER_FIRST: u8 = 32;
pub const EXPORT_PARAMETER_LAST: u8 = 63;

/// T# word 3, bits 28..=31: the resource type. 9 is a 2D image.
pub const IMAGE_TYPE_SHIFT: u32 = 28;
pub const IMAGE_TYPE_2D: u32 = 9;
pub const IMAGE_TYPE_3D: u32 = 10;
pub const IMAGE_TYPE_CUBE: u32 = 11;
pub const IMAGE_TYPE_2D_ARRAY: u32 = 13;
/// A sample's packed texel offset: one signed 6-bit count per coordinate, a byte apart.
pub const TEXEL_OFFSET_BITS: u32 = 6;
pub const TEXEL_OFFSET_STRIDE: u32 = 8;
pub const IMAGE_DESCRIPTOR_DWORDS: usize = 8;
pub const IMAGE_DESCRIPTOR_SHORT_DWORDS: usize = 4;
pub const SAMPLER_DESCRIPTOR_DWORDS: usize = 4;

/// The width of a 16-bit float: the shift to the high half of a packed pair.
pub const HALF_BITS: u32 = 16;
/// Buffer data formats whose components are whole dwords, with their component counts:
/// 32, 32_32, 32_32_32 and 32_32_32_32.
pub const DATA_FORMAT_WORDS: [(u8, u8); 4] = [(4, 1), (11, 2), (13, 3), (14, 4)];
pub const NUMBER_FORMAT_USCALED: u8 = 2;
pub const NUMBER_FORMAT_SSCALED: u8 = 3;
pub const NUMBER_FORMAT_UINT: u8 = 4;
pub const NUMBER_FORMAT_SINT: u8 = 5;
pub const NUMBER_FORMAT_FLOAT: u8 = 7;
/// The normalized number formats: UNORM, SNORM, and the console's SNORM_NZ.
pub const NUMBER_FORMAT_UNORM: u8 = 0;
pub const NUMBER_FORMAT_SNORM: u8 = 1;
pub const NUMBER_FORMAT_SNORM_NZ: u8 = 6;

/// `ds_swizzle_b32` offset field: bit 15 selects the quad permute, whose low byte holds the
/// lane (two bits each) that lanes 0-3 of every 2x2 pixel quad read.
pub const SWIZZLE_QUAD_MODE: u16 = 0x8000;
pub const SWIZZLE_QUAD_PATTERN: u16 = 0x00ff;
pub const QUAD_LANES: u16 = 4;
pub const QUAD_LANE_BITS: u16 = 2;
pub const QUAD_LANE_MASK: u16 = 3;
/// A quad's lanes: its first pixel, the pixel to the right of it, the pixel below it.
pub const QUAD_ORIGIN_LANE: u8 = 0;
pub const QUAD_RIGHT_LANE: u8 = 1;
pub const QUAD_BELOW_LANE: u8 = 2;

/// A vertex program starts with the vertex index in v0 and the instance index in v3.
pub const VERTEX_INSTANCE_REGISTER: usize = 3;
/// A pointer fills two SGPRs.
pub const POINTER_DWORDS: usize = 2;
pub const BYTE_TO_DWORD_SHIFT: u32 = 2;
/// Scalar loads ignore the low two bits of each part of an address.
pub const DWORD_ADDRESS_MASK: u64 = !3;
/// A formatted load's binding starts less than this before its buffer. No Vulkan device may
/// ask for a larger storage buffer offset alignment.
pub const MAX_FETCH_ALIGNMENT: u32 = 256;
/// V# word 1, bits 16-29: the stride in bytes.
pub const BUFFER_STRIDE_SHIFT: u32 = 16;
pub const BUFFER_STRIDE_MASK: u32 = 0x3fff;

/// `SPI_PS_INPUT_ENA` bits 8-11: the window position as floats (x, y, z, w).
pub const PS_INPUT_POSITION_FIRST: u32 = 8;
pub const PS_INPUT_POSITION_LAST: u32 = 11;

/// `SPI_PS_INPUT_ENA` bits, in the order the hardware packs the enabled inputs into VGPRs.
pub const PS_INPUT_BITS: u32 = 16;
pub const PS_INPUT_PULL_MODEL_BIT: u32 = 3;
pub const PS_INPUT_PULL_MODEL_REGISTERS: u8 = 3;
/// `SPI_PS_INPUT_ENA` bit 13: the ancillary word, `layer << 16 | sample << 8 | primitive
/// class` (reference-matched: rps5e `ps5gpu/src/shader/io.rs` `pack_ancillary`).
pub const PS_INPUT_ANCILLARY_BIT: u32 = 13;
/// `SPI_PS_INPUT_ENA` bit 12: the front-facing flag, 1 for a front face.
pub const PS_INPUT_FRONT_FACE_BIT: u32 = 12;
pub const ANCILLARY_LAYER_SHIFT: u32 = 16;
/// The layer field's 13 bits.
pub const ANCILLARY_LAYER_MASK: u32 = 0x1fff;
/// Primitive classes 0 (points), 1 (lines), 2 (triangles) and 3 (rectangles), in bits 0-1.
pub const ANCILLARY_CLASS_LAST: u32 = 3;
