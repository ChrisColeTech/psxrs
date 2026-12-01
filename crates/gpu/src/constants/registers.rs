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
/// Top-left word, then bottom-right.
pub const SCREEN_SCISSOR: u32 = 0xa00c;
/// `DB_Z_INFO`.
pub const DEPTH_INFO: u32 = 0xa010;
pub const WINDOW_OFFSET: u32 = 0xa080;
pub const WINDOW_SCISSOR: u32 = 0xa081;
pub const COLOR_TARGET_MASK: u32 = 0xa08e;
pub const GENERIC_SCISSOR: u32 = 0xa090;
pub const VIEWPORT_SCISSOR_0: u32 = 0xa094;
/// Viewport 0's x scale, x offset, y scale, y offset, z scale, z offset (floats).
pub const VIEWPORT_0: u32 = 0xa10f;
pub const BLEND_CONTROL_0: u32 = 0xa1e0;
pub const DEPTH_CONTROL: u32 = 0xa200;
pub const CLIPPER_CONTROL: u32 = 0xa204;
pub const POLYGON_CONTROL: u32 = 0xa205;
pub const VIEWPORT_CONTROL: u32 = 0xa206;
/// `PA_SC_MODE_CNTL_0`.
pub const MODE_CONTROL: u32 = 0xa292;
pub const SHADER_STAGES: u32 = 0xa2d5;
pub const COLOR_0_BASE: u32 = 0xa318;
/// Words from one color target's registers to the next one's.
pub const COLOR_TARGET_STRIDE: u32 = 15;
pub const COLOR_TARGETS: u32 = 8;
pub const PRIMITIVE_TYPE: u32 = 0xc242;

/// The primitive type number of a rectangle list.
pub const RECT_LIST: u32 = 17;

/// `DB_RENDER_CONTROL` (bit 0: this draw clears depth) and the depth it clears to (a float).
pub const DEPTH_RENDER_CONTROL: u32 = 0xa000;
pub const DEPTH_CLEAR: u32 = 0xa00b;
/// `DB_STENCIL_CLEAR`: the value bit 1 of the render control clears the stencil plane to.
pub const STENCIL_CLEAR: u32 = 0xa00a;
/// `DB_Z_WRITE_BASE` and `DB_DEPTH_SIZE` (reference-matched: `regs_depth.h:186-250`).
pub const DEPTH_WRITE_BASE: u32 = 0xa014;
pub const DEPTH_SIZE: u32 = 0xa016;
/// `DB_STENCIL_INFO` (bit 0: the depth target has a stencil plane).
pub const STENCIL_INFO: u32 = 0xa011;
/// `DB_STENCIL_CONTROL`, then the front and the back reference words.
pub const STENCIL_CONTROL: u32 = 0xa10b;
/// Red, green, blue, alpha blend constants (floats).
pub const BLEND_CONSTANTS: u32 = 0xa105;
/// `SPI_PS_INPUT_CNTL_0`: one word per pixel input (reference-matched: `regs.cpp:81-83`,
/// `regs_shader.h:97-103`), and `SPI_PS_INPUT_ENA`.
pub const PIXEL_INPUT_CONTROL_0: u32 = 0xa191;
pub const PIXEL_INPUT_ENABLE: u32 = 0xa1b3;
/// `CB_COLOR_CONTROL`: bits 4-6 the mode (0 no colour output, 1 normal).
pub const COLOR_CONTROL: u32 = 0xa202;
