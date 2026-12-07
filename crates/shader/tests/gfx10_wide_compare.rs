//! The 64-bit integer compares (`v_cmp_{lt,eq,le,gt,ne,ge}_{u64,i64}` and `v_cmpx_*`, GTA VI's
//! compute and pixel programs), as the translation against the interpreter (one lane on, many
//! worlds): pairs equal, apart in the low word, in the high word, in the high word's sign, and
//! unrelated. The interpreter compares the two 64-bit numbers itself. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::agree;

/// v_mov_b32 v10, v0; v11, v1: the first pair is the world's own (v0, v1).
const FIRST: [u32; 2] = [0x7e14_0300, 0x7e16_0301];
/// The second pair, v[12:13], from the first.
const SECONDS: [&[u32]; 5] = [
    // the same: v12 = v0, v13 = v1
    &[0x7e18_0300, 0x7e1a_0301],
    // the low word one more: v_add_nc_u32 v12, 1, v0; v_mov_b32 v13, v1
    &[0x4a18_0081, 0x7e1a_0301],
    // the high word one more: v_mov_b32 v12, v0; v_add_nc_u32 v13, 1, v1
    &[0x7e18_0300, 0x4a1a_0281],
    // the high word's sign flipped: v_mov_b32 v12, v0; v_xor_b32 v13, 0x80000000, v1
    &[0x7e18_0300, 0x3a1a_02ff, 0x8000_0000],
    // swapped: v_mov_b32 v12, v1; v_mov_b32 v13, v0
    &[0x7e18_0301, 0x7e1a_0300],
];
/// v_mov_b32 v14, 1.0; v_mov_b32 v15, 0; v_cndmask_b32 v0, v15, v14, vcc
const SELECT: [u32; 3] = [0x7e1c_02f2, 0x7e1e_0280, 0x0200_1d0f];
/// v_mov_b32 v14, 1.0; v_mov_b32 v0, v14, after a `v_cmpx_*` (a lane it turns off exports
/// nothing)
const KEEP: [u32; 2] = [0x7e1c_02f2, 0x7e00_030e];

/// A VOPC word of `opcode` over v[10:11] and v[12:13].
fn compare(opcode: u32) -> u32 {
    0x7c00_0000 | opcode << 17 | 12 << 9 | 0x100 | 10
}

#[test]
fn every_wide_compare_gives_what_the_interpreter_gives() {
    // The signed and unsigned numbers' groups, and each one's `v_cmpx_*` group.
    for (compares, executes) in [(0xa0, 0xb0), (0xe0, 0xf0)] {
        // lt, eq, le, gt, ne, ge
        for outcome in 1..=6 {
            for second in SECONDS {
                let words = [&FIRST[..], second, &[compare(compares + outcome)], &SELECT].concat();
                agree(&words);
                let words = [&FIRST[..], second, &[compare(executes + outcome)], &KEEP].concat();
                agree(&words);
                // The VOP3 forms: the mask goes to VCC (0x6a), or to EXEC (0x7e).
                let long =
                    |opcode: u32, sdst: u32| [0xd400_0000 | opcode << 16 | sdst, 0x0202_190a];
                let words = [&FIRST[..], second, &long(compares + outcome, 0x6a), &SELECT];
                agree(&words.concat());
                let words = [&FIRST[..], second, &long(executes + outcome, 0x7e), &KEEP];
                agree(&words.concat());
            }
        }
    }
}
