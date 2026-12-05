//! The gfx10 (PS5) command stream: its opcodes, the subtypes of `NOP`, and register offsets
//! inside each bank.
//! reference-matched: rps5e `ps5hle/agc/pm4/mod.rs:62-160`, `ps5gpu/src/render/regs.rs`,
//! `regfile.rs`; AnyPS5 `Execution/include/Pm4Opcodes.hpp`, `Execution/src/Pm4.cpp`.

pub const NOP: u32 = 0x10;
pub const SET_BASE: u32 = 0x11;
pub const CLEAR_STATE: u32 = 0x12;
pub const INDEX_BUFFER_SIZE: u32 = 0x13;
pub const DISPATCH_DIRECT: u32 = 0x15;
pub const DISPATCH_INDIRECT: u32 = 0x16;
pub const COND_EXEC: u32 = 0x22;
pub const DRAW_INDIRECT: u32 = 0x24;
pub const DRAW_INDEX_INDIRECT: u32 = 0x25;
pub const DRAW_INDEX_2: u32 = 0x27;
pub const INDEX_BASE: u32 = 0x26;
pub const DRAW_INDEX_AUTO: u32 = 0x2d;
pub const NUM_INSTANCES: u32 = 0x2f;
pub const DRAW_INDEX_OFFSET: u32 = 0x35;
pub const WRITE_DATA: u32 = 0x37;
pub const WAIT: u32 = 0x3c;
pub const INDIRECT_BUFFER: u32 = 0x3f;
pub const PFP_SYNC_ME: u32 = 0x42;
pub const EVENT_WRITE: u32 = 0x46;
pub const RELEASE: u32 = 0x49;
pub const DMA_DATA: u32 = 0x50;
pub const ACQUIRE: u32 = 0x58;
pub const REWIND: u32 = 0x59;
pub const SHADER_TABLE: u32 = 0x63;
pub const USER_CONFIG_TABLE: u32 = 0x64;
pub const SET_CONTEXT: u32 = 0x69;
pub const SET_SHADER: u32 = 0x76;
pub const SET_USER_CONFIG: u32 = 0x79;
pub const SET_USER_CONFIG_INDEX: u32 = 0x7a;
pub const WAIT_WIDE: u32 = 0x93;
pub const CONTEXT_TABLE: u32 = 0x9f;

/// `EVENT_WRITE` cache flushes with event index 0, by their `VGT_EVENT_TYPE` (AMD's register
/// headers, as Mesa's `sid.h` has them): `CACHE_FLUSH` 0x06, `CACHE_FLUSH_AND_INV_EVENT`
/// 0x16, `DB_CACHE_FLUSH_AND_INV` 0x2a, `FLUSH_AND_INV_DB_META` 0x2c,
/// `FLUSH_AND_INV_CB_META` 0x2e, `FLUSH_AND_INV_CB_PIXEL_DATA` 0x31. No recorded draw reads
/// guest memory, and targets are delivered at releases, waits and flips, so each is a point
/// of order only.
pub const CACHE_FLUSH_EVENTS: [u32; 6] = [0x06, 0x16, 0x2a, 0x2c, 0x2e, 0x31];

/// `NOP` subtypes, in header bits 2-7.
pub const PLAIN: u32 = 0x00;
pub const WAIT_SAFE: u32 = 0x06;
pub const FLIP: u32 = 0x17;
pub const CONTEXT_STATE: u32 = 0x1a;
/// A plain `NOP` whose first word has this in its high half is a marker, not padding.
pub const MARKER: u32 = 0x6875_0000;

/// A table packet's third word when the table holds (register, value) pairs.
pub const PAIRS: u32 = 0x8000_0000;
/// The bits of a register number in a table that choose how the hardware writes it.
pub const SELECTOR: u32 = 0x7000_0000;
/// The only indexed user-config write taken: the index type, with index 2.
pub const INDEX_TYPE_WRITE: u32 = 0x2000_0243;
/// The register the library's wait notes are written to, and the notes' values.
pub const NOTE: u32 = 0x342;
pub const NOTE_BEGIN: [u32; 2] = [0xc801_0000, 0xc802_0000];
pub const NOTE_END: u32 = 0xc800_0000;
/// The low byte of a note's header.
pub const NOTE_FLAG: u32 = 4;

pub const CONTEXT_COUNT: usize = 0x400;
pub const SHADER_COUNT: usize = 0x300;
pub const USER_CONFIG_COUNT: usize = 0x4000;

/// Context registers a clear leaves at values the references do not agree on. rps5e sets
/// `0x001` and the four clip rectangles' corners, and AnyPS5 sets `0x1b6` and `0x282`; the
/// other reference has 0. Until one is written, its value is unknown here.
pub const UNSETTLED: [usize; 7] = [0x001, 0x085, 0x087, 0x089, 0x08b, 0x1b6, 0x282];

/// The buffers a run may be inside at once: the submitted one and the calls from it.
/// reference-matched: rps5e `agc/pm4/interp.rs:40` (`MAX_DEPTH`).
pub const CALL_DEPTH: usize = 16;

/// The PS5's GPU reference clock, which an end-of-pipe release can write (data kinds 3 and 4)
/// and a shader's `s_memrealtime` reads. reference-matched: rps5e `ps5gpu/clock.rs`
/// (`REFERENCE_HZ`, 10 ns ticks).
pub const REFERENCE_CLOCK_HZ: u64 = 100_000_000;

/// How long a wait may stay unmet before the run stops by name.
pub const WAIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);
