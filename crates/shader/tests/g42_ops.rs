//! The gfx7 rules G42 asked for (docs/12 F8): `s_brev_b32`, `v_cvt_flr_i32_f32` and
//! `v_mad_u64_u32`, asserted through constant folding. Every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Operation, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, VCC, export_x, int, sop1, v, vop1, vop2, vop3};

const V_MOV_B32: u32 = 385;
const V_CNDMASK_B32: u32 = 256;
const S_BREV_B32: u32 = 11;
const V_CVT_FLR_I32_F32: u32 = 397;
const V_MAD_U64_U32: u32 = 374;

/// `v1, v2, … = values`, then `body`, then `exp param0 v<out>.x; s_endpgm`, folded.
fn folded(values: &[u32], body: &[u32], out: u32) -> u32 {
    let mut words = Vec::new();
    for (register, value) in (1..).zip(values) {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), *value]);
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(out));
    words.push(S_ENDPGM);
    let compiled = compile(&support::binary(ShaderStage::Vertex, &words)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    match compiled.ir.values[values[0].expect("x").0 as usize].kind {
        ValueKind::Constant(bits) => bits,
        ref other => panic!("not folded: {other:?}"),
    }
}

#[test]
fn s_brev_b32_reverses_the_bits_of_its_source() {
    for value in [0x1234_5678_u32, 1, 0x8000_0000, 0, u32::MAX] {
        // s_brev_b32 s1, <literal>; v_mov_b32 v3, s1.
        let body = [sop1(S_BREV_B32, 1, LITERAL), value, vop1(V_MOV_B32, 3, 1)];
        assert_eq!(folded(&[], &body, 3), value.reverse_bits(), "{value:#x}");
    }
}

#[test]
fn v_cvt_flr_i32_f32_floors_saturates_and_sends_nan_to_its_sign() {
    let convert = |x: u32| folded(&[x], &[vop1(V_CVT_FLR_I32_F32, 3, v(1))], 3).cast_signed();
    let float = |x: f32| convert(x.to_bits());
    assert_eq!(float(-1.5), -2, "floor, not toward zero");
    assert_eq!(float(2.75), 2);
    assert_eq!(float(-0.0), 0);
    assert_eq!(float(3.0e9), i32::MAX);
    assert_eq!(float(-3.0e9), i32::MIN);
    assert_eq!(float(f32::INFINITY), i32::MAX);
    assert_eq!(float(f32::NEG_INFINITY), i32::MIN);
    assert_eq!(convert(0x7fc0_0000), i32::MAX, "a positive NaN");
    assert_eq!(convert(0xffc0_0000), i32::MIN, "a negative NaN");
}

/// `v_mad_u64_u32 v[6:7], vcc, v1, v2, v[4:5]`; then v3 = 1 where it carried, else 0.
fn mad(a: u32, b: u32, addend: u64) -> (u64, u32) {
    let values = [a, b, 0, addend as u32, (addend >> 32) as u32, 0, 0, 1];
    let mad = vop3(V_MAD_U64_U32, 6, [v(1), v(2), v(4)], [VCC, 0]);
    let mut body = mad.to_vec();
    let low = folded(&values, &body, 6);
    let high = folded(&values, &body, 7);
    body.push(vop2(V_CNDMASK_B32, 3, int(0), 8));
    let carry = folded(&values, &body, 3);
    (u64::from(high) << 32 | u64::from(low), carry)
}

#[test]
fn v_mad_u64_u32_adds_the_full_product_to_a_64_bit_addend_and_carries_out() {
    assert_eq!(mad(3, 5, 7), (22, 0));
    let most = u64::from(u32::MAX) * u64::from(u32::MAX);
    assert_eq!(mad(u32::MAX, u32::MAX, 1), (most + 1, 0));
    // The low half carries into the high half.
    assert_eq!(mad(0x1_0000, 0x1_0000, 0xffff_ffff), (0x1_ffff_ffff, 0));
    // most + 0x1_ffff_ffff is exactly 2^64: zero with a carry out.
    assert_eq!(mad(u32::MAX, u32::MAX, 0x1_ffff_ffff), (0, 1));
    assert_eq!(mad(1, 1, u64::MAX), (0, 1));
    assert_eq!(mad(0, 0, u64::MAX), (u64::MAX, 0));
}

#[test]
fn v_mad_u64_u32_takes_a_sign_extended_inline_addend() {
    // An inline -1 as the 64-bit addend is 0xffff_ffff_ffff_ffff: 2 * 3 - 1.
    let body = vop3(V_MAD_U64_U32, 6, [v(1), v(2), 128 + 64 + 1], [VCC, 0]);
    assert_eq!(folded(&[2, 3], &body, 6), 5);
    assert_eq!(folded(&[2, 3], &body, 7), 0);
}
