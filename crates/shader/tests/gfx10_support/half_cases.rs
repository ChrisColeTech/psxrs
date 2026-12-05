//! 16-bit float operations, in `operations.rs`'s form: inputs in v0-v2 (read as halves), the
//! result in v3, which starts as v2. `llvm-mc -mcpu=gfx1013` assembled the words (wave64 for
//! the compares into VCC). `gfx10_packed` runs them against the interpreter and
//! `gpu gfx10_arithmetic` on the device.

use super::operations::Case;

const fn v(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: false,
    }
}

/// v3 = vcc ? v2 : v0; v3 = 0, v3 = 1.0, EXEC = all lanes.
const PICK: u32 = 0x0206_0500;
const ZERO: u32 = 0x7e06_0280;
const ONE: u32 = 0x7e06_02f2;
const ALL: u32 = 0xbefe_04c1;

/// Results with 16-bit floats in them.
#[rustfmt::skip]
pub const HALF_RESULTS: [Case; 21] = [
    v("v_add_f16", &[0x6406_0300]),
    v("v_sub_f16", &[0x6606_0300]),
    v("v_subrev_f16", &[0x6806_0300]),
    v("v_mul_f16", &[0x6a06_0300]),
    v("v_max_f16", &[0x7206_0300]),
    v("v_min_f16", &[0x7406_0300]),
    v("v_mul_f16 2.0, v1", &[0x6a06_02f4]),
    v("v_sub_f16 0.5, v1", &[0x6606_02f0]),
    v("v_mul_f16_sdwa dst WORD_1 PRESERVE, WORD_1, WORD_1", &[0x6a06_02f9, 0x0505_1500]),
    v("v_add_f16_sdwa |v0|, |WORD_1| dst WORD_0 PRESERVE", &[0x6406_02f9, 0x2526_1400]),
    v("v_mul_f16_sdwa dst DWORD PAD", &[0x6a06_02f9, 0x0606_0600]),
    v("v_max_f16_sdwa WORD_1, -v1 dst WORD_1 PRESERVE", &[0x7206_02f9, 0x1605_1500]),
    v("v_fma_f16", &[0xd74b_0003, 0x040a_0300]),
    v("v_fma_f16 op_sel:[1,1,0,0]", &[0xd74b_1803, 0x040a_0300]),
    v("v_fma_f16 -v0, |v1| op_sel:[0,0,1,1] clamp", &[0xd74b_e203, 0x240a_0300]),
    v("v_max3_f16 op_sel:[0,1,1,1]", &[0xd754_7003, 0x040a_0300]),
    v("v_min3_f16", &[0xd751_0003, 0x040a_0300]),
    v("v_med3_f16 1.0, v1, -1.0", &[0xd757_0003, 0x03ce_02f2]),
    v("v_pack_b32_f16 op_sel:[1,0,0]", &[0xd711_0803, 0x0202_0300]),
    v("v_pack_b32_f16 -v0, |v1|", &[0xd711_0203, 0x2202_0300]),
    v("v_cvt_f16_f32_sdwa dst WORD_1 PRESERVE", &[0x7e06_14f9, 0x0006_1500]),
];

const fn inexact(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: true,
        scalar: false,
    }
}

/// 16-bit results of operations AMD does not define exactly: a device may round them to the
/// next 16-bit float.
#[rustfmt::skip]
pub const HALF_INEXACT: [Case; 8] = [
    inexact("v_rcp_f16", &[0x7e06_a900]),
    inexact("v_sqrt_f16", &[0x7e06_ab00]),
    inexact("v_rsq_f16", &[0x7e06_ad00]),
    inexact("v_log_f16", &[0x7e06_af00]),
    inexact("v_exp_f16", &[0x7e06_b100]),
    inexact("v_sin_f16", &[0x7e06_c100]),
    inexact("v_cos_f16", &[0x7e06_c300]),
    inexact("v_rcp_f16_sdwa dst WORD_1 PRESERVE, WORD_1", &[0x7e06_a8f9, 0x0005_1500]),
];

/// Results that are a 32-bit word: conversions to 32 bits and compares.
#[rustfmt::skip]
pub const HALF_WORDS: [Case; 10] = [
    v("v_cvt_f32_f16", &[0x7e06_1700]),
    v("v_cmp_ge_f16", &[0x7d9c_0300, PICK]),
    v("v_cmp_neq_f16", &[0x7dda_0300, PICK]),
    v("v_cmp_u_f16", &[0x7dd0_0300, PICK]),
    v("v_cmp_lt_f16_sdwa WORD_1, v1", &[0x7d92_02f9, 0x0605_0000, PICK]),
    v("v_cmp_nlt_f16_sdwa -v0, |WORD_1|", &[0x7ddc_02f9, 0x2516_0000, PICK]),
    v("v_cmpx_gt_f16", &[ZERO, 0x7db8_0300, ONE, ALL]),
    v("v_cmpx_neq_f16_sdwa WORD_1, WORD_1", &[ZERO, 0x7dfa_02f9, 0x0505_0000, ONE, ALL]),
    v("v_cmpx_gt_f16 1.0, v1", &[ZERO, 0x7db8_02f2, ONE, ALL]),
    v("v_cvt_f16_f32 then v_cvt_f32_f16", &[0x7e06_1500, 0x7e06_1703]),
];
