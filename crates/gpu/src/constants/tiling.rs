//! The base console's tile modes and memory configuration.
//! reference-matched: shadPS4Plus `video_core/amdgpu/tiling.h:80-109` (the mode numbers),
//! `tiling.cpp:107-140` (8 pipes, 32x32_16x16), `:259-361` (bank heights, bank counts and macro
//! tile aspects by macro mode).

pub const DEPTH_2D_64: u32 = 0;
pub const DEPTH_2D_1K: u32 = 4;
pub const DEPTH_1D: u32 = 5;
pub const LINEAR_ALIGNED: u32 = 8;
pub const DISPLAY_1D: u32 = 9;
pub const DISPLAY_2D: u32 = 10;
pub const THIN_1D: u32 = 13;
pub const THIN_2D: u32 = 14;
pub const THICK_1D: u32 = 19;
pub const LINEAR_GENERAL: u32 = 31;
/// A PS5 texture's tile mode is this plus its gfx10 swizzle mode: no PS4 T# has a mode past
/// 31 (five bits).
pub const GFX10_SWIZZLES: u32 = 32;
/// The gfx10 swizzle mode 0: linear rows, every level and slice (`model/tiling/rows.rs`).
pub const GFX10_LINEAR: u32 = 0;
/// The gfx10 depth and render swizzle modes (64 KiB, with an XOR), whose volumes are laid out
/// as arrays of thin slices, not thick blocks (AnyPS5 `TextureTiling.cpp:724`).
pub const GFX10_THIN_VOLUMES: [u32; 2] = [24, 27];
/// A linear row is padded to this many bytes.
pub const ROW_BYTES: u32 = 256;

/// A micro tile is 8 x 8 elements (and four slices deep when it is thick).
pub const MICRO_TILE: u32 = 8;
pub const THICK_SLICES: u32 = 4;
pub const PIPES: u32 = 8;
/// The log2 of the bytes one pipe holds before the next pipe's.
pub const PIPE_INTERLEAVE_BITS: u32 = 8;
pub const PIPE_BITS: u32 = 3;
/// A micro-tiled or linear slice is a whole number of these.
pub const SLICE_ALIGNMENT: u64 = 256;
/// A macro tile's element data splits at most at a DRAM row.
pub const DRAM_ROW: u32 = 1024;

/// Bank height, banks and macro tile aspect by macro tile mode (log2 of the bytes of one
/// tile's split over 64).
pub const MACRO_MODES: [(u32, u32, u32); 5] =
    [(4, 16, 4), (2, 16, 2), (1, 16, 2), (1, 16, 2), (1, 8, 1)];

/// The PS5's thin mip tails (`model/tiling/mips.rs`): each level's element place (x, y, x,
/// y...) in a 4 KiB tail block, by element size (1 to 16 bytes), from the first level in the
/// tail on. A 64 KiB block's tail has four larger places first (`TAIL_64K_FIRST`), then these.
/// A thick tail slot's place is counted in units of `THICK_TAIL_UNIT` elements.
/// reference-matched: rps5e `ps5gpu/src/tiling_layout.rs:125-142,262`.
pub const TAIL_4K: [[u32; 16]; 5] = [
    [32, 0, 16, 32, 0, 48, 0, 32, 16, 16, 16, 0, 0, 16, 0, 0],
    [32, 0, 16, 16, 0, 24, 0, 16, 16, 8, 16, 0, 0, 8, 0, 0],
    [16, 0, 8, 16, 0, 24, 0, 16, 8, 8, 8, 0, 0, 8, 0, 0],
    [16, 0, 8, 8, 0, 12, 0, 8, 8, 4, 8, 0, 0, 4, 0, 0],
    [8, 0, 4, 8, 0, 12, 0, 8, 4, 4, 4, 0, 0, 4, 0, 0],
];
pub const TAIL_64K_FIRST: [[u32; 8]; 5] = [
    [128, 0, 0, 128, 64, 0, 0, 64],
    [128, 0, 0, 64, 64, 0, 0, 32],
    [64, 0, 0, 64, 32, 0, 0, 32],
    [64, 0, 0, 32, 32, 0, 0, 16],
    [32, 0, 0, 32, 16, 0, 0, 16],
];
pub const THICK_TAIL_UNIT: [[u32; 2]; 5] = [[8, 4], [4, 4], [4, 4], [4, 2], [2, 2]];

/// T# image types.
pub const IMAGE_1D: u32 = 8;
pub const IMAGE_2D: u32 = 9;
pub const IMAGE_3D: u32 = 10;
pub const IMAGE_CUBE: u32 = 11;
pub const IMAGE_1D_ARRAY: u32 = 12;
pub const IMAGE_2D_ARRAY: u32 = 13;
/// A multisampled 2D image, and a multisampled 2D array (no shader in this renderer reads one).
pub const IMAGE_2D_MSAA: u32 = 14;
pub const IMAGE_2D_MSAA_ARRAY: u32 = 15;
pub const CUBE_FACES: u32 = 6;
