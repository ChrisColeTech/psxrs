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

/// The footer is the last thing in a shader's bytes.
pub const FOOTER_MAGIC: &[u8; 8] = b"barefoot";
pub const FOOTER_BYTES: usize = 48;
pub const FOOTER_HASH: usize = 8;
pub const FOOTER_CODE_BYTES: usize = 20;
/// The debug block after the code, which starts at the next multiple of 16.
pub const DEBUG_MAGIC: &[u8; 4] = b"sl00";
pub const DEBUG_ALIGNMENT: usize = 16;
