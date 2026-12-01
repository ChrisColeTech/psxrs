//! Register word addresses of the gfx7 GPU, as the register-set packets address them.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs.cpp:52-126` (the index of each
//! register), `regs.h:21-25` (the block bases and the size of the register file),
//! `regs_color.h` (a color target's fifteen registers), `regs_shader.h:56-74` (a stage's
//! program address, two resource words and sixteen user-data words).

/// The register file's size in words.
pub const COUNT: usize = 0xd000;
pub const CONTEXT_BLOCK: u32 = 0xa000;
pub const CONTEXT_BLOCK_WORDS: usize = 0x400;

/// `SPI_SHADER_PGM_LO_PS`: then the address's high word, two resource words and user data.
pub const PIXEL_PROGRAM: u32 = 0x2c08;
pub const VERTEX_PROGRAM: u32 = 0x2c48;
/// `DB_Z_INFO`.
pub const DEPTH_INFO: u32 = 0xa010;
pub const SHADER_STAGES: u32 = 0xa2d5;
pub const COLOR_0_BASE: u32 = 0xa318;
/// Words from one color target's registers to the next one's.
pub const COLOR_TARGET_STRIDE: u32 = 15;
pub const COLOR_TARGETS: u32 = 8;
pub const PRIMITIVE_TYPE: u32 = 0xc242;
