//! The 16-bit integer operations (GTA VI's `v_add_nc_u16`, `v_sub_nc_i16`, `v_mul_lo_u16`,
//! `v_lshrrev_b16`, `v_cmp_*_u16` and `v_cmpx_*_i16` among them) as the translation against
//! the interpreter (one lane on, many worlds): every `op_sel` half of the sources and of the
//! destination, the other half kept, and the SDWA word selects of the compares. The sources
//! are the halves of the world's own words, so both signs and every range occur. The numbers
//! of the opcodes and their encodings are `llvm-mc -mcpu=gfx1013`'s.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::agree;

/// v_mov_b32 v10, v0; v11, v1; v12, v1: the sources and the destination's first word.
const SETUP: [u32; 3] = [0x7e14_0300, 0x7e16_0301, 0x7e18_0301];
/// v_mov_b32 v0, v12
const EXPORT: [u32; 1] = [0x7e00_030c];
/// v_mov_b32 v14, 1.0; v_mov_b32 v15, 0; v_cndmask_b32 v0, v15, v14, vcc
const SELECT: [u32; 3] = [0x7e1c_02f2, 0x7e1e_0280, 0x0200_1d0f];
/// v_mov_b32 v14, 1.0; v_mov_b32 v0, v14, after a `v_cmpx_*`
const KEEP: [u32; 2] = [0x7e1c_02f2, 0x7e00_030e];
/// The VOP3 opcodes: add_nc_u16, sub_nc_u16, mul_lo_u16, lshrrev_b16, ashrrev_i16, max_u16,
/// max_i16, min_u16, min_i16, add_nc_i16, sub_nc_i16, lshlrev_b16.
const OPERATIONS: [u32; 12] = [
    0x303, 0x304, 0x305, 0x307, 0x308, 0x309, 0x30a, 0x30b, 0x30c, 0x30d, 0x30e, 0x314,
];
/// The `op_sel` bits tried: source 0, source 1, and the destination's half.
const HALVES: [u32; 6] = [0, 1, 2, 3, 8, 11];
/// v10 and v11 as sources 0 and 1.
const SOURCES: u32 = 0x0002_170a;

#[test]
fn the_16_bit_operations_give_what_the_interpreter_gives() {
    for number in OPERATIONS {
        for halves in HALVES {
            let word = 0xd400_0000 | number << 16 | halves << 11 | 12;
            let words = [&SETUP[..], &[word, SOURCES], &EXPORT].concat();
            agree(&words);
        }
    }
}

#[test]
fn the_16_bit_compares_give_what_the_interpreter_gives() {
    // Signed (cmp 0x88, cmpx 0x98) and unsigned (0xa8, 0xb8); outcomes lt, eq, le, gt, ne, ge.
    for (compares, executes) in [(0x88, 0x98), (0xa8, 0xb8)] {
        for outcome in 1..=6 {
            let short = |opcode: u32| 0x7c00_0000 | opcode << 17 | 11 << 9 | 0x10a;
            let words = [&SETUP[..], &[short(compares + outcome)], &SELECT].concat();
            agree(&words);
            let words = [&SETUP[..], &[short(executes + outcome)], &KEEP].concat();
            agree(&words);
            for halves in HALVES {
                let long = |opcode: u32, sdst: u32| {
                    [0xd400_0000 | opcode << 16 | halves << 11 | sdst, SOURCES]
                };
                let words = [&SETUP[..], &long(compares + outcome, 0x6a), &SELECT].concat();
                agree(&words);
                let words = [&SETUP[..], &long(executes + outcome, 0x7e), &KEEP].concat();
                agree(&words);
            }
        }
    }
}

#[test]
fn the_sdwa_compares_read_the_word_they_select() {
    // v_cmp_lt_i16_sdwa vcc, v10, v11 src0_sel:WORD_1 src1_sel:WORD_0; v_cmp_ne_u16_sdwa
    // ... src0_sel:WORD_0 src1_sel:WORD_1; v_cmpx_lt_i16_sdwa v10, v11 WORD_1, WORD_1;
    // v_cmpx_ge_u16_sdwa v10, v11 WORD_0, WORD_0
    let vcc = [[0x7d12_16f9, 0x0405_000a], [0x7d5a_16f9, 0x0504_000a]];
    let exec = [[0x7d32_16f9, 0x0505_000a], [0x7d7c_16f9, 0x0404_000a]];
    for words in vcc {
        agree(&[&SETUP[..], &words, &SELECT].concat());
    }
    for words in exec {
        agree(&[&SETUP[..], &words, &KEEP].concat());
    }
}
