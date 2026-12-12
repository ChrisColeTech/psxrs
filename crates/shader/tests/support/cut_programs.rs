//! A program the lane path cuts at its last barrier (`passes/cut.rs`), bytes as `llvm-mc
//! -arch=amdgcn -mcpu=bonaire` encodes them. Shared by `shader`'s `dispatch_cut.rs` and `gpu`'s
//! device test `lane_cut.rs`.
//!
//! Each thread `t` of group `g` writes `g + t` to shared dword `t`; after `s_barrier` it reads
//! its neighbour's (`(t + 1) % 64`) into v4, writes that to dword `128 + t`, then writes `t`
//! over dword `t` (which a later phase may not read back as v4 found it: the second half reads
//! v4 from the snapshot of its phase's start); after the last `s_barrier` it reads dword
//! `128 + t` into v5 and stores `v4 + v5` at the dispatch's thread `64 g + t`.

use shader::ShaderBinary;

use super::lane_programs::binary;

/// Four user SGPRs (the output V#), the group's x number in s4, 256 dwords of shared memory.
pub const CUT_RESOURCES: u32 = 4 << 1 | 1 << 7 | 2 << 15;
pub const CUT_GROUP: [u32; 3] = [64, 1, 1];

pub const CUT_WORDS: [u32; 29] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0x4a04_0004, // v_add_i32 v2, vcc, s4, v0
    0xd834_0000, // ds_write_b32 v1, v2
    0x0000_0201,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xbf8a_0000, // s_barrier
    0x4a06_0284, // v_add_i32 v3, vcc, 4, v1
    0x3606_06ff, // v_and_b32 v3, 0xfc, v3
    0x0000_00fc,
    0xd8d8_0000, // ds_read_b32 v4, v3
    0x0400_0003,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xd834_0200, // ds_write_b32 v1, v4 offset:512
    0x0000_0401,
    0xd834_0000, // ds_write_b32 v1, v0
    0x0000_0001,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xbf8a_0000, // s_barrier
    0xd8d8_0200, // ds_read_b32 v5, v1 offset:512
    0x0500_0001,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x4a0c_0b04, // v_add_i32 v6, vcc, v4, v5
    0x7e0e_0204, // v_mov_b32 v7, s4
    0x340e_0e86, // v_lshlrev_b32 v7, 6, v7
    0x4a0e_0f00, // v_add_i32 v7, vcc, v0, v7
    0x340e_0e82, // v_lshlrev_b32 v7, 2, v7
    0xe070_1000, // buffer_store_dword v6, v7, s[0:3], 0 offen
    0x8000_0607,
    0xbf81_0000, // s_endpgm
];

/// The program with its output V# in `user`.
pub fn cut_program(user: Vec<u32>) -> ShaderBinary {
    binary(&CUT_WORDS, user, CUT_RESOURCES, CUT_GROUP)
}

/// What thread `t` of group `g` stores.
pub fn cut_expected(group: u32, thread: u32) -> u32 {
    2 * (group + (thread + 1) % 64)
}
