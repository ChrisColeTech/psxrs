//! Short sequences that use one operation each, with the inputs that show where it differs
//! from a near miss. Each takes its inputs from s0-s2, which are also in v0-v2, and leaves its
//! result in v3, which starts as the third input. `llvm-mc -mcpu=gfx1013` assembled the words.

/// `inexact` operations are not exactly defined, so a GPU may round them differently.
/// `scalar` ones read s0-s2, which hold one value for a whole draw.
pub struct Case {
    pub name: &'static str,
    pub words: &'static [u32],
    pub inexact: bool,
    pub scalar: bool,
}

const fn case(name: &'static str, words: &'static [u32], inexact: bool, scalar: bool) -> Case {
    Case {
        name,
        words,
        inexact,
        scalar,
    }
}

const fn exact(name: &'static str, words: &'static [u32]) -> Case {
    case(name, words, false, false)
}

const fn inexact(name: &'static str, words: &'static [u32]) -> Case {
    case(name, words, true, false)
}

const fn scalar(name: &'static str, words: &'static [u32]) -> Case {
    case(name, words, false, true)
}

/// v0 = s0, v1 = s1, v2 = s2, v3 = v2.
pub const PREPARE: [u32; 4] = [0x7e00_0200, 0x7e02_0201, 0x7e04_0202, 0x7e06_0302];

/// `exec` = all lanes, then v3 = vcc ? v2 : v0.
const ALL_LANES: u32 = 0xbefe_04c1;
const PICK: u32 = 0x0206_0500;
/// v3 = 1.0, v3 = 0, v3 = s4, and s4 = scc ? s2 : 5.
const ONE: u32 = 0x7e06_02f2;
const ZERO: u32 = 0x7e06_0280;
const TAKE: u32 = 0x7e06_0204;
const CHOOSE: u32 = 0x8504_8502;

pub const CASES: [Case; 71] = [
    exact("v_cvt_f32_i32", &[0x7e06_0b00]),
    exact("v_cvt_u32_f32", &[0x7e06_0f00]),
    exact("v_cvt_i32_f32", &[0x7e06_1100]),
    exact("v_cvt_flr_i32_f32", &[0x7e06_1b00]),
    exact("v_fract_f32", &[0x7e06_4100]),
    exact("v_trunc_f32", &[0x7e06_4300]),
    exact("v_ceil_f32", &[0x7e06_4500]),
    exact("v_floor_f32", &[0x7e06_4900]),
    inexact("v_exp_f32", &[0x7e06_4b00]),
    inexact("v_log_f32", &[0x7e06_4f00]),
    inexact("v_rcp_f32", &[0x7e06_5500]),
    inexact("v_rsq_f32", &[0x7e06_5d00]),
    inexact("v_sqrt_f32", &[0x7e06_6700]),
    inexact("v_sin_f32", &[0x7e06_6b00]),
    inexact("v_cos_f32", &[0x7e06_6d00]),
    exact("v_add_f32", &[0x0606_0300]),
    exact("v_sub_f32", &[0x0806_0300]),
    exact("v_mul_f32", &[0x1006_0300]),
    exact("v_min_f32", &[0x1e06_0300]),
    exact("v_max_f32", &[0x2006_0300]),
    exact("v_ashrrev_i32", &[0x3006_0300]),
    exact("v_lshlrev_b32", &[0x3406_0300]),
    exact("v_and_b32", &[0x3606_0300]),
    exact("v_add_nc_u32", &[0x4a06_0300]),
    exact("v_sub_nc_u32", &[0x4c06_0300]),
    exact("v_subrev_nc_u32", &[0x4e06_0300]),
    exact("v_cvt_pkrtz_f16_f32", &[0x5e06_0300]),
    exact("v_mad_f32", &[0xd541_0003, 0x040a_0300]),
    exact("v_fma_f32", &[0xd54b_0003, 0x040a_0300]),
    exact("v_med3_f32", &[0xd557_0003, 0x040a_0300]),
    exact("v_sad_u32", &[0xd55d_0003, 0x040a_0300]),
    exact("v_lshl_add_u32", &[0xd746_0003, 0x040a_0300]),
    exact("v_mul_hi_i32", &[0xd56c_0003, 0x0202_0300]),
    exact("v_cvt_pknorm_i16_f32", &[0xd768_0003, 0x0202_0300]),
    exact("v_cvt_pknorm_u16_f32", &[0xd769_0003, 0x0202_0300]),
    exact("v_cvt_pk_u16_u32", &[0xd76a_0003, 0x0202_0300]),
    exact("v_cvt_pk_i16_i32", &[0xd76b_0003, 0x0202_0300]),
    exact("v_mac_f32", &[0x3e06_0300]),
    exact("v_fmac_f32", &[0x5606_0300]),
    exact("v_madmk_f32 (K = pi)", &[0x4006_0300, 0x4049_0fdb]),
    exact("v_madak_f32 (K = pi)", &[0x4206_0300, 0x4049_0fdb]),
    exact("v_fmaak_f32 (K = pi)", &[0x5a06_0300, 0x4049_0fdb]),
    exact(
        "v_mul_f32_sdwa -v0, |v1| clamp mul:2",
        &[0x1006_02f9, 0x2616_6600],
    ),
    scalar("v_mul_f32_sdwa s0, v1 div:2", &[0x1006_02f9, 0x0686_c600]),
    exact(
        "v_mad_f32 pi, -|v0|, v1 clamp (a literal in VOP3)",
        &[0xd541_8203, 0x4406_00ff, 0x4049_0fdb],
    ),
    exact("v_mul_f32 1/(2 pi), v0", &[0x1006_00f8]),
    exact("v_cmp_lt_f32", &[0x7c02_0300, PICK]),
    exact("v_cmp_eq_f32", &[0x7c04_0300, PICK]),
    exact("v_cmp_gt_f32", &[0x7c08_0300, PICK]),
    exact("v_cmp_neq_f32", &[0x7c1a_0300, PICK]),
    exact("v_cmp_eq_u32", &[0x7d84_0300, PICK]),
    exact("v_cmp_ne_u32", &[0x7d8a_0300, PICK]),
    exact("v_cmpx_lt_f32", &[ZERO, 0x7c22_0300, ONE, ALL_LANES]),
    exact("v_cmpx_gt_f32", &[ZERO, 0x7c28_0300, ONE, ALL_LANES]),
    exact("v_cmpx_ge_f32", &[ZERO, 0x7c2c_0300, ONE, ALL_LANES]),
    // The compare before it wrote VCC, which it must not change.
    exact(
        "v_cmpx_gt_f32 leaves VCC",
        &[0x7c02_0300, 0x7c28_0300, ALL_LANES, PICK],
    ),
    exact(
        "v_cndmask_b32_e64 -v0, |v2|, vcc",
        &[0x7c02_0300, 0xd501_0203, 0x21aa_0500],
    ),
    scalar("s_bfe_u32", &[0x9384_0100, TAKE]),
    scalar("s_bfe_u32 and SCC", &[0x9384_0100, CHOOSE, TAKE]),
    scalar("s_bfe_u64, low word", &[0x9484_0200, TAKE]),
    scalar("s_bfe_u64 vcc, high word", &[0x94ea_0200, 0x7e06_026b]),
    scalar("s_bfe_u64 and SCC", &[0x9484_0200, CHOOSE, TAKE]),
    scalar("s_lshl4_add_u32", &[0x9884_0100, TAKE]),
    scalar("s_lshl4_add_u32 and SCC", &[0x9884_0100, CHOOSE, TAKE]),
    scalar("s_add_i32", &[0x8104_0100, TAKE]),
    scalar("s_add_i32 and SCC", &[0x8104_0100, CHOOSE, TAKE]),
    scalar("s_and_b32 and SCC", &[0x8704_0100, CHOOSE, TAKE]),
    scalar("s_or_b32", &[0x8804_0100, TAKE]),
    scalar("s_lshl_b32", &[0x8f04_0100, TAKE]),
    scalar("s_cmp_lt_i32", &[0xbf04_0100, CHOOSE, TAKE]),
    // s_cselect_b64 s[6:7], exec, 0, then v3 = s[6:7] ? v2 : v0.
    scalar(
        "s_cmp_eq_u32 and s_cselect_b64",
        &[0xbf06_0100, 0x8586_807e, 0xd501_0003, 0x001a_0500],
    ),
];

/// Signed zeros, ones, halves and values just beside them, the values the packs saturate at,
/// infinities, both NaN signs, denormals, and integers that are none of these.
pub const EDGES: [u32; 36] = [
    0x0000_0000,
    0x8000_0000,
    0x3f80_0000,
    0xbf80_0000,
    0x3f00_0000,
    0xbf00_0000,
    0x3f7f_ffff,
    0x3f80_0001,
    0xb000_0000,
    0x3fc0_0000,
    0x4020_0000,
    0xc070_0000,
    0x42c8_8000,
    // Times 32767, these two round to a float that is a half when the exact product is just
    // below it (1.5) and just above it (32764.5). Rounding that float gives 2 and 32764, and
    // rounding the exact product 1 and 32765. Found with exact fractions.
    0x3840_0180,
    0x3f7f_fb00,
    // The same times 65535: 2 and 65532 for 1 and 65533.
    0x37c0_00c0,
    0x3f7f_fd80,
    0x477f_e000,
    0x477f_ff00,
    0x4780_0000,
    0x4f00_0000,
    0xcf00_0000,
    0x7f7f_ffff,
    0x0080_0000,
    0x3380_0000,
    0x7f80_0000,
    0xff80_0000,
    0x7fc0_0000,
    0xffc0_0000,
    0x0000_0001,
    0x007f_ffff,
    0x0000_0005,
    0x0000_0020,
    0x0008_0004,
    0xffff_8001,
    0x0040_0000,
];

/// The input triples: every pair of edges. The third is number (first + second) & 31, which
/// the GPU test's program works out from its pixel.
pub fn inputs() -> impl Iterator<Item = [u32; 3]> {
    let count = EDGES.len();
    (0..count * count).map(move |index| {
        let (first, second) = (index / count, index % count);
        [first, second, (first + second) & 31].map(|edge| EDGES[edge])
    })
}
