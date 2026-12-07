//! A compute program of one group of 1024 threads whose shared memory is each thread's own
//! between its barriers (`translate/thread_private.rs`), in the shape of GTA VI's
//! `shaders.rpf@dbbd3d1`: a loop whose trips differ from thread to thread (thread `t` takes
//! elements `t`, `t + 1024`, ... below the count in user word 4) writes three dwords an element
//! at `12 * element`, an `s_barrier`, and a second loop reads each element back and each thread
//! stores the sum of its elements' two dwords. `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize64`
//! assembled the words. Used by `shader gfx10_thread_private` and, on the device, `gpu
//! gfx10_thread_private`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

pub const GROUP: u32 = 1024;
/// Elements: not a multiple of the group, so the first threads take one trip more.
pub const COUNT: u32 = 2500;
/// Eight user words (the output buffer's V# in the first four, the count in word 4), group x
/// and LDS_SIZE 60 blocks: 30,720 bytes, the 12 * 2,500 the elements take.
pub const RESOURCES: u32 = 60 << 15 | 0x90;
/// The word that scales the first loop's thread number into a byte address (`12` as an inline
/// constant); the second loop's is `SECOND_SCALE`.
pub const FIRST_SCALE: usize = 4;
pub const SECOND_SCALE: usize = 23;
pub const TWELVE: u32 = 0x1604_028c;

pub const WORDS: [u32; 37] = [
    0x7e02_0300, // v_mov_b32 v1, v0
    0xbe8a_047e, // s_mov_b64 s[10:11], exec
    0x7da8_0204, // loop: v_cmpx_gt_u32 s4, v1
    0xbf88_000b, // s_cbranch_execz done
    TWELVE,      // v_mul_u32_u24 v2, 12, v1
    0x1608_0287, // v_mul_u32_u24 v4, 7, v1
    0x4a08_0881, // v_add_nc_u32 v4, 1, v4
    0x7e06_02c1, // v_mov_b32 v3, -1
    0x4a02_02ff, // v_add_nc_u32 v1, 0x400, v1
    0x0000_0400,
    0xd834_0000, // ds_write_b32 v2, v3
    0x0000_0302,
    0xd838_0100, // ds_write2_b32 v2, v4, v3 offset1:1
    0x0003_0402,
    0xbf82_fff3, // s_branch loop
    0xbefe_040a, // done: s_mov_b64 exec, s[10:11]
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xbf8a_0000, // s_barrier
    0x7e0a_0280, // v_mov_b32 v5, 0
    0x7e02_0300, // v_mov_b32 v1, v0
    0xbe8a_047e, // s_mov_b64 s[10:11], exec
    0x7da8_0204, // loop2: v_cmpx_gt_u32 s4, v1
    0xbf88_0009, // s_cbranch_execz done2
    TWELVE,      // v_mul_u32_u24 v2, 12, v1
    0x4a02_02ff, // v_add_nc_u32 v1, 0x400, v1
    0x0000_0400,
    0xd8dc_0100, // ds_read2_b32 v[6:7], v2 offset1:1
    0x0600_0002,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xd76d_0005, // v_add3_u32 v5, v5, v6, v7
    0x041e_0d05,
    0xbf82_fff5, // s_branch loop2
    0xbefe_040a, // done2: s_mov_b64 exec, s[10:11]
    0x3410_0082, // v_lshlrev_b32 v8, 2, v0
    0xe070_1000, // buffer_store_dword v5, v8, s[0:3], 0 offen
    0x8000_0508,
    0xbf81_0000, // s_endpgm
];

pub fn binary(words: &[u32]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.workgroup_size = [GROUP, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The program with the first loop's thread number scaled by `inline` bytes (`v_mul_u32_u24
/// v2, <inline constant 0 to 64>, v1`) instead of 12.
pub fn scaled(inline: u32) -> Vec<u32> {
    let mut words = WORDS.to_vec();
    words[FIRST_SCALE] = TWELVE & !0x1ff | (0x80 + inline);
    words
}

/// The user words of a dispatch: the V# is the dispatch check's to write.
pub fn user() -> [u32; 8] {
    [0, 0, 0, 0, COUNT, 0, 0, 0]
}

/// What thread `thread` stores: element `i` has `7 * i + 1` and `-1` in its first two dwords.
pub fn expected(thread: u32) -> u32 {
    let elements = (thread..COUNT).step_by(GROUP as usize);
    elements.fold(0, |sum, element| sum.wrapping_add(7 * element))
}
