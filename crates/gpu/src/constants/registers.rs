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
/// The shader register block's first word (SH): an indirect draw's base vertex and first
/// instance go to `SHADER_REGISTER_BASE + base_vtx_loc` (`gnm_draws2.rs` `sgpr`).
pub const SHADER_REGISTER_BASE: u32 = 0x2c00;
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
/// `DB_STENCIL_READ_BASE` and `DB_STENCIL_WRITE_BASE`: the stencil plane's address >> 8
/// (gfx7: Z read, stencil read, Z write, stencil write at 0xa012..0xa015; reference-matched:
/// shadPS4 `amdgpu/regs_depth.h:272-282`).
pub const STENCIL_READ_BASE: u32 = 0xa013;
pub const STENCIL_WRITE_BASE: u32 = 0xa015;
/// `DB_STENCIL_CONTROL`, then the front and the back reference words.
pub const STENCIL_CONTROL: u32 = 0xa10b;
/// Red, green, blue, alpha blend constants (floats).
pub const BLEND_CONSTANTS: u32 = 0xa105;
/// `SPI_PS_INPUT_CNTL_0`: one word per pixel input (reference-matched: `regs.cpp:81-83`,
/// `regs_shader.h:97-103`), and `SPI_PS_INPUT_ENA`.
pub const PIXEL_INPUT_CONTROL_0: u32 = 0xa191;
pub const PIXEL_INPUT_ENABLE: u32 = 0xa1b3;
/// `SPI_PS_INPUT_ADDR`: which pixel inputs take VGPRs, in bit order; one it has and
/// `SPI_PS_INPUT_ENA` lacks takes its registers and reads 0 (reference-matched: shadPS4
/// `vk_pipeline_cache.cpp:173`, `frontend/translate/translate.cpp:25-62,179-250`).
pub const PIXEL_INPUT_ADDRESS: u32 = 0xa1b4;
/// `DB_SHADER_CONTROL`: `Z_ORDER` (bits 4-5), `KILL_ENABLE` (6), `DEPTH_BEFORE_SHADER` (12).
pub const DEPTH_SHADER_CONTROL: u32 = 0xa203;
/// `Z_ORDER`'s early bit (`EARLY_Z_THEN_LATE_Z`, `EARLY_Z_THEN_RE_Z`), `KILL_ENABLE` and
/// `DEPTH_BEFORE_SHADER` (reference-matched: shadPS4 `amdgpu/regs_depth.h:14-40`).
pub const Z_ORDER_EARLY_BIT: u32 = 1 << 4;
pub const KILL_ENABLE_BIT: u32 = 1 << 6;
pub const DEPTH_BEFORE_SHADER_BIT: u32 = 1 << 12;
/// `VGT_INSTANCE_STEP_RATE_0/1`: the divisors a vertex program's v1 and v2 read the instance
/// index over (reference-matched: shadPS4 `regs.cpp:116-117`).
pub const INSTANCE_STEP_RATE_0: u32 = 0xa2a8;
/// `CB_COLOR_CONTROL`: bits 4-6 the mode (0 no colour output, 1 normal).
pub const COLOR_CONTROL: u32 = 0xa202;
/// `CB_SHADER_MASK` and `SPI_SHADER_COL_FORMAT`: four bits a target (reference-matched:
/// `regs.cpp:73,87`).
pub const COLOR_SHADER_MASK: u32 = 0xa08f;
pub const COLOR_EXPORT_FORMAT: u32 = 0xa1c5;

/// A colour target's info word's fields (reference-matched: `regs_color.h:150-174`).
pub const COLOR_INFO_ENDIAN: u32 = 3;
pub const COLOR_INFO_FAST_CLEAR: u32 = 1 << 13;
pub const COLOR_INFO_COMPRESSION: u32 = 1 << 14;
pub const COLOR_INFO_BLEND_CLAMP: u32 = 1 << 15;
pub const COLOR_INFO_BLEND_BYPASS: u32 = 1 << 16;
pub const COLOR_INFO_DCC: u32 = 1 << 28;
pub const COLOR_INFO_ALTERNATE: u32 = 1 << 31;
/// Its attribute word's sample and fragment counts (`regs_color.h:175-184`).
pub const COLOR_ATTRIBUTE_SAMPLES: u32 = 0x1f << 12;
/// Bits 16-23 of the colour control when a target gets the source as it is
/// (`regs_color.h:73-93`).
pub const LOGIC_COPY: u32 = 0xcc;
