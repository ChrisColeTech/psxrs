//! VOP3P forms, in `operations.rs`'s form: inputs in v0-v2, the result in v3, which starts as
//! v2. `llvm-mc -mcpu=gfx1013` assembled the words. The edge inputs read as halves hold
//! zeros, denormals, NaNs and ordinary values. `gfx10_packed` runs them against the
//! interpreter and `gpu gfx10_arithmetic` on the device.

use super::operations::Case;

const fn v(name: &'static str, words: &'static [u32]) -> Case {
    Case {
        name,
        words,
        inexact: false,
        scalar: false,
    }
}

/// Results that are one 32-bit float.
pub const MIXED: [Case; 4] = [
    v(
        "v_fma_mix_f32 op_sel_hi:[1,0,0]",
        &[0xcc20_0003, 0x0c0a_0300],
    ),
    v(
        "v_fma_mix_f32 op_sel:[1,0,0] op_sel_hi:[1,0,0]",
        &[0xcc20_0803, 0x0c0a_0300],
    ),
    v(
        "v_fma_mix_f32 |v0|, -v1 op_sel:[0,1,1] op_sel_hi:[1,1,1] clamp",
        &[0xcc20_f103, 0x5c0a_0300],
    ),
    v(
        "v_fma_mix_f32 v0, v1, neg(0) op_sel_hi:[0,1,0]",
        &[0xcc20_0003, 0x9202_0300],
    ),
];

/// Results that are two 16-bit floats.
#[rustfmt::skip]
pub const HALVES: [Case; 13] = [
    v("v_fma_mixlo_f16", &[0xcc21_0003, 0x040a_0300]),
    v("v_fma_mixlo_f16 op_sel_hi:[1,1,1]", &[0xcc21_4003, 0x1c0a_0300]),
    v("v_fma_mixhi_f16 op_sel:[1,0,1] op_sel_hi:[1,0,1]", &[0xcc22_6803, 0x0c0a_0300]),
    v("v_fma_mixhi_f16 2.0, v1, -1.0 op_sel_hi:[1,0,1]", &[0xcc22_4003, 0x0bce_02f4]),
    v("v_fma_mixlo_f16 op_sel_hi:[1,1,0] clamp", &[0xcc21_8003, 0x1c0a_0300]),
    v("v_pk_add_f16", &[0xcc0f_4003, 0x1a02_0300]),
    v("v_pk_mul_f16 op_sel_hi:[0,1]", &[0xcc10_4003, 0x1202_0300]),
    v("v_pk_fma_f16 op_sel:[1,0,0] neg_lo:[0,0,1] neg_hi:[0,0,1]", &[0xcc0e_4c03, 0x9c0a_0300]),
    v("v_pk_min_f16 op_sel:[1,0]", &[0xcc11_4803, 0x1a02_0300]),
    v("v_pk_max_f16 clamp", &[0xcc12_c003, 0x1a02_0300]),
    v("v_pk_fma_f16 0.5, v1, v2 op_sel_hi:[0,1,1]", &[0xcc0e_4003, 0x140a_02f0]),
    v("v_pk_add_f16 op_sel:[1,1] op_sel_hi:[0,0]", &[0xcc0f_5803, 0x0202_0300]),
    v("v_pk_add_f16 neg_lo:[0,1] neg_hi:[0,1]", &[0xcc0f_4203, 0x5a02_0300]),
];

/// Results that are two 16-bit integers.
pub const INTEGERS: [Case; 3] = [
    v("v_pk_add_i16", &[0xcc02_4003, 0x1a02_0300]),
    v(
        "v_pk_sub_i16 v0, 0x1234",
        &[0xcc03_4003, 0x1a01_ff00, 0x0000_1234],
    ),
    v("v_pk_lshlrev_b16 op_sel:[1,0]", &[0xcc04_4803, 0x1a02_0300]),
];

/// `v_fma_mixlo_f16 v3, v0, v1, v2` with the `op_sel_hi` of rps5e's measured rows' result
/// words 0, 2, 3, 4, 5 and 6 (the row's fourth number).
pub const MEASURED_FORMS: [[u32; 2]; 7] = [
    [0xcc21_0003, 0x040a_0300],
    [0, 0],
    [0xcc21_4003, 0x1c0a_0300],
    [0xcc21_0003, 0x1c0a_0300],
    [0xcc21_4003, 0x040a_0300],
    [0xcc21_4003, 0x0c0a_0300],
    [0xcc21_0003, 0x140a_0300],
];

/// Console-measured `v_fma_mixlo_f16` results: a, b, c, the form, and the 16-bit result.
/// rps5e `crates/ps5shader/tests/vectors/valu_mix_rounding.rs` (hardware rows: the exact
/// product-sum rounded once).
#[rustfmt::skip]
pub const MEASURED: [[u32; 5]; 64] = [
    [0x000062e9, 0x0000d159, 0x000023ec, 2, 0xf89f], [0xbfc00000, 0x33800000, 0x00800000, 0, 0x8001],
    [0x3bec0000, 0xc73c0000, 0xb767d928, 0, 0xdd6b], [0xb4e70000, 0xc5500000, 0x8d000000, 0, 0x15dd],
    [0xcc750000, 0xb0500000, 0x2f800000, 0, 0x2a39], [0xc7b30000, 0x35500000, 0x0d000000, 0, 0xac8b],
    [0x36400000, 0x4c414000, 0xb3800000, 0, 0x5887], [0x4ae00000, 0x3604c000, 0x00800000, 0, 0x4b43],
    [0xcf840000, 0x36fc0000, 0x31054000, 0, 0xf80f], [0x43320000, 0x41580000, 0xaf800000, 0, 0x68b1],
    [0x38400000, 0x34406b26, 0x43ab9000, 0, 0x5d5d], [0x00007780, 0x00001478, 0x00000002, 2, 0x5031],
    [0x0000e520, 0x0000cc10, 0x00000002, 2, 0x7535], [0x00004138, 0x0000e440, 0x00000001, 2, 0xe98b],
    [0x000020cc, 0x0000d880, 0x00000001, 2, 0xbd65], [0x00004880, 0x0000d81c, 0x00000002, 2, 0xe49f],
    [0x0000cad4, 0x00005900, 0x00008002, 2, 0xe845], [0x00001836, 0x0000b5b3, 0x00003a9a, 2, 0x3a99],
    [0x000063f0, 0x00005340, 0x00008002, 2, 0x7b31], [0x0000e700, 0x0000cca4, 0x00008100, 2, 0x780f],
    [0x00000003, 0x0000f89d, 0x0d000000, 3, 0x9eeb], [0x00009d20, 0x000036a0, 0x8d000000, 3, 0x983f],
    [0x000008a5, 0x0000b400, 0x80800000, 3, 0x8253], [0x00009400, 0x00002935, 0x8d000000, 3, 0x829b],
    [0x0000c5c0, 0x00004630, 0xaf800000, 3, 0xd073], [0x0000140d, 0x00000c40, 0x42e11000, 3, 0x5709],
    [0x00008800, 0x0000b439, 0x00800000, 3, 0x021d], [0x00006c80, 0x00003c04, 0x33800000, 3, 0x6c85],
    [0x00002840, 0x0000f018, 0x33800000, 3, 0xdc59], [0x4f200000, 0x34d98000, 0x00008100, 4, 0x643f],
    [0xced08000, 0x37900000, 0x00008100, 4, 0xf755], [0xb4b63000, 0xce800000, 0x00008100, 4, 0x5db1],
    [0xca094000, 0x38a00000, 0x00008002, 4, 0xd95d], [0x37fb0000, 0xcdb00000, 0x00008100, 4, 0xf165],
    [0x46c00000, 0xbe374000, 0x00000002, 4, 0xec4b], [0x48580000, 0xbdf60000, 0x00008822, 4, 0xf67d],
    [0x40186000, 0x46c00000, 0x00000001, 4, 0x7b25], [0xcc500000, 0x33bd0000, 0x00008001, 4, 0xc4cd],
    [0x00001889, 0x45c00000, 0x00008002, 5, 0x4acd], [0x0000a007, 0xc4c00000, 0x00000001, 5, 0x4a0b],
    [0x0000a87d, 0x42c00000, 0x00000002, 5, 0xc2bb], [0x00003018, 0xc6680000, 0x00000100, 5, 0xe76b],
    [0x0000d61e, 0x3dc00000, 0x00008001, 5, 0xc897], [0x00002888, 0xc7480000, 0x00008100, 5, 0xe715],
    [0x0000c064, 0xc0900000, 0x00000001, 5, 0x48f1], [0x000074de, 0xbe200000, 0x00000001, 5, 0xea15],
    [0x0000d86d, 0xc1400000, 0x00008100, 5, 0x66a3], [0x48c00000, 0x000018df, 0x00800000, 6, 0x634f],
    [0x41e00000, 0x0000a002, 0x2f800000, 6, 0xb303], [0xb2f61000, 0x00004094, 0xc23ed000, 6, 0xd1f7],
    [0xb5200000, 0x0000941e, 0xc575b000, 6, 0xebad], [0xc1600000, 0x000003da, 0x0d000000, 6, 0x92bd],
    [0x4a500000, 0x00001894, 0x33800000, 6, 0x6f71], [0x3ce00000, 0x0000681a, 0xaf800000, 6, 0x532d],
    [0x43a00000, 0x00002a02, 0x34079c43, 6, 0x4b83], [0x43c00000, 0x0000c81b, 0xb3800000, 6, 0xea29],
    [0x1f000000, 0x1f000000, 0x3f801000, 0, 0x3c01], [0x1f000000, 0x9f000000, 0x3f801000, 0, 0x3c00],
    [0x00800000, 0x3e800000, 0x3f801000, 0, 0x3c01], [0x33000000, 0x3f800000, 0x00800000, 0, 0x0001],
    [0x33000000, 0x3f800000, 0x80800000, 0, 0x0000], [0x477ff000, 0x3f800000, 0xa6800000, 0, 0x7bff],
    [0x7f7fffff, 0x40000000, 0xff7fffff, 0, 0x7c00], [0x00003c01, 0x00004200, 0x00800000, 3, 0x4202],
];
