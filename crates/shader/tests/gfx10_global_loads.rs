//! Global loads with a scalar base, as GTA VI's vertex and pixel programs pull matrices: the
//! translation against the interpreter in many worlds, the V# the draw binds, and what is
//! refused. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::{agree, exporting};
use shader::compile;

/// v1 = the pixel's x * 16; loads from user words s[0:1] (offset -16), s[2:3] (offset 2044),
/// a pointer read from the table at s[0:1] + 0x20 (offset 8) and VCC set from s[4:5]; v0 is
/// the xor of every dword loaded.
const LOADS: [u32; 25] = [
    0x7e02_0f02, // v_cvt_u32_f32 v1, v2
    0x3402_0284, // v_lshlrev_b32 v1, 4, v1
    0xbeea_0304, // s_mov_b32 vcc_lo, s4
    0xbeeb_0305, // s_mov_b32 vcc_hi, s5
    0xdc38_8ff0, // global_load_dwordx4 v[4:7], v1, s[0:1] offset:-16
    0x0400_0001,
    0xdc3c_87fc, // global_load_dwordx3 v[8:10], v1, s[2:3] offset:2044
    0x0802_0001,
    0xf404_0200, // s_load_dwordx2 s[8:9], s[0:1], 0x20
    0xfa00_0020,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xdc30_8008, // global_load_dword v11, v1, s[8:9] offset:8
    0x0b08_0001,
    0xdc34_8000, // global_load_dwordx2 v[12:13], v1, vcc
    0x0c6a_0001,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xd578_0000, // v_xor3_b32 v0, v4, v5, v6
    0x041a_0b04,
    0xd578_0000, // v_xor3_b32 v0, v0, v7, v8
    0x0422_0f00,
    0xd578_0000, // v_xor3_b32 v0, v0, v9, v10
    0x042a_1300,
    0xd578_0000, // v_xor3_b32 v0, v0, v11, v12
    0x0432_1700,
    0x3a00_1b00, // v_xor_b32 v0, v0, v13
];

#[test]
fn a_global_load_reads_what_the_interpreter_reads() {
    let program = agree(&LOADS);
    // Four pointers, each a V# the draw works out: base, no stride, the window, raw.
    assert_eq!(program.compiled.resources.built.len(), 4);
}

#[test]
fn the_draw_binds_the_window_from_the_pointer() {
    let mut binary = exporting(&LOADS);
    binary.registers.user_sgprs[..6].copy_from_slice(&[
        0x0000_0100,
        0xffff_0042,
        0x40,
        0,
        0x2000,
        1,
    ]);
    let compiled = compile(&binary).unwrap_or_else(|error| panic!("{error}"));
    let user_data = binary.registers.user_sgprs.clone();
    let mut read = |address: u64| Some(address as u32 ^ 0x5a5a);
    let descriptors = compiled.built_descriptors(&user_data, &mut read);
    let descriptors = descriptors.expect("the V#s");
    // From 2,048 bytes before the pointer, borrowing from the high word, which keeps the
    // address's bits 32-47 only.
    assert!(descriptors.contains(&[0xffff_f900, 0x41, 0x1_0000, 0x3004_dfac]));
    assert!(descriptors.contains(&[0x1800, 1, 0x1_0000, 0x3004_dfac]));
}

#[test]
fn a_pointer_the_draw_cannot_know_is_refused() {
    // s_buffer_load_dwordx4 s[8:11], s[4:7], null, a V# from a constant buffer, and
    // s_buffer_load_dwordx2 s[0:1], s[8:11], null: a pointer from the buffer that V#
    // describes, two loads away from the draw's words (the draw follows one); then a load
    // through it, and v_mov_b32 v0, v11.
    let body = [
        0xf428_0202,
        0xfa00_0000,
        0xbf8c_c07f,
        0xf424_0004,
        0xfa00_0000,
        0xbf8c_c07f,
        0xdc30_8000,
        0x0b00_0001,
        0x7e00_030b,
    ];
    let error = compile(&exporting(&body)).expect_err("refused").to_string();
    assert!(
        error.contains("the pointer depends on more than the draw's words"),
        "{error}"
    );
}

#[test]
fn flat_and_vgpr_addresses_are_refused_by_name() {
    // flat_load_dword v5, v[1:2]; global_load_dword v5, v[1:2], off
    for load in [[0xdc30_0000, 0x057d_0001], [0xdc30_8000, 0x057d_0001]] {
        let error = compile(&exporting(&load)).expect_err("refused").to_string();
        assert!(error.contains("has no rule"), "{error}");
    }
}
