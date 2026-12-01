//! Coverage batch 1: the float operations that make up most real shader code. Exactly defined
//! results are asserted through constant folding; the rest by IR shape. Every module emitted
//! here goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Error, Operation, ShaderStage, UnaryOp, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, export_x, v, vop1, vop2, vop3};

const V_MOV_B32: u32 = 385;

/// `v1 = a; v2 = b; v3 = c;` then `body`, then `exp param0 v3.x; s_endpgm`.
fn exported(a: f32, b: f32, c: f32, body: &[u32]) -> ValueKind {
    let mut words = Vec::new();
    for (register, value) in [(1, a), (2, b), (3, c)] {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value.to_bits()]);
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let compiled = compile(&support::binary(ShaderStage::Vertex, &words)).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    compiled.ir.values[values[0].expect("x").0 as usize]
        .kind
        .clone()
}

fn folded(a: f32, b: f32, c: f32, body: &[u32]) -> f32 {
    match exported(a, b, c, body) {
        ValueKind::Constant(bits) => f32::from_bits(bits),
        other => panic!("not folded: {other:?}"),
    }
}

#[test]
fn multiply_add_family() {
    // v_mac_f32 v3, v1, v2: v3 += v1 * v2.
    assert_eq!(folded(1.5, 2.0, 10.0, &[vop2(287, 3, v(1), 2)]), 13.0);
    // v_madmk_f32 v3, v1, 3.0, v2 = v1 * 3.0 + v2.
    let madmk = [vop2(288, 3, v(1), 2), 3.0_f32.to_bits()];
    assert_eq!(folded(1.5, 2.0, 0.0, &madmk), 6.5);
    // v_madak_f32 v3, v1, v2, 3.0 = v1 * v2 + 3.0.
    let madak = [vop2(289, 3, v(1), 2), 3.0_f32.to_bits()];
    assert_eq!(folded(1.5, 2.0, 0.0, &madak), 6.0);
    // The legacy forms: a zero operand wins over infinity.
    let legacy = vop3(320, 3, [v(1), v(2), v(3)], [0, 0]);
    assert_eq!(folded(0.0, f32::INFINITY, 7.0, &legacy), 7.0);
    assert_eq!(
        folded(0.0, f32::INFINITY, 7.0, &[vop2(262, 3, v(1), 2)]),
        7.0
    );
    assert_eq!(folded(0.0, f32::NAN, 1.0, &[vop2(263, 3, v(1), 2)]), 0.0);
    assert_eq!(folded(3.0, 0.5, 1.0, &[vop2(263, 3, v(1), 2)]), 1.5);
}

/// `v_med3_f32`: with a NaN in any place, the smallest number (Sea Islands ISA, revision 1.3).
#[test]
fn the_median_with_a_nan_is_the_smallest_number() {
    let median = |a, b, c| folded(a, b, c, &vop3(343, 3, [v(1), v(2), v(3)], [0, 0]));
    let nan = f32::NAN;
    for [a, b, c] in [[1.0, 2.0, nan], [nan, 2.0, 1.0], [2.0, nan, 1.0]] {
        assert_eq!(median(a, b, c), 1.0, "{a}, {b}, {c}");
    }
    assert_eq!(median(nan, nan, 5.0), 5.0);
    assert!(median(nan, nan, nan).is_nan());
    for [a, b, c] in [[1.0, 2.0, 3.0], [3.0, 1.0, 2.0], [2.0, 3.0, 1.0]] {
        assert_eq!(median(a, b, c), 2.0);
    }
}

#[test]
fn minimum_maximum_and_rounding() {
    let binary = |opcode: u32, a: f32, b: f32| folded(a, b, 0.0, &[vop2(opcode, 3, v(1), 2)]);
    assert_eq!(binary(271, 2.0, -3.0), -3.0, "v_min_f32");
    assert_eq!(binary(272, 2.0, -3.0), 2.0, "v_max_f32");
    assert_eq!(binary(271, f32::NAN, 4.0), 4.0, "a NaN loses to a number");
    assert_eq!(binary(272, 4.0, f32::NAN), 4.0);
    let unary = |opcode: u32, a: f32| folded(a, 0.0, 0.0, &[vop1(opcode, 3, v(1))]);
    assert_eq!(unary(416, -1.25), 0.75, "v_fract_f32 is x - floor(x)");
    assert_eq!(unary(417, -1.75), -1.0, "v_trunc_f32");
    assert_eq!(unary(418, 1.25), 2.0, "v_ceil_f32");
    assert_eq!(unary(419, 2.5), 2.0, "v_rndne_f32 rounds ties to even");
    assert_eq!(unary(419, 3.5), 4.0);
    assert_eq!(unary(420, -1.25), -2.0, "v_floor_f32");
}

#[test]
fn result_modifiers_scale_then_clamp() {
    let mad = |first: u32, second: u32| {
        let mut words = vop3(321, 3, [v(1), v(2), v(3)], [0, 0]);
        words[0] |= first;
        words[1] |= second;
        words
    };
    const CLAMP: u32 = 1 << 11;
    // 0.25 * 0.5 + 0.125 = 0.25; mul:2, mul:4, div:2.
    assert_eq!(folded(0.25, 0.5, 0.125, &mad(0, 1 << 27)), 0.5);
    assert_eq!(folded(0.25, 0.5, 0.125, &mad(0, 2 << 27)), 1.0);
    assert_eq!(folded(0.25, 0.5, 0.125, &mad(0, 3 << 27)), 0.125);
    // Clamp: above one, below zero, and NaN to zero.
    assert_eq!(folded(2.0, 2.0, 0.0, &mad(CLAMP, 0)), 1.0);
    assert_eq!(folded(-2.0, 2.0, 0.0, &mad(CLAMP, 0)), 0.0);
    assert_eq!(folded(f32::NAN, 2.0, 0.0, &mad(CLAMP, 0)), 0.0);
    // The multiplier applies before the clamp: clamp(0.5 * 4) = 1, not clamp(0.5) * 4 = 2.
    assert_eq!(folded(0.5, 1.0, 0.0, &mad(CLAMP, 2 << 27)), 1.0);
    assert_eq!(folded(0.5, 4.0, 0.0, &mad(CLAMP, 3 << 27)), 1.0);
    // A clamp on an integer result is refused.
    let mut and = vop3(283, 3, [v(0), v(0), 0], [0, 0]);
    and[0] |= CLAMP;
    let words = [and[0], and[1], S_ENDPGM];
    let error = compile(&support::binary(ShaderStage::Vertex, &words));
    assert!(matches!(
        error,
        Err(Error::Decode {
            field: "modifiers",
            ..
        })
    ));
}

#[test]
fn inexact_functions_are_emitted_not_folded() {
    let cases = [
        (426, UnaryOp::Reciprocal),
        (430, UnaryOp::ReciprocalSqrt),
        (435, UnaryOp::Sqrt),
        (421, UnaryOp::Exp2),
        (423, UnaryOp::Log2),
        (437, UnaryOp::SinTurns),
        (438, UnaryOp::CosTurns),
    ];
    for (opcode, expected) in cases {
        match exported(4.0, 0.0, 0.0, &[vop1(opcode, 3, v(1))]) {
            ValueKind::Unary { op, .. } => assert_eq!(op, expected, "opcode {opcode}"),
            other => panic!("opcode {opcode}: {other:?}"),
        }
    }
}

/// `v1..v4 = values`, packed two by two into v5 and v6, exported compressed to mrt0.
fn compressed(values: [f32; 4], pack_second: bool) -> Result<Vec<ValueKind>, Error> {
    let mut words = Vec::new();
    for (register, value) in (1..).zip(values) {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value.to_bits()]);
    }
    words.push(vop2(303, 5, v(1), 2)); // v_cvt_pkrtz_f16_f32 v5, v1, v2
    if pack_second {
        words.push(vop2(303, 6, v(3), 4));
    } else {
        words.push(vop1(V_MOV_B32, 6, v(3)));
    }
    // exp mrt0 v5, v5, v6, v6 done compr vm
    words.extend_from_slice(&[0xf800_1c0f, 0x0000_0605, S_ENDPGM]);
    let compiled = compile(&support::binary(ShaderStage::Pixel, &words))?;
    support::spirv_val(&compiled.spirv);
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    Ok(values
        .iter()
        .map(|value| {
            compiled.ir.values[value.expect("channel").0 as usize]
                .kind
                .clone()
        })
        .collect())
}

/// SPIR-V leaves the rounding of these two to the driver, and one rounded to nearest: they
/// are `OpQuantizeToF16` (opcode 116), and `PackHalf2x16` (instruction 58 of `OpExtInst`).
#[test]
fn no_packing_leaves_the_rounding_to_the_driver() {
    // v_mov_b32 v1, s0; v_mov_b32 v2, s1; v_cvt_pkrtz_f16_f32 v5, v1, v2;
    // exp mrt0 v5, v5, v5, v5 done compr vm
    let words = [
        vop1(V_MOV_B32, 1, 0),
        vop1(V_MOV_B32, 2, 1),
        vop2(303, 5, v(1), 2),
        0xf800_1c0f,
        0x0000_0505,
        S_ENDPGM,
    ];
    let compiled = compile(&support::binary(ShaderStage::Pixel, &words)).expect("compiles");
    let mut at = 5;
    while at < compiled.spirv.len() {
        let (count, opcode) = (compiled.spirv[at] >> 16, compiled.spirv[at] & 0xffff);
        assert_ne!(opcode, 116, "OpQuantizeToF16");
        assert!(opcode != 12 || compiled.spirv[at + 4] != 58, "PackHalf2x16");
        at += count as usize;
    }
}

#[test]
fn compressed_export_carries_sixteen_bit_floats_rounded_toward_zero() {
    let channels = compressed([1.0, 0.1, 70000.0, -0.1], true).expect("compiles");
    let floats: Vec<f32> = channels
        .iter()
        .map(|kind| match kind {
            ValueKind::Constant(bits) => f32::from_bits(*bits),
            other => panic!("{other:?}"),
        })
        .collect();
    // 0.1 is between the halves 0x2e66 and 0x2e67; toward zero picks 0x2e66 for both signs.
    // 70000 is above the largest half, 65504, and toward zero stays finite.
    assert_eq!(floats, [1.0, 0.099_975_586, 65504.0, -0.099_975_586]);
    // A source that v_cvt_pkrtz_f16_f32 did not write is two 16-bit floats as they are, the
    // low half first: real programs move literals such as 0x3c003c00 into the register.
    let packed = f32::from_bits(0x3c00_4000);
    let channels = compressed([0.0, 0.0, packed, 0.0], false).expect("v6 is a plain copy");
    let float = |kind: &ValueKind| match kind {
        ValueKind::Constant(bits) => f32::from_bits(*bits),
        other => panic!("{other:?}"),
    };
    assert_eq!((float(&channels[2]), float(&channels[3])), (2.0, 1.0));
}
