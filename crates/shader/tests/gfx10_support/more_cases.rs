//! The operations W-BUFFERS added for GTA VI's compute programs, in `operations.rs`'s form:
//! inputs in s0-s2 (also v0-v2), the result in v3. `llvm-mc -mcpu=gfx1013` assembled the
//! words. `gfx10_operations` runs them against the interpreter and `gpu gfx10_arithmetic` on
//! the device.

use super::operations::Case;

/// v3 = s4; s4 = scc ? s2 : 5; SCC = s0 < s1.
const TAKE: u32 = 0x7e06_0204;
const CHOOSE: u32 = 0x8504_8502;
const SCC: u32 = 0xbf0a_0100;
/// v3 = 1.0, v3 = 0, EXEC = all lanes, vcc = v0 < v1, v3 = vcc ? v2 : v0.
const ONE: u32 = 0x7e06_02f2;
const ZERO: u32 = 0x7e06_0280;
const ALL: u32 = 0xbefe_04c1;
const COMPARE: u32 = 0x7c02_0300;
const PICK: u32 = 0x0206_0500;
/// EXEC = v0 > v2; s[6:7] = SCC ? all : none; v3 = s[6:7] ? v2 : v0.
const EXEC_FIRST: u32 = 0x7da8_0500;
const SIX: u32 = 0x8586_80c1;
const PICK_SIX: [u32; 2] = [0xd501_0003, 0x001a_0500];

const fn s(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: true,
    }
}

const fn v(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: false,
    }
}

const fn inexact(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: true,
        scalar: false,
    }
}

#[rustfmt::skip]
pub const MORE: [Case; 145] = [
    s("s_add_u32", &[0x8004_0100, TAKE]),
    s("s_add_u32 and SCC", &[0x8004_0100, CHOOSE, TAKE]),
    s("s_sub_u32 and SCC", &[0x8084_0100, CHOOSE, TAKE]),
    s("s_addc_u32", &[SCC, 0x8204_0100, TAKE]),
    s("s_subb_u32", &[SCC, 0x8284_0100, TAKE]),
    s("s_min_i32", &[0x8304_0100, TAKE]),
    s("s_min_i32 and SCC", &[0x8304_0100, CHOOSE, TAKE]),
    s("s_min_u32 and SCC", &[0x8384_0100, CHOOSE, TAKE]),
    s("s_max_i32 and SCC", &[0x8404_0100, CHOOSE, TAKE]),
    s("s_max_u32", &[0x8484_0100, TAKE]),
    s("s_max_u32 and SCC", &[0x8484_0100, CHOOSE, TAKE]),
    s("s_andn2_b32 and SCC", &[0x8a04_0100, CHOOSE, TAKE]),
    s("s_orn2_b32", &[0x8b04_0100, TAKE]),
    s("s_nand_b32", &[0x8c04_0100, TAKE]),
    s("s_nor_b32 and SCC", &[0x8d04_0100, CHOOSE, TAKE]),
    s("s_xnor_b32", &[0x8e04_0100, TAKE]),
    s("s_ashr_i32", &[0x9104_0100, TAKE]),
    s("s_ashr_i32 and SCC", &[0x9104_0100, CHOOSE, TAKE]),
    s("s_bfe_i32", &[0x9404_0100, TAKE]),
    s("s_bfe_i32 and SCC", &[0x9404_0100, CHOOSE, TAKE]),
    s("s_absdiff_i32", &[0x9604_0100, TAKE]),
    s("s_abs_i32 and SCC", &[0xbe84_3400, CHOOSE, TAKE]),
    s("s_lshl1_add_u32", &[0x9704_0100, TAKE]),
    s("s_lshl2_add_u32 and SCC", &[0x9784_0100, CHOOSE, TAKE]),
    s("s_lshl3_add_u32 and SCC", &[0x9804_0100, CHOOSE, TAKE]),
    s("s_pack_ll_b32_b16", &[0x9904_0100, TAKE]),
    s("s_pack_lh_b32_b16", &[0x9984_0100, TAKE]),
    s("s_pack_hh_b32_b16", &[0x9a04_0100, TAKE]),
    s("s_mul_hi_i32", &[0x9b04_0100, TAKE]),
    s("s_not_b32 and SCC", &[0xbe84_0700, CHOOSE, TAKE]),
    s("s_brev_b32", &[0xbe84_0b00, TAKE]),
    s("s_bcnt1_i32_b32 and SCC", &[0xbe84_0f00, CHOOSE, TAKE]),
    s("s_bcnt1_i32_b64 and SCC", &[0xbe84_1000, CHOOSE, TAKE]),
    s("s_ff1_i32_b32", &[0xbe84_1300, TAKE]),
    s("s_flbit_i32_b32", &[0xbe84_1500, TAKE]),
    s("s_sext_i32_i8", &[0xbe84_1900, TAKE]),
    s("s_sext_i32_i16", &[0xbe84_1a00, TAKE]),
    s("s_bitset0_b32 (s4 = s2 first)", &[0xbe84_0302, 0xbe84_1b00, TAKE]),
    s("s_bitset1_b32 (s4 = s2 first)", &[0xbe84_0302, 0xbe84_1d00, TAKE]),
    s("s_cmov_b32 (s4 = s2 first)", &[0xbe84_0302, SCC, 0xbe84_0501, TAKE]),
    s("s_bfm_b64, low word", &[0x9284_0100, TAKE]),
    s("s_bfm_b64, high word", &[0x9284_0100, 0x7e06_0205]),
    s("s_bitcmp0_b32", &[0xbf0c_0100, CHOOSE, TAKE]),
    s("s_bitcmp1_b32", &[0xbf0d_0100, CHOOSE, TAKE]),
    s("s_cmp_eq_u64 s[0:1], 0", &[0xbf12_8000, CHOOSE, TAKE]),
    s("s_cmp_lg_u64 s[0:1], -1", &[0xbf13_c100, CHOOSE, TAKE]),
    s("s_cmp_eq_i32", &[0xbf00_0100, CHOOSE, TAKE]),
    s("s_cmp_lg_i32", &[0xbf01_0100, CHOOSE, TAKE]),
    s("s_cmp_gt_i32", &[0xbf02_0100, CHOOSE, TAKE]),
    s("s_cmp_ge_i32", &[0xbf03_0100, CHOOSE, TAKE]),
    s("s_cmp_le_i32", &[0xbf05_0100, CHOOSE, TAKE]),
    s("s_cmp_gt_u32", &[0xbf08_0100, CHOOSE, TAKE]),
    s("s_cmp_ge_u32", &[0xbf09_0100, CHOOSE, TAKE]),
    s("s_cmp_le_u32", &[0xbf0b_0100, CHOOSE, TAKE]),
    s("s_cmpk_lt_i32 s0, 0x8001", &[0xb380_8001, CHOOSE, TAKE]),
    s("s_cmpk_gt_u32 s0, 0x8001", &[0xb580_8001, CHOOSE, TAKE]),
    s("s_cmpk_eq_u32 s0, 0x20", &[0xb480_0020, CHOOSE, TAKE]),
    s("s_cmpk_le_i32 s0, 1", &[0xb400_0001, CHOOSE, TAKE]),
    v("s_or_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_256a, ONE, ALL]),
    v("s_xor_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_266a, ONE, ALL]),
    v("s_andn2_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_276a, ONE, ALL]),
    v("s_orn2_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_286a, ONE, ALL]),
    v("s_nand_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_296a, ONE, ALL]),
    v("s_nor_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_2a6a, ONE, ALL]),
    v("s_xnor_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_2b6a, ONE, ALL]),
    v("s_andn1_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_376a, ONE, ALL]),
    v("s_orn1_saveexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_386a, ONE, ALL]),
    v("s_andn1_wrexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_396a, ONE, ALL]),
    v("s_andn2_wrexec_b64", &[COMPARE, EXEC_FIRST, ZERO, 0xbe86_3a6a, ONE, ALL]),
    // These read s0 and s1, so the device draws them once per input.
    s("s_xor_b64", &[SCC, SIX, COMPARE, 0x89ea_6a06, PICK]),
    s("s_nand_b64", &[SCC, SIX, COMPARE, 0x8cea_6a06, PICK]),
    s("s_nor_b64", &[SCC, SIX, COMPARE, 0x8dea_6a06, PICK]),
    s("s_orn2_b64", &[SCC, SIX, COMPARE, 0x8bea_6a06, PICK]),
    s("s_xnor_b64", &[SCC, SIX, COMPARE, 0x8eea_6a06, PICK]),
    v("s_cbranch_vccnz over v3 = 1.0", &[COMPARE, 0xbf87_0001, ONE]),
    v("s_cbranch_execnz over v3 = 1.0", &[EXEC_FIRST, 0xbf89_0001, ONE, ALL]),
    v("v_cvt_f32_ubyte0", &[0x7e06_2300]),
    v("v_cvt_f32_ubyte1", &[0x7e06_2500]),
    v("v_cvt_f32_ubyte2", &[0x7e06_2700]),
    v("v_cvt_f32_ubyte3", &[0x7e06_2900]),
    v("v_cvt_off_f32_i4", &[0x7e06_1d00]),
    v("v_cvt_f32_f16", &[0x7e06_1700]),
    v("v_rndne_f32", &[0x7e06_4700]),
    v("v_not_b32", &[0x7e06_6f00]),
    v("v_bfrev_b32", &[0x7e06_7100]),
    v("v_ffbh_u32", &[0x7e06_7300]),
    v("v_ffbl_b32", &[0x7e06_7500]),
    v("v_ffbh_i32", &[0x7e06_7700]),
    v("v_mul_legacy_f32", &[0x0e06_0300]),
    v("v_mul_i32_i24", &[0x1206_0300]),
    v("v_mul_u32_u24", &[0x1606_0300]),
    v("v_min_i32", &[0x2206_0300]),
    v("v_max_i32", &[0x2406_0300]),
    v("v_min_u32", &[0x2606_0300]),
    v("v_max_u32", &[0x2806_0300]),
    v("v_mad_legacy_f32", &[0xd540_0003, 0x040a_0300]),
    v("v_mad_i32_i24", &[0xd542_0003, 0x040a_0300]),
    v("v_mad_u32_u24", &[0xd543_0003, 0x040a_0300]),
    v("v_bfe_i32", &[0xd549_0003, 0x040a_0300]),
    v("v_alignbit_b32", &[0xd54e_0003, 0x040a_0300]),
    v("v_alignbyte_b32", &[0xd54f_0003, 0x040a_0300]),
    v("v_min3_f32", &[0xd551_0003, 0x040a_0300]),
    v("v_min3_i32", &[0xd552_0003, 0x040a_0300]),
    v("v_min3_u32", &[0xd553_0003, 0x040a_0300]),
    v("v_max3_f32", &[0xd554_0003, 0x040a_0300]),
    v("v_max3_i32", &[0xd555_0003, 0x040a_0300]),
    v("v_max3_u32", &[0xd556_0003, 0x040a_0300]),
    v("v_med3_i32", &[0xd558_0003, 0x040a_0300]),
    v("v_med3_u32", &[0xd559_0003, 0x040a_0300]),
    v("v_bfm_b32", &[0xd763_0003, 0x0202_0300]),
    v("v_bcnt_u32_b32", &[0xd764_0003, 0x0202_0300]),
    v("v_add_co_u32", &[0xd70f_0603, 0x0202_0300]),
    v("v_add_co_u32, the carry", &[0xd70f_0603, 0x0202_0300, PICK_SIX[0], PICK_SIX[1]]),
    v("v_sub_co_u32, the borrow", &[0xd710_0603, 0x0202_0300, PICK_SIX[0], PICK_SIX[1]]),
    v("v_subrev_co_u32", &[0xd719_0603, 0x0202_0300]),
    v("v_subrev_co_ci_u32", &[COMPARE, 0x5406_0300]),
    v("v_subrev_co_ci_u32, the borrow", &[COMPARE, 0x5406_0300, PICK]),
    v("v_cmp_class_f32", &[0x7d10_0300, PICK]),
    v("v_cmp_class_f32_sdwa", &[0x7d10_02f9, 0x0606_0000, PICK]),
    v("v_cmp_lt_i32", &[0x7d02_0300, PICK]),
    v("v_cmpx_lt_f32", &[ZERO, 0x7c22_0300, ONE, ALL]),
    v("v_cmpx_eq_f32", &[ZERO, 0x7c24_0300, ONE, ALL]),
    v("v_cmpx_le_f32", &[ZERO, 0x7c26_0300, ONE, ALL]),
    v("v_cmpx_lg_f32", &[ZERO, 0x7c2a_0300, ONE, ALL]),
    v("v_cmpx_nge_f32", &[ZERO, 0x7c32_0300, ONE, ALL]),
    v("v_cmpx_nlg_f32", &[ZERO, 0x7c34_0300, ONE, ALL]),
    v("v_cmpx_ngt_f32", &[ZERO, 0x7c36_0300, ONE, ALL]),
    v("v_cmpx_nle_f32", &[ZERO, 0x7c38_0300, ONE, ALL]),
    v("v_cmpx_neq_f32", &[ZERO, 0x7c3a_0300, ONE, ALL]),
    v("v_cmpx_nlt_f32", &[ZERO, 0x7c3c_0300, ONE, ALL]),
    v("v_cmpx_lt_i32", &[ZERO, 0x7d22_0300, ONE, ALL]),
    v("v_cmpx_eq_i32", &[ZERO, 0x7d24_0300, ONE, ALL]),
    v("v_cmpx_le_i32", &[ZERO, 0x7d26_0300, ONE, ALL]),
    v("v_cmpx_gt_i32", &[ZERO, 0x7d28_0300, ONE, ALL]),
    v("v_cmpx_ne_i32", &[ZERO, 0x7d2a_0300, ONE, ALL]),
    v("v_cmpx_ge_i32", &[ZERO, 0x7d2c_0300, ONE, ALL]),
    v("v_cmpx_lt_u32", &[ZERO, 0x7da2_0300, ONE, ALL]),
    v("v_cmpx_le_u32", &[ZERO, 0x7da6_0300, ONE, ALL]),
    v("v_cmpx_ne_u32", &[ZERO, 0x7daa_0300, ONE, ALL]),
    v("v_cmpx_ge_u32", &[ZERO, 0x7dac_0300, ONE, ALL]),
    v("v_cmpx_class_f32", &[ZERO, 0x7d30_0300, ONE, ALL]),
    v("v_cmpx_ne_u32_sdwa", &[ZERO, 0x7daa_02f9, 0x0606_0000, ONE, ALL]),
    // Named as the operation, whose tolerance the device test looks up: SDWA with -v0, then
    // the long form with -v0 and mul:2.
    inexact("v_rcp_f32",&[0x7e06_54f9, 0x0016_0600]),
    v("v_and_b32_sdwa", &[0x3606_02f9, 0x0606_0600]),
    inexact("v_rcp_f32",&[0xd5aa_0003, 0x2a01_0100]),
];
