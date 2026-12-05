//! SDWA forms with byte and word selects (W-BUFFERS batch 6), in `operations.rs`'s form:
//! inputs in v0-v2, the result in v3, which starts as v2. `llvm-mc -mcpu=gfx1013` assembled
//! the words. `gfx10_scalar_operations` runs them against the interpreter and
//! `gpu gfx10_arithmetic` on the device.

use super::operations::Case;

/// vcc = v0 < v1; v3 = vcc ? v2 : v0.
const COMPARE: u32 = 0x7c02_0300;
const PICK: u32 = 0x0206_0500;
/// v3 = s[6:7] ? v2 : v0.
const PICK_SIX: [u32; 2] = [0xd501_0003, 0x001a_0500];
/// v3 = v1; EXEC = all lanes.
const MOVE: u32 = 0x7e06_0301;
const ALL: u32 = 0xbefe_04c1;

const fn v(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: false,
    }
}

#[rustfmt::skip]
pub const SDWA: [Case; 18] = [
    v("v_mov_b32_sdwa src0_sel:BYTE_1", &[0x7e06_02f9, 0x0001_0600]),
    v("v_mov_b32_sdwa sext BYTE_2", &[0x7e06_02f9, 0x000a_0600]),
    v("v_mov_b32_sdwa sext WORD_1", &[0x7e06_02f9, 0x000d_0600]),
    v("v_and_b32_sdwa WORD_1, BYTE_0", &[0x3606_02f9, 0x0005_0600]),
    v("v_xor_b32_sdwa dst WORD_1 PRESERVE", &[0x3a06_02f9, 0x0605_1500]),
    v("v_lshlrev_b32_sdwa dst BYTE_1 SEXT", &[0x3406_02f9, 0x0406_0900]),
    v("v_add_nc_u32_sdwa dst WORD_0 PAD", &[0x4a06_02f9, 0x0405_0400]),
    v("v_cvt_f32_u32_sdwa BYTE_3", &[0x7e06_0cf9, 0x0003_0600]),
    v("v_cvt_f32_f16_sdwa WORD_1", &[0x7e06_16f9, 0x0005_0600]),
    v("v_cmp_gt_i32_sdwa BYTE_0, sext WORD_1", &[0x7d08_02f9, 0x0d00_0000, PICK]),
    v("v_cndmask_b32_sdwa dst BYTE_2 PRESERVE", &[COMPARE, 0x0206_02f9, 0x0606_1200]),
    v("v_add_co_ci_u32_sdwa BYTE_1", &[COMPARE, 0x5006_02f9, 0x0601_0600]),
    v("v_sub_nc_u32_sdwa sext BYTE_3", &[0x4c06_02f9, 0x0b06_0600]),
    v("v_cvt_f32_i32_sdwa sext WORD_0", &[0x7e06_0af9, 0x000c_0600]),
    // A float result that is never NaN: the low half of a NaN is its payload, which Vulkan
    // leaves to the device (the RTX 5090's is 0x7fffffff), so a placed product of 0 and
    // infinity differs from the console's there.
    v("v_cvt_f32_u32_sdwa dst WORD_1 PRESERVE", &[0x7e06_0cf9, 0x0006_1500]),
    v("v_cmpx_ne_u32_sdwa BYTE_0, BYTE_1", &[0x7daa_02f9, 0x0100_0000, MOVE, ALL]),
    v("v_cmp_eq_u32_sdwa WORD_0, WORD_1", &[0x7d84_02f9, 0x0504_8600, PICK_SIX[0], PICK_SIX[1]]),
    v("v_ashrrev_i32_sdwa dst WORD_0 SEXT", &[0x3006_02f9, 0x0d00_0c00]),
];
