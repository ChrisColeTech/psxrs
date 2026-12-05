//! A gfx10 dispatch's registers in the shader bank (index from 0x2c00) and its initiator's
//! bits. reference-matched: AMD's gfx10 register headers as rps5e `ps5gpu/src/render` and
//! AnyPS5 use them; the program's own objects store the same indices (docs/waves/RDNA.md).

pub const START: usize = 0x204;
pub const GROUP_SIZE: usize = 0x207;
pub const PROGRAM_LOW: usize = 0x20c;
pub const PROGRAM_HIGH: usize = 0x20d;
pub const RESOURCES: usize = 0x212;
pub const RESOURCES_2: usize = 0x213;
/// The program checksum register; its last value is the footer's hash.
pub const CHECKSUM: usize = 0x22a;
pub const USER_DATA: usize = 0x240;
/// `COMPUTE_PGM_LO` holds the address shifted by 8; `HI` its top byte.
pub const PROGRAM_SHIFT: u32 = 8;
pub const PROGRAM_HIGH_MASK: u32 = 0xff;

/// `DISPATCH_INITIATOR`: the size is in threads, not groups.
pub const USE_THREAD_DIMENSIONS: u32 = 1 << 5;
/// The first group is 0 on every axis, whatever `COMPUTE_START` holds.
pub const FORCE_START_AT_000: u32 = 1 << 3;
/// The waves are 32 lanes.
pub const WAVE32: u32 = 1 << 15;

/// The most bytes of guest memory one binding of a dispatch copies to the device and back.
pub const BINDING_LIMIT: u64 = 64 << 20;
