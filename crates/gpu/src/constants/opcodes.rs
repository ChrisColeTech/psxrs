//! The type-3 opcodes the executor acts on (the names of all of them are in
//! `data/pm4_opcodes.tsv`).

pub const NOP: u8 = 0x10;
pub const SET_BASE: u8 = 0x11;
pub const CLEAR_STATE: u8 = 0x12;
pub const INDEX_BUFFER_SIZE: u8 = 0x13;
pub const DISPATCH_DIRECT: u8 = 0x15;
/// The register writes (`formats::pm4::register_write`).
pub const SET_CONFIG_REGISTER: u8 = 0x68;
pub const SET_CONTEXT_REGISTER: u8 = 0x69;
pub const SET_SHADER_REGISTER: u8 = 0x76;
pub const SET_USER_CONFIG_REGISTER: u8 = 0x79;
pub const DISPATCH_INDIRECT: u8 = 0x16;
pub const DRAW_INDIRECT: u8 = 0x24;
pub const DRAW_INDEX_INDIRECT: u8 = 0x25;
pub const INDEX_BASE: u8 = 0x26;
pub const DRAW_INDEX_2: u8 = 0x27;
pub const CONTEXT_CONTROL: u8 = 0x28;
pub const INDEX_TYPE: u8 = 0x2a;
pub const DRAW_INDEX_AUTO: u8 = 0x2d;
pub const NUM_INSTANCES: u8 = 0x2f;
pub const DRAW_INDEX_OFFSET_2: u8 = 0x35;
pub const WRITE_DATA: u8 = 0x37;
pub const WAIT_REGISTER_OR_MEMORY: u8 = 0x3c;
pub const INDIRECT_BUFFER: u8 = 0x3f;
pub const INDIRECT_BUFFER_CONSTANT: u8 = 0x33;
pub const PFP_SYNC_ME: u8 = 0x42;
pub const EVENT_WRITE: u8 = 0x46;
pub const EVENT_WRITE_END_OF_PIPE: u8 = 0x47;
pub const EVENT_WRITE_END_OF_SHADER: u8 = 0x48;
pub const RELEASE_MEMORY: u8 = 0x49;
pub const DMA_DATA: u8 = 0x50;
pub const ACQUIRE_MEMORY: u8 = 0x58;
pub const LOAD_CONSTANT_RAM: u8 = 0x80;
pub const WRITE_CONSTANT_RAM: u8 = 0x81;
pub const DUMP_CONSTANT_RAM: u8 = 0x83;
pub const INCREMENT_CONSTANT_COUNTER: u8 = 0x84;
pub const INCREMENT_DRAW_COUNTER: u8 = 0x85;
pub const WAIT_ON_CONSTANT_COUNTER: u8 = 0x86;
pub const WAIT_ON_DRAW_COUNTER_DIFFERENCE: u8 = 0x88;

/// The graphics queue's constant RAM (reference-matched: shadPS4Plus `liverpool.cpp:52`,
/// AnyPS5 `QueueState.hpp:291`, rps5e `interp.rs:39`; Southern Islands' had 32 KB).
pub const CONSTANT_RAM_BYTES: usize = 48 << 10;

/// The base console's GPU core clock, which an end-of-pipe fence can sample as a cycle count
/// (reference-matched: shadPS4Plus `gnmdriver.cpp:913-917`, `pm4_cmds.h:346-354, 485-487`).
pub const GPU_CORE_CLOCK_HZ: u128 = 800_000_000;
/// The GraphicsCore event an end-of-pipe interrupt raises.
pub const END_OF_PIPE_EVENT: u64 = 0x40;
/// `IT_EVENT_WRITE`'s pixel-pipe statistics events with the zpass-done index (occlusion
/// queries): control and reset leave memory alone; a dump writes the counters. The base console
/// has 8 render backends, each a begin and end pair of 64-bit counts; a written count has its
/// valid bit, and each dump adds the step (reference-matched: shadPS4 `liverpool.cpp:70,
/// 715-724`, `pm4_cmds.h:406-413`).
pub const PIXEL_PIPE_STAT_CONTROL: u32 = 56;
pub const PIXEL_PIPE_STAT_DUMP: u32 = 57;
pub const PIXEL_PIPE_STAT_RESET: u32 = 58;
pub const OCCLUSION_PAIRS: u64 = 8;
pub const OCCLUSION_VALID: u64 = 1 << 63;
pub const OCCLUSION_STEP: u64 = 0x2ff_ffff;
/// How long a wait packet may stay unsatisfied before the run stops by name.
pub const WAIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);
