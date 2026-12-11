pub mod agc;
mod encoding;
pub mod gfx10;
pub mod guest_map;
pub mod wave;

pub use encoding::*;

/// Generated from `data/gfx10_opcodes.tsv` by `build.rs`.
pub mod gfx10_opcodes {
    use super::gfx10::MASK_WIDTH;
    use crate::model::gfx10::Operation;

    include!(concat!(env!("OUT_DIR"), "/gfx10_opcodes.rs"));
}

/// Generated from `data/gfx7_opcodes.tsv` by `build.rs`.
pub mod opcodes {
    include!(concat!(env!("OUT_DIR"), "/opcodes.rs"));
}

/// The record a PS4 shader binary carries after its code: "OrbShdr", a version byte, a packed
/// type/length word, four usage bytes, a 64-bit hash and a CRC.
pub const BINARY_INFO_SIGNATURE: &[u8] = b"OrbShdr";
pub const BINARY_INFO_BYTES: usize = 28;
/// `s_mov_b32 vcc_hi, <literal>`: the first instruction of a program; its literal locates the
/// binary-info record.
pub const PROGRAM_PROLOGUE_TOKEN: u32 = 0xbeeb_03ff;
/// How far before a record its program may start.
pub const PROGRAM_SEARCH_BYTES: usize = 0x2_0000;

pub const DWORD_BYTES: usize = 4;
pub const BUFFER_DESCRIPTOR_DWORDS: usize = 4;
/// A buffer V#'s base address is 40 bits on gfx7, its high word then 8 bits (`ADDRESS_HIGH_MASK`
/// is gfx10's 48-bit 16). reference-matched: shadPS4 `video_core/amdgpu/resource.h:18`
/// (`u64 base_address : 40`).
pub const GFX7_ADDRESS_HIGH_MASK: u32 = 0xff;
pub const SLICE_WORKGROUP_SIZE: [u32; 3] = [64, 1, 1];
pub const SLICE_WAVE_SIZE: u32 = 64;
/// gfx10's other wave size: a lane mask is one register.
pub const WAVE32_LANES: u32 = 32;
/// gfx10's usual wave size.
pub const WAVE64_LANES: u32 = 64;
pub const STORAGE_DESCRIPTOR_SET: u32 = 0;
pub const SPIRV_MAJOR: u8 = 1;
pub const SPIRV_MINOR: u8 = 3;
/// Device addresses in a SPIR-V 1.3 module (`ValueKind::GuestWord`).
pub const PHYSICAL_STORAGE_EXTENSION: &str = "SPV_KHR_physical_storage_buffer";

pub const ERROR_WAVE_SIZE: &str =
    "a compute shader has waves of 64 lanes, or of 32 on gfx10 (a vertex program 64 only)";
/// A vote over the subgroup in a pixel or vertex program that reads other lanes
/// (`backend/spirv/lanes.rs`).
pub const GRAPHICS_VOTE: &str = "a vote over the subgroup, in a pixel or vertex program that \
                                 reads other lanes: the vote takes the subgroup for the wave";
pub const ERROR_UNCHECKED_STORE: &str =
    "the program stores to memory, so it needs a check of each dispatch (compile_dispatch)";
pub const ERROR_NOT_COMPUTE: &str = "only a compute program can be dispatched";
pub const ERROR_BUFFER_FORM: &str = "a formatted access or addr64 has no bounds rule in a dispatch";
/// `COMPUTE_PGM_RSRC2`: TGID_X_EN (bit 7; y and z follow) and TIDIG_COMP_CNT (bits 11-12).
/// With USER_SGPR (bits 1-5) they are all that an entry state may use.
pub const COMPUTE_GROUP_ID_SHIFT: u32 = 7;
pub const COMPUTE_THREAD_IDS_SHIFT: u32 = 11;
pub const COMPUTE_THREAD_IDS_MASK: u32 = 3;
pub const COMPUTE_ENTRY_BITS: u32 = 0x1bbe;
/// LDS_SIZE (bits 15-23): the group's shared memory, in blocks of 128 dwords on gfx10
/// (reference-matched: rps5e `ref_device.rs:62`, "the 128-dword allocation granule").
pub const COMPUTE_SHARED_SHIFT: u32 = 15;
pub const COMPUTE_SHARED_MASK: u32 = 0x1ff;
pub const SHARED_BLOCK_DWORDS: u32 = 128;
/// A gfx7 draw's per-invocation LDS array: the console's own 64 KiB of data share, the most a
/// wave may reach (`translate/draw_shared.rs::draw_array`). Past it an access is refused by
/// name rather than given a private array too large to keep.
pub const WAVE_SHARED_DWORDS: u32 = 16 * 1024;
/// A gfx7 group's limit, 1,024 threads (the ISA's group size; the per-wave 64-lane split
/// multiplies waves, it does not cap the group). Both drivers here report
/// `maxComputeWorkGroupInvocations` 1,024; a dispatch still checks the device's own limits.
pub const GROUP_SIZE_LIMIT: [u32; 3] = [1024, 1024, 1024];
pub const GROUP_INVOCATIONS_LIMIT: u32 = 1024;
/// gfx10's own group limit, 1,024 threads (`COMPUTE_NUM_THREAD` and the ISA's group size).
/// A gfx10 module may declare up to this; a dispatch checks the device's own limits.
pub const GFX10_GROUP_SIZE_LIMIT: [u32; 3] = [1024, 1024, 1024];
pub const GFX10_GROUP_INVOCATIONS_LIMIT: u32 = 1024;
pub const FIELD_COMPUTE_RESOURCES: &str = "COMPUTE_PGM_RSRC2";
pub const FIELD_GROUP_SIZE: &str = "COMPUTE_NUM_THREAD";
pub const FIELD_ORDER: &str = "memory order";
pub const ENTRY_POINT: &str = "main";

pub const FIELD_INSTRUCTION: &str = "instruction";
pub const FIELD_CLASS: &str = "instruction class";
pub const FIELD_LITERAL: &str = "literal constant";
pub const FIELD_PADDING: &str = "padding";
pub const FIELD_OPERAND: &str = "operand";
pub const FIELD_REGISTER: &str = "register";
pub const FIELD_OPCODE: &str = "opcode";
pub const FIELD_MODIFIERS: &str = "modifiers";
pub const FIELD_RESOURCE: &str = "resource descriptor";
pub const FIELD_EXPORT: &str = "export target";
pub const FIELD_FLAGS: &str = "flags";
pub const FIELD_INTERPOLATION: &str = "interpolation";
pub const FIELD_BRANCH: &str = "branch";
pub const FIELD_FETCH: &str = "fetch shader";
pub const FIELD_FORMAT: &str = "format";
pub const FIELD_PATTERN: &str = "swizzle pattern";
pub const QUAD_DOUBT: &str = "which whole-quad mode may have changed in a lane that was off";
pub const QUAD_DOUBT_LOOP: &str =
    "a loop leaves lanes or registers that whole-quad mode may have changed";
pub const QUAD_LANE_UNUSED: &str =
    "a ds_swizzle_b32 result is used outside a difference of two quad lanes; not emitted";
pub const WAVE_QUADS_USED: &str = "s_quadmask of a lane mask is used: which of the wave's \
    quads a lane is in is the hardware's packing, which no invocation knows";

/// How many times a loop body is translated while the set of registers it changes still
/// grows. Two passes settle an ordinary loop.
pub const LOOP_PASS_LIMIT: usize = 8;
pub const LOOP_IRREDUCIBLE: &str =
    "a backward branch to code that does not dominate it (an irreducible loop) is not translated";
pub const LOOP_OVERLAPS: &str =
    "a backward branch into the middle of another loop (overlapping loops) is not translated";
pub const LOOP_SIDE_ENTRY: &str =
    "a branch into the middle of a loop (a second entry) is not translated";
pub const LOOP_UNSETTLED: &str = "the registers this loop changes did not settle";
pub const LOOP_MANY_EXITS: &str = "a loop with more than one way out that the group must turn \
     together (some thread goes on turning after it is done) has no rule";
