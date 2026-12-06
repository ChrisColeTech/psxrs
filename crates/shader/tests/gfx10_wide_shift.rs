//! The 64-bit shifts (`translate/gfx10/wide_shift.rs`) against the interpreter, both words of
//! the result, by amounts from the user data and by inline amounts on both sides of 32, of a
//! register pair, an inline integer and a mask GTA VI makes with `s_bfm_b64`. `llvm-mc
//! -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::agree;

/// v10, v11 = s0, s1 (the value); v12 = s2 (the amount).
const FILL: [u32; 3] = [0x7e14_0200, 0x7e16_0201, 0x7e18_0202];
/// v_lshrrev_b64, v_lshlrev_b64, v_ashrrev_i64 v[0:1]: their first words.
const SHIFTS: [u32; 3] = [0xd700_0000, 0xd6ff_0000, 0xd701_0000];
/// The second word: the amount in v12, the value in v[10:11].
const BY_REGISTER: u32 = 0x0202_150c;
/// The second word with an inline amount (`128 + n`) and the value in v[10:11].
const BY_INLINE: u32 = 0x0202_1400;
/// v_mov_b32 v0, v1: the high word exported in place of the low one.
const HIGH: u32 = 0x7e00_0301;

fn both_words(words: &[u32]) {
    for exported in [words, &[words, &[HIGH]].concat()] {
        let program = agree(&[&FILL[..], exported].concat());
        if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
            panic!("spirv-val: {message}");
        }
    }
}

#[test]
fn every_shift_by_a_drawn_amount() {
    for shift in SHIFTS {
        both_words(&[shift, BY_REGISTER]);
    }
}

#[test]
fn every_shift_by_amounts_around_32() {
    for shift in SHIFTS {
        for amount in [0, 1, 31, 32, 33, 63] {
            both_words(&[shift, BY_INLINE | (128 + amount)]);
        }
    }
}

#[test]
fn an_inline_value_and_a_mask_made_by_s_bfm_b64() {
    // v_lshrrev_b64 v[0:1], v12, -2: the value sign-extended.
    both_words(&[SHIFTS[0], 0x0201_850c]);
    // s_bfm_b64 vcc, 63, 0; v_lshrrev_b64 v[0:1], v12, vcc.
    both_words(&[0x92ea_80bf, SHIFTS[0], 0x0200_d50c]);
}
