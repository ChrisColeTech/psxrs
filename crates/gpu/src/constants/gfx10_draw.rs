//! The gfx10 registers a draw reads, as offsets inside their banks, and which others may be set.
//! reference-matched names: rps5e `ps5gpu/src/render/regs.rs`. AnyPS5 reads the same offsets
//! in `Graphics/src/State.cpp`.

pub const RENDER_CONTROL: usize = 0x000;
pub const DEPTH_VIEW: usize = 0x002;
pub const HTILE_BASE: usize = 0x005;
pub const DEPTH_SIZE: usize = 0x007;
pub const STENCIL_CLEAR: usize = 0x00a;
pub const DEPTH_CLEAR: usize = 0x00b;
pub const SCREEN_SCISSOR: usize = 0x00c;
pub const DEPTH_INFO: usize = 0x010;
pub const STENCIL_INFO: usize = 0x011;
/// Depth and stencil, read then written. The high bits of each are in the same order.
pub const DEPTH_BASES: usize = 0x012;
pub const DEPTH_BASES_HIGH: usize = 0x01a;
pub const HTILE_BASE_HIGH: usize = 0x01e;
pub const WINDOW_OFFSET: usize = 0x080;
pub const WINDOW_SCISSOR: usize = 0x081;
pub const CLIP_RECTANGLE_RULE: usize = 0x083;
pub const TARGET_MASK: usize = 0x08e;
pub const SHADER_MASK: usize = 0x08f;
pub const GENERIC_SCISSOR: usize = 0x090;
pub const VIEWPORT_SCISSOR: usize = 0x094;
pub const VIEWPORT_DEPTH: usize = 0x0b4;
pub const BLEND_CONSTANTS: usize = 0x105;
/// `DB_STENCIL_CONTROL`, then the front and back `DB_STENCILREFMASK` (rps5e
/// `render/regs.rs:46-48`).
pub const STENCIL_CONTROL: usize = 0x10b;
pub const VIEWPORT: usize = 0x10f;
pub const PIXEL_INPUTS: usize = 0x191;
/// `SPI_PS_INPUT_CNTL_n`: the vertex program's attribute, and `FLAT_SHADE` (AnyPS5
/// `SpirvInputOutput.cpp:20`, `PsInputFlatShade`).
pub const INPUT_OFFSET: u32 = 0x1f;
pub const INPUT_FLAT_SHADE: u32 = 0x400;
pub const INPUT_ENABLE: usize = 0x1b3;
pub const INPUT_ADDRESS: usize = 0x1b4;
pub const PIXEL_IN_CONTROL: usize = 0x1b6;
pub const BARYCENTRIC_CONTROL: usize = 0x1b8;
pub const POSITION_FORMAT: usize = 0x1c3;
pub const DEPTH_EXPORT_FORMAT: usize = 0x1c4;
pub const COLOR_EXPORT_FORMAT: usize = 0x1c5;
pub const BLEND_CONTROL: usize = 0x1e0;
pub const DEPTH_CONTROL: usize = 0x200;
pub const COLOR_CONTROL: usize = 0x202;
pub const SHADER_CONTROL: usize = 0x203;
pub const CLIP_CONTROL: usize = 0x204;
pub const RASTER_CONTROL: usize = 0x205;
pub const VIEWPORT_CONTROL: usize = 0x206;
pub const POSITION_CONTROL: usize = 0x207;
pub const SCAN_CONTROL: usize = 0x292;
pub const OUTPUT_PRIMITIVE: usize = 0x29b;
pub const STAGES: usize = 0x2d5;
/// A fast-launch program's most output vertices (`GE_MAX_OUTPUT_PER_SUBGROUP`) and primitives
/// (`GE_NGG_SUBGRP_CNTL`), which its mesh shape is made from (`shader` `agc_mesh.rs`).
pub const MESH_OUTPUTS: [usize; 2] = [0x1ff, 0x2d3];
pub const COLOR_BASE: usize = 0x318;
pub const COLOR_VIEW: usize = 0x31b;
pub const COLOR_INFO: usize = 0x31c;
pub const COLOR_ATTRIBUTES: usize = 0x31d;
/// Target 0's DCC keys (`CB_COLOR0_DCC_BASE`, `_EXT`). reference-matched: rps5e
/// `ps5gpu/src/render/regs.rs:98,104`.
pub const COLOR_DCC_BASE: usize = 0x325;
pub const COLOR_DCC_BASE_HIGH: usize = 0x3a8;
pub const COLOR_BASE_HIGH: usize = 0x390;
pub const COLOR_SIZE: usize = 0x3b0;
pub const COLOR_SURFACE: usize = 0x3b8;

/// `DB_Z_INFO` bits that say how the DB works through HTILE, not where a texel is:
/// `ITERATE_FLUSH` (11), `ITERATE_256` (20) and `DECOMPRESS_ON_N_ZPLANES` (23-26). AnyPS5 reads
/// `ITERATE_256` only into a multisampled surface's layout (`State.cpp:509`,
/// `GuestTextureResource.cpp:245`); rps5e reads only the format, swizzle, `MAXMIP` and
/// `PARTIALLY_RESIDENT` (`render/mod.rs:904,1277`). A depth surface here has one sample.
pub const DEPTH_COMPRESSION_HINTS: u32 = 1 << 11 | 1 << 20 | 0xf << 23;

/// In the user-config bank.
pub const PRIMITIVE: usize = 0x242;
pub const INDEX_TYPE: usize = 0x243;
pub const INDEX_OFFSET: usize = 0x24a;

/// In the shader bank: a program's address, checksum, resources and first user data.
pub const PIXEL_ADDRESS: usize = 0x008;
pub const PIXEL_CHECKSUM: usize = 0x006;
pub const PIXEL_RESOURCES: usize = 0x00a;
pub const PIXEL_USER_DATA: usize = 0x00c;
pub const VERTEX_ADDRESS: usize = 0x0c8;
pub const VERTEX_CHECKSUM: usize = 0x080;
pub const VERTEX_RESOURCES: usize = 0x08a;
pub const VERTEX_USER_DATA: usize = 0x08c;

/// Context registers that may differ from what a clear leaves, first and last. **Any other
/// that differs stops the draw by name.** A draw reads the ones above. The rest of these can't
/// change what is drawn here:
/// - `0x08d`, `0x2fa` to `0x2fd`: the guard band, which only says where clipping is done;
/// - viewports, scissors and depth ranges 1 to 15: no viewport index can be exported;
/// - `0x1b1`, `0x1c2`: how many parameters and what kind of indices the program exports, which
///   its code says;
/// - `0x1ff`, `0x291`, `0x2ab`, `0x2d3`: how primitives are grouped. The program must pass them
///   through unchanged (`0x2d5`), so the groups don't show;
/// - `0x2ce` (`VGT_GS_MAX_VERT_OUT`): the most vertices a geometry program emits for one input
///   primitive (rps5e `render/regs.rs:79`; AnyPS5 `State.cpp:1434` reads it only on its geometry
///   path, `GS_EN`). The pass-through stages have no geometry program, so nothing reads it;
/// - blend controls 1 to 7, and colour blocks 1 to 7: only target 0 can be written;
/// - the other registers of colour block 0 (compression and clear colours), and `0x2af`: no
///   colour compression can be on, and depth compression can't be read.
pub const CONTEXT_KNOWN: [(usize, usize); 36] = [
    (0x000, 0x000),
    (0x002, 0x002),
    (0x005, 0x005),
    (0x007, 0x007),
    (0x00a, 0x00d),
    (0x010, 0x015),
    (0x01a, 0x01e),
    (0x080, 0x083),
    (0x08d, 0x091),
    (0x094, 0x0d3),
    (0x105, 0x108),
    (0x10b, 0x10d),
    (0x10f, 0x16e),
    (0x191, 0x1b1),
    (0x1b3, 0x1b4),
    (0x1b6, 0x1b6),
    (0x1b8, 0x1b8),
    (0x1c2, 0x1c5),
    (0x1e0, 0x1e7),
    (0x1ff, 0x200),
    (0x202, 0x207),
    (0x291, 0x292),
    (0x29b, 0x29b),
    (0x2ab, 0x2ab),
    (0x2af, 0x2af),
    (0x2ce, 0x2ce),
    (0x2d3, 0x2d3),
    (0x2d5, 0x2d5),
    (0x2de, 0x2e3),
    (0x2fa, 0x2fd),
    (0x313, 0x313),
    (0x318, 0x38f),
    (0x390, 0x397),
    (0x398, 0x3af),
    (0x3b0, 0x3b7),
    (0x3b8, 0x3bf),
];

/// User-config registers that may be other than 0: the ones above, and `0x25b` (`GE_CNTL`),
/// which is how primitives are grouped.
pub const USER_CONFIG_KNOWN: [(usize, usize); 3] = [(0x242, 0x243), (0x24a, 0x24a), (0x25b, 0x25b)];

/// Shader registers of the graphics stages that may be other than 0: what the two programs
/// above have, with 32 words of user data each. The compute stage's are from `SHADER_COMPUTE`.
pub const SHADER_KNOWN: [(usize, usize); 5] = [
    (0x006, 0x006),
    (0x008, 0x02b),
    (0x080, 0x080),
    (0x08a, 0x0ab),
    (0x0c8, 0x0c9),
];
pub const SHADER_COMPUTE: usize = 0x200;

/// `DB_SHADER_CONTROL` bits that make a pixel program run with no colour output, in either
/// reference (rps5e `render/mod.rs:857` has `0x741`, AnyPS5 `State.cpp:264` has `0x207c7`).
pub const PIXEL_RUNS: u32 = 0x0002_07c7;
/// `DB_SHADER_CONTROL`'s `Z_ORDER` (bits 4-5) and `KILL_ENABLE` (bit 6). With `Z_ORDER`'s low
/// bit set and no `KILL_ENABLE`, the DB tests and writes depth before the pixel program runs
/// (reference-matched: AnyPS5 `ShaderInputState.cpp:243-249`).
pub const Z_ORDER: u32 = 0x30;
pub const Z_ORDER_EARLY: u32 = 0x10;
pub const KILL_ENABLE: u32 = 0x40;
/// The `DB_SHADER_CONTROL` bits a draw's pixel program may run with.
pub const PIXEL_CONTROL: u32 = Z_ORDER | KILL_ENABLE | ALPHA_TO_MASK_DISABLE;
/// `ALPHA_TO_MASK_DISABLE` (bit 11): alpha to coverage is off for the draw. It makes nothing
/// run, and with alpha to coverage on (`0x2dc`, which no draw may set) it would only be moot.
/// GTA VI's `0x810` (p26diag). reference-matched: AnyPS5 `State.cpp:264` leaves it out of the
/// bits that make the program run.
pub const ALPHA_TO_MASK_DISABLE: u32 = 1 << 11;

/// A program's footer, in memory after its code (docs/waves/RDNA.md, "How the programs are
/// stored"), and the debug block between them.
pub const FOOTER_MAGIC: [u8; 8] = *b"barefoot";
pub const FOOTER_BYTES: usize = 48;
pub const FOOTER_HASH: usize = 8;
pub const FOOTER_CODE_BYTES: usize = 20;
/// The size of the constants between the code and the debug block.
pub const FOOTER_DATA_BYTES: usize = 24;
pub const DEBUG_MAGIC: [u8; 4] = *b"sl00";
pub const DEBUG_ALIGNMENT: usize = 16;
/// The most a program may span up to its footer.
pub const PROGRAM_LIMIT: usize = 0x2_0000;
/// The bytes of one T# in a bindless table (`shader::TableImageResource`).
pub const TABLE_ENTRY_BYTES: u64 = 32;
/// The bytes of one S# in a bindless table (`shader::TableSamplerResource`).
pub const SAMPLER_ENTRY_BYTES: u64 = 16;
/// The most T#s a table's first sight reads, to count those in use (32 MiB).
pub const TABLE_ENTRIES_COUNTED: u64 = 1 << 20;
