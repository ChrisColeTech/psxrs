//! A compute program in the shape of the rest of GTA VI's `shaders.rpf@dbbd3d1`, after the
//! uneven loop of `thread_program.rs` (whose first 18 words it repeats): behind two `v_cmpx`
//! skips (threads below the count in user word 6), a divide-by-constant idiom whose result
//! `v_readfirstlane_b32` takes (user word 5 is the divisor, 4: `1073741696`), then a loop of
//! three turns, counted in a scalar, with a group barrier in it and the same skips in its
//! body. Each thread stores `4 * (7 * thread + 1) + 1073741696` below the count, else 0.
//! `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize64` assembled the words. Used by `shader
//! gfx10_thread_private` and, on the device, `gpu gfx10_thread_private`.

use super::thread_program::COUNT;

/// Threads that take part after the first loop.
pub const LIMIT: u32 = 700;
pub const DIVISOR: u32 = 4;
/// `v_cvt_u32_f32(0x4f7ffffe * (1 / 4))`.
pub const QUOTIENT: u32 = 1_073_741_696;
/// The `v_readfirstlane_b32` word's place, and the `s_cbranch_execz` words that jump past it.
const READ: usize = 33;
const SKIPS: [(usize, u32); 2] = [(21, 0x0d), (27, 0x07)];

pub const WORDS: [u32; 58] = [
    0x7e02_0300,
    0xbe8a_047e,
    0x7da8_0204,
    0xbf88_000b,
    0x1604_028c,
    0x1608_0287,
    0x4a08_0881,
    0x7e06_02c1,
    0x4a02_02ff,
    0x0000_0400,
    0xd834_0000,
    0x0000_0302,
    0xd838_0100,
    0x0003_0402,
    0xbf82_fff3,
    0xbefe_040a,
    0xbf8c_c07f,
    0xbf8a_0000, // s_barrier
    0x7e0a_0280, // v_mov_b32 v5, 0
    0xbe8c_047e, // s_mov_b64 s[12:13], exec
    0x7da8_0006, // v_cmpx_gt_u32 s6, v0
    0xbf88_000d, // s_cbranch_execz
    0x1602_008c, // v_mul_u32_u24 v1, 12, v0
    0xd8d8_0000,
    0x0200_0001, // ds_read_b32 v2, v1
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x7daa_04c1, // v_cmpx_ne_u32 -1, v2
    0xbf88_0007, // s_cbranch_execz
    0x7e06_0c05, // v_cvt_f32_u32 v3, s5
    0x7e06_5703, // v_rcp_iflag_f32 v3, v3
    0x1006_06ff,
    0x4f7f_fffe, // v_mul_f32 v3, 0x4f7ffffe, v3
    0x7e06_0f03, // v_cvt_u32_f32 v3, v3
    0x7e1c_0503, // v_readfirstlane_b32 s14, v3
    0x4a0a_040e, // v_add_nc_u32 v5, s14, v2
    0xbefe_040c, // s_mov_b64 exec, s[12:13]
    0xbf8c_c07f,
    0xbf8a_0000, // s_barrier
    0xbe98_0383, // s_mov_b32 s24, 3
    0x7da8_0006, // loop2: v_cmpx_gt_u32 s6, v0
    0xbf88_0007, // s_cbranch_execz
    0x1602_008c, // v_mul_u32_u24 v1, 12, v0
    0xd8d8_0000,
    0x0200_0001, // ds_read_b32 v2, v1
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x7daa_04c1, // v_cmpx_ne_u32 -1, v2
    0xbf88_0001, // s_cbranch_execz
    0x4a0a_0505, // v_add_nc_u32 v5, v5, v2
    0xbefe_040c, // s_mov_b64 exec, s[12:13]
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xbf8a_0000, // s_barrier
    0x8118_c118, // s_add_i32 s24, s24, -1
    0xbf07_8018, // s_cmp_lg_u32 s24, 0
    0xbf85_fff1, // s_cbranch_scc1 loop2
    0x3410_0082, // v_lshlrev_b32 v8, 2, v0
    0xe070_1000,
    0x8000_0508, // buffer_store_dword v5, v8, s[0:3], 0 offen
    0xbf81_0000, // s_endpgm
];

/// The program with `s_mov_b64 exec, -1` in front of the `v_readfirstlane_b32`: the lanes it
/// turns on again never ran the write, so the read may give another lane's old value.
pub fn widened() -> Vec<u32> {
    let mut words = WORDS.to_vec();
    words.insert(READ, 0xbefe_04c1);
    for (place, jump) in SKIPS {
        words[place] = 0xbf88_0000 | (jump + 1);
    }
    words
}

pub fn user() -> [u32; 8] {
    [0, 0, 0, 0, COUNT, DIVISOR, LIMIT, 0]
}

/// What thread `thread` stores.
pub fn expected(thread: u32) -> u32 {
    match thread < LIMIT {
        true => (7 * thread + 1).wrapping_mul(4).wrapping_add(QUOTIENT),
        false => 0,
    }
}
