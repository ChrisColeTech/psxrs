//! V#s a program builds in its scalar registers, as GTA VI's first vertex program does: the
//! draw works their words out and binds what they describe. The programs are this test's
//! own, in the title's form; `llvm-mc -mcpu=gfx1013` assembled them.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::vertex::binary;
use shader::{Error, compile};

/// A 64-bit pointer-and-size in s[8:9] (the address over 16 in its low 44 bits, the size
/// over 16 in its high 20) made into a raw V# of stride 1 in s[0:3]:
///
/// ```text
/// s_lshl_b64 s[0:1], s[8:9], 4        s_lshr_b32 s2, s9, 12       s_mov_b32 s3, 0
/// s_and_b32 vcc_lo, 0xffff, s1        s_lshl_b64 s[2:3], s[2:3], 4
/// s_or_b32 s1, vcc_lo, 0x10000        s_mov_b32 s3, 0x30005004
/// ```
const BUILD: [u32; 11] = [
    0x8f80_8408,
    0x9002_8c09,
    0xbe83_0380,
    0x876a_01ff,
    0x0000_ffff,
    0x8f82_8402,
    0x8801_ff6a,
    0x0001_0000,
    0xbe83_03ff,
    0x3000_5004,
    0xbf8c_c07f,
];

/// `s_buffer_load_dword vcc_hi, s[0:3], null`, then the record's stride and offset from that
/// word when its low four bits are 3 (`s_cmp_lg_u32`, `s_cbranch_scc1 9`), then
/// `buffer_load_dwordx3 v[0:2], v0, s[0:3], 0 offen` at `stride * v5 + offset`; then
/// `s_buffer_load_dword vcc_hi, s[0:3], 0xc` and the export of v[0:2] with 1.0.
const LOADS: [u32; 22] = [
    0xf420_1ac0,
    0xfa00_0000,
    0xbf8c_c07f,
    0x876a_8f6b,
    0xbf07_6a83,
    0xbf85_0009,
    0x906a_836b,
    0x906b_876b,
    0x876a_bc6a,
    0x876b_c46b,
    0xd569_0000,
    0x0202_0a6a,
    0x4a00_006b,
    0xe03c_1000,
    0x8000_0000,
    0xf420_1ac0,
    0xfa00_000c,
    0x7e06_02f2,
    0xbf8c_3f70,
    0xf800_08cf,
    0x0302_0100,
    0xbf81_0000,
];

#[test]
fn a_v_sharp_built_from_user_words_is_worked_out_by_the_draw() {
    let mut program = binary(&[&BUILD, &LOADS], 2);
    let user_data = vec![0x04ae_1ff9, 0x0000_7001];
    program.registers.user_sgprs = user_data.clone();
    let compiled = compile(&program).unwrap_or_else(|error| panic!("{error}"));
    let plan = &compiled.resources;
    // Both scalar loads and the vector load read the one V#.
    assert_eq!(plan.built.len(), 1, "{plan:?}");
    assert!(plan.buffers.is_empty() && plan.fetched.is_empty());
    let mut read = |address: u64| panic!("nothing is read from memory: {address:#x}");
    let descriptors = compiled.built_descriptors(&user_data, &mut read);
    let descriptors = descriptors.expect("the V#");
    // 0x10_4ae1_ff90, stride 1, 0x70 bytes, the title's last word.
    assert_eq!(descriptors, [[0x4ae1_ff90, 0x0001_0010, 0x70, 0x3000_5004]]);

    // Too few user words for this draw: refused by name, not guessed.
    let error = compiled.built_descriptors(&user_data[..1], &mut |_| Some(0));
    let error = error.expect_err("refused");
    assert!(matches!(error, Error::MissingUserSgpr { .. }), "{error}");
}

/// A V# loaded from a constant buffer whose V# is draw words: the draw reads it as the
/// program would, at the draw. One loaded through such a loaded V# is refused, naming the
/// word: the draw follows one constant buffer, not a chain of them.
#[test]
fn a_v_sharp_loaded_from_a_constant_buffer_is_worked_out_and_no_further() {
    // s_buffer_load_dwordx4 s[0:3], s[8:11], null; buffer_load_dword v0, v5, s[0:3], 0 idxen;
    // then the export.
    let loads = [
        0xf428_0004,
        0xfa00_0000,
        0xbf8c_c07f,
        0xe030_2000,
        0x8000_0005,
    ];
    let export = [0xf800_08cf, 0x0000_0000, 0xbf81_0000];
    let mut program = binary(&[&loads, &export], 4);
    let user_data = vec![0x1000, 0, 0x10, 0x3000_5004];
    program.registers.user_sgprs = user_data.clone();
    let compiled = compile(&program).unwrap_or_else(|error| panic!("{error}"));
    let words = [0x2000, 0x0004_0000, 0x40, 0x3000_5004];
    let mut read = |address: u64| Some(words[(address - 0x1000) as usize / 4]);
    let built = compiled.built_descriptors(&user_data, &mut read);
    assert_eq!(built.expect("the V#"), [words]);

    // s_buffer_load_dwordx4 s[4:7], s[0:3], null, and the load through s[4:7].
    let again = [
        0xf428_0100,
        0xfa00_0000,
        0xbf8c_c07f,
        0xe030_2000,
        0x8001_0005,
    ];
    let mut program = binary(&[&loads[..3], &again, &export], 4);
    program.registers.user_sgprs = user_data;
    let error = compile(&program).expect_err("refused").to_string();
    assert!(
        error.contains("word 0 of the descriptor built in"),
        "{error}"
    );
}
