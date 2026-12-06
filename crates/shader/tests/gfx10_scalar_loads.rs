//! Scalar loads into VCC, 64-bit literals and SOPK, as GTA VI's pixel programs use them,
//! against the interpreter. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::agree;
use shader::{ValueKind, WordPath};

/// `s_load_dwordx8 s[4:11], s[0:1], 0x10` (a T#), then v0 = s11: dword 4 + 7 of the table.
#[test]
fn eight_table_words_load() {
    let program = agree(&[0xf40c_0100, 0xfa00_0010, 0xbf8c_c07f, 0x7e00_020b]);
    let wanted = ValueKind::TableWord(WordPath {
        register: 0,
        hops: vec![11],
    });
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(|kind| *kind == wanted));
}

/// `s_bfm_b32 s4, 12, 12`: twelve ones from bit 12 (GTA VI's S# word), then v0 = s4.
#[test]
fn a_bit_field_mask_is_made() {
    let program = agree(&[0x9204_8c8c, 0x7e00_0204]);
    let wanted = ValueKind::Constant(0x00ff_f000);
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(|kind| *kind == wanted));
}

/// `s_movk_i32 s4, 0x8001` (sign-extended), `s_addk_i32 s4, 0x10`, `s_mulk_i32 s4, 3`, then
/// v0 = s4: (0xffff8001 + 0x10) * 3.
#[test]
fn sopk_moves_adds_and_multiplies_its_immediate() {
    let program = agree(&[0xb004_8001, 0xb784_0010, 0xb804_0003, 0x7e00_0204]);
    let wanted = ValueKind::Constant(0xffff_8011_u32.wrapping_mul(3));
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(|kind| *kind == wanted));
}

#[test]
fn a_table_load_into_vcc_reads_the_table() {
    // s_load_dwordx2 vcc, s[0:1], 0x10; s_waitcnt lgkmcnt(0); v_mov_b32 v0, vcc_hi
    let program = agree(&[0xf404_1a80, 0xfa00_0010, 0xbf8c_c07f, 0x7e00_026b]);
    // vcc_hi is dword 5 of the table: sixteen bytes on, and one word.
    let wanted = ValueKind::TableWord(WordPath {
        register: 0,
        hops: vec![5],
    });
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(|kind| *kind == wanted));
}

/// GTA VI's pixel programs build their S# from constants, one half with `s_mov_b64` of a
/// literal: its low word, and a high word of 0.
#[test]
fn a_64_bit_literal_moves_as_two_words() {
    // s_mov_b64 s[4:5], 0xaf00000; then v_mov_b32 v0, s4 (or s5)
    for (read, word) in [(0x7e00_0204, 0x0af0_0000), (0x7e00_0205, 0)] {
        let program = agree(&[0xbe84_04ff, 0x0af0_0000, read]);
        let values = program.compiled.ir.values.iter();
        let constant = ValueKind::Constant(word);
        assert!(
            values
                .map(|value| &value.kind)
                .any(|kind| *kind == constant)
        );
    }
}

#[test]
fn a_pointer_in_vcc_leads_to_its_table() {
    // s_load_dwordx2 vcc, s[0:1], 0x10; then s_load_dword s4, vcc, 0x8: dword 2 behind the
    // pointer that is dwords 4 and 5 of the first table; v_mov_b32 v0, s4.
    let program = agree(&[
        0xf404_1a80,
        0xfa00_0010,
        0xbf8c_c07f,
        0xf400_0135,
        0xfa00_0008,
        0xbf8c_c07f,
        0x7e00_0204,
    ]);
    let wanted = ValueKind::TableWord(WordPath {
        register: 0,
        hops: vec![4, 2],
    });
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(|kind| *kind == wanted));
}

/// GTA VI's bindless T#s: `s_buffer_load_dwordx8 s[8:15], s[0:3], s4 offset:0x14`, a
/// register and a constant of bytes added; v0 = s15, the eighth word. Each loaded word is the
/// V#'s word at (register + constant) / 4 plus its place, which a descriptor path can follow.
#[test]
fn a_buffer_load_adds_a_register_and_a_constant() {
    let program = agree(&[0xf42c_0200, 0x0800_0014, 0xbf8c_c07f, 0x7e00_020f]);
    let values = &program.compiled.ir.values;
    let words = values
        .iter()
        .filter(|value| matches!(value.kind, ValueKind::BufferWord { .. }));
    assert_eq!(words.count(), 8);
}

/// A pointer load adds them too: `s_load_dwordx4 s[8:11], s[0:1], s4 offset:0x10` loads a V#
/// that `buffer_load_dword v0, off, s[8:11], 0` reads through.
#[test]
fn a_pointer_load_adds_a_register_and_a_constant() {
    let words = [
        0xf408_0200,
        0x0800_0010,
        0xbf8c_c07f,
        0xe030_0000,
        0x8002_0000,
        0xbf8c_3f70,
    ];
    let program = shader::compile(&gfx10_support::pixel::exporting(&words));
    let program = program.unwrap_or_else(|error| panic!("{error}"));
    let values = &program.ir.values;
    let added = |bytes: &shader::ValueId| match &values[bytes.0 as usize].kind {
        ValueKind::Binary { right, .. } => values[right.0 as usize].kind == ValueKind::Constant(16),
        _ => false,
    };
    let words = values.iter().filter(|value| match &value.kind {
        ValueKind::PointerWord { bytes, .. } => added(bytes),
        _ => false,
    });
    assert_eq!(words.count(), 4);
}
