//! The layouts PS5 shaders are stored in. Offsets in the shader object are reference-matched
//! (docs/waves/RDNA.md); the footer, the `agc ` chunk and the ELF sections were read off the
//! title's files.

pub const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
/// 64-bit, little-endian.
pub const ELF_IDENT: [u8; 2] = [2, 1];
pub const ELF_IDENT_OFFSET: usize = 4;
pub const ELF_MACHINE: usize = 0x12;
pub const ELF_MACHINE_AMDGPU: u16 = 224;
pub const ELF_SECTIONS: usize = 0x28;
pub const ELF_SECTION_SIZE: usize = 0x3a;
pub const ELF_SECTION_COUNT: usize = 0x3c;
pub const ELF_SECTION_NAMES: usize = 0x3e;
pub const SECTION_BYTES: usize = 64;
pub const SECTION_OFFSET: usize = 0x18;
pub const SECTION_LENGTH: usize = 0x20;
pub const SECTION_TEXT: &str = ".shader_text";
pub const SECTION_HEADER: &str = ".shader_header";

pub const RIFF_MAGIC: &[u8; 4] = b"RIFF";
pub const RIFF_FORM: &[u8; 4] = b"SHDR";
pub const RIFF_HEADER_BYTES: usize = 12;
pub const CHUNK_HEADER_BYTES: usize = 8;
pub const CHUNK_AGC: &[u8; 4] = b"agc ";
/// The `agc ` chunk starts with four offset and length pairs that cover the rest of it in
/// order: the vertex stage's resource names and ELF, then the pixel stage's.
pub const CHUNK_PARTS: usize = 4;
pub const CHUNK_ELFS: [usize; 2] = [1, 3];
pub const PART_BYTES: usize = 8;

/// The object's magic `1234` and version 0x18, as bytes.
pub const OBJECT_SIGNATURE: &[u8; 8] = b"1234\x18\0\0\0";
pub const OBJECT_BYTES: usize = 0x60;
pub const OBJECT_CONTEXT: usize = 0x18;
pub const OBJECT_SHADER: usize = 0x20;
pub const OBJECT_SPECIALS: usize = 0x28;
pub const OBJECT_INPUTS: usize = 0x30;
pub const OBJECT_OUTPUTS: usize = 0x38;
pub const OBJECT_HEADER_SIZE: usize = 0x40;
pub const OBJECT_SHADER_SIZE: usize = 0x44;
pub const OBJECT_INPUT_COUNT: usize = 0x50;
pub const OBJECT_OUTPUT_COUNT: usize = 0x56;
pub const OBJECT_SPECIALS_SIZE: usize = 0x58;
pub const OBJECT_STAGE: usize = 0x5a;
/// Compute 0, pixel 1, geometry 2; the stages after it aren't read.
pub const STAGE_LAST_READ: u8 = 2;
pub const OBJECT_CONTEXT_COUNT: usize = 0x5b;
pub const OBJECT_SHADER_COUNT: usize = 0x5c;
pub const REGISTER_BYTES: usize = 8;
pub const SEMANTIC_BYTES: usize = 4;
pub const SEMANTIC_LIMIT: usize = 256;

pub const SPECIALS_BYTES: usize = 0x30;
pub const SPECIALS_STAGES: usize = 0x08;
pub const SPECIALS_DISPATCH: usize = 0x10;
pub const SPECIALS_USER_DATA: usize = 0x14;
pub const SPECIALS_DRAW: usize = 0x18;
pub const SPECIALS_PRIMITIVE: usize = 0x20;
pub const SPECIALS_USER_VGPRS: usize = 0x28;

/// The program checksum registers, in the shader register space. Each table has its own
/// twice: the footer's offset from the code's start (low 24 bits), then the footer's hash.
pub const CHECKSUM_COMPUTE: u32 = 0x22a;
pub const CHECKSUM_PIXEL: u32 = 0x006;
pub const CHECKSUM_GEOMETRY: u32 = 0x080;
pub const CHECKSUM_OFFSET_MASK: u32 = 0x00ff_ffff;

/// Where each stage's wave size is. A set bit means 32 lanes.
pub const STAGES_ENABLE: u32 = 0x2d5;
pub const STAGES_GEOMETRY_WAVE32: u32 = 1 << 22;
pub const PIXEL_INPUT_CONTROL: u32 = 0x1b6;
pub const PIXEL_WAVE32: u32 = 1 << 15;
pub const DISPATCH_WAVE32: u32 = 1 << 15;
/// `USE_THREAD_DIMENSIONS`: a dispatch's size is in threads, not groups.
pub const DISPATCH_THREAD_DIMENSIONS: u32 = 1 << 5;

/// `VGT_SHADER_STAGES_EN` of a program that passes its primitives through: PRIMGEN_EN (bit
/// 13) and PRIMGEN_PASSTHRU_EN (bit 25), and no other stage.
pub const STAGES_PASS_THROUGH: u32 = 0x0200_2000;

/// The fast-launch (mesh) value: GS_EN (5), ES_EN = 2 (4-3), PRIMGEN_EN (13), GS_FAST_LAUNCH
/// = 1 (bits 19-20). AnyPS5 `State.cpp:1485-1487` (reference-matched).
pub const STAGES_FAST_LAUNCH: u32 = 0x0008_2030;
/// `GE_CNTL` (user config 0x25b): primitives in bits 0-8, vertices in 9-17 per subgroup.
pub const MESH_GROUP_FIELD: u32 = 0x1ff;
pub const MESH_GROUP_VERTICES_SHIFT: u32 = 9;
/// `GE_MAX_OUTPUT_PER_SUBGROUP` and `GE_NGG_SUBGRP_CNTL` (its amplification, bits 0-8), in
/// the context register space.
pub const MESH_MAX_VERTICES: u32 = 0x1ff;
pub const MESH_AMPLIFICATION: u32 = 0x2d3;
/// A mesh program's merged wave information (s3): the wave's number in its subgroup at bit
/// 24, the subgroup's waves at 28, and in the first wave its one vertex and one primitive
/// (bits 0 and 8). s2 holds the subgroup's one vertex at bit 12 and one primitive at 22.
pub const MESH_WAVE_INFO_SHIFT: u32 = 24;
pub const MESH_WAVES_SHIFT: u32 = 28;
pub const MESH_FIRST_WAVE_COUNTS: u32 = 0x0101;
pub const MESH_SUBGROUP_COUNTS: u32 = 1 << 12 | 1 << 22;
/// `VGT_GS_OUT_PRIM_TYPE` of triangles.
pub const MESH_TRIANGLES: u32 = 2;
/// Geometry RSRC2: LDS_SIZE (bits 19-26) in blocks of 128 bytes (AnyPS5 `State.cpp:1453`).
pub const GEOMETRY_SHARED_SHIFT: u32 = 19;
pub const GEOMETRY_SHARED_MASK: u32 = 0xff;
pub const GEOMETRY_SHARED_BLOCK_DWORDS: u32 = 32;

/// Each stage's first resource register (RSRC1), in the shader register space. RSRC2 follows.
pub const PIXEL_RESOURCES: u32 = 0x00a;
pub const GEOMETRY_RESOURCES: u32 = 0x08a;
pub const COMPUTE_RESOURCES: u32 = 0x212;
pub const COMPUTE_GROUP_SIZE: u32 = 0x207;
/// RSRC1: FLOAT_MODE (bits 12-19), DX10_CLAMP (21) and IEEE_MODE (23), and the values the
/// title's programs all have.
pub const FLOAT_MODE_BITS: u32 = 0x00af_f000;
pub const FLOAT_MODE: u32 = 0x002c_0000;
/// RSRC2: USER_SGPR (bits 1-5) and USER_SGPR_MSB (27).
pub const USER_COUNT_SHIFT: u32 = 1;
pub const USER_COUNT_MASK: u32 = 0x1f;
pub const USER_COUNT_HIGH_SHIFT: u32 = 27;
/// Geometry RSRC2: ES_VGPR_COMP_CNT. At 3 the hardware loads v5 to v8.
pub const VERTEX_INPUTS_SHIFT: u32 = 16;
pub const VERTEX_INPUTS_MASK: u32 = 3;
pub const VERTEX_INPUTS_ALL: u32 = 3;

/// `PA_CL_VS_OUT_CNTL`, in the context register space.
pub const GEOMETRY_POSITION_CONTROL: u32 = 0x207;
pub const PIXEL_INPUT_ENABLE: u32 = 0x1b3;
pub const PIXEL_INPUT_ADDRESS: u32 = 0x1b4;
pub const PIXEL_BARYCENTRIC_CONTROL: u32 = 0x1b8;
pub const PIXEL_COLOR_FORMATS: u32 = 0x1c5;
/// `SPI_SHADER_Z_FORMAT` and `DB_SHADER_CONTROL`: what a depth export holds, and whether the
/// depth unit takes the depth from it.
pub const PIXEL_Z_FORMAT: u32 = 0x1c4;
pub const PIXEL_DEPTH_CONTROL: u32 = 0x203;
/// `SPI_BARYC_CNTL`: how the front-face input is written. No rule reads that input. The
/// other fields move a position or a barycentric off the pixel center.
pub const FRONT_FACE_ALL_BITS: u32 = 1 << 24;

/// The footer is the last thing in a shader's bytes.
pub const FOOTER_MAGIC: &[u8; 8] = b"barefoot";
pub const FOOTER_BYTES: usize = 48;
pub const FOOTER_HASH: usize = 8;
pub const FOOTER_CODE_BYTES: usize = 20;
/// The size of a constant block that follows the code at the next multiple of 16 (GTA VI: 587
/// of 18,997 footers; Tetris: none).
pub const FOOTER_DATA_BYTES: usize = 24;
/// The debug block after the code and its constants, which starts at the next multiple of 16.
pub const DEBUG_MAGIC: &[u8; 4] = b"sl00";
pub const DEBUG_ALIGNMENT: usize = 16;
