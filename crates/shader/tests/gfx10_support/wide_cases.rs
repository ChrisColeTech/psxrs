//! The 64-bit shifts in `operations.rs`'s form: v[0:1] shifted by v2, the low word of the
//! result in v3, or the high word moved there. `llvm-mc -mcpu=gfx1013` assembled the words.
//! `gfx10_scalar_operations` runs them against the interpreter and `gpu gfx10_arithmetic` on
//! the device.

use super::operations::Case;

/// The second word of each: the amount in v2, the value in v[0:1].
const SOURCES: u32 = 0x0202_0102;
/// v_mov_b32 v3, v5: the high word of a result in v[4:5].
const HIGH: u32 = 0x7e06_0305;

const fn v(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: false,
    }
}

pub const WIDE: [Case; 6] = [
    v("v_lshrrev_b64", &[0xd700_0003, SOURCES]),
    v("v_lshrrev_b64 high", &[0xd700_0004, SOURCES, HIGH]),
    v("v_lshlrev_b64", &[0xd6ff_0003, SOURCES]),
    v("v_lshlrev_b64 high", &[0xd6ff_0004, SOURCES, HIGH]),
    v("v_ashrrev_i64", &[0xd701_0003, SOURCES]),
    v("v_ashrrev_i64 high", &[0xd701_0004, SOURCES, HIGH]),
];
