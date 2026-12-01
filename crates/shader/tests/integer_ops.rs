//! Vector integer arithmetic, conversions and the three-source float operations, asserted
//! through constant folding. Every module emitted here goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Operation, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, export_x, v, vop1, vop2, vop3};

const V_MOV_B32: u32 = 385;

/// `v1 = a; v2 = b; v3 = c;` then `body`, then `exp param0 v3.x; s_endpgm`, folded.
fn folded(values: [u32; 3], body: &[u32]) -> u32 {
    let mut words = Vec::new();
    for (register, value) in (1..).zip(values) {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value]);
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(3));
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

fn floats(a: f32, b: f32, c: f32, body: &[u32]) -> f32 {
    f32::from_bits(folded([a.to_bits(), b.to_bits(), c.to_bits()], body))
}

fn three(opcode: u32) -> [u32; 2] {
    vop3(opcode, 3, [v(1), v(2), v(3)], [0, 0])
}

#[test]
fn three_source_float_operations() {
    // v_fma_f32 rounds once: 0x1.000002p0 squared minus its rounded square is not zero.
    let x = 1.0 + f32::EPSILON;
    let fused = floats(x, x, -(x * x), &three(331));
    assert_eq!(fused, x.mul_add(x, -(x * x)));
    assert_ne!(fused, 0.0, "a separate multiply and add would give zero");
    assert_eq!(floats(3.0, 1.0, 2.0, &three(337)), 1.0, "v_min3_f32");
    assert_eq!(floats(3.0, 1.0, 2.0, &three(340)), 3.0, "v_max3_f32");
    assert_eq!(floats(3.0, 1.0, 2.0, &three(343)), 2.0, "v_med3_f32");
    assert_eq!(floats(1.0, 2.0, 3.0, &three(343)), 2.0);
}

#[test]
fn three_source_integer_operations() {
    assert_eq!(
        folded([3, 10, 100], &three(349)),
        107,
        "v_sad_u32: |3 - 10| + 100"
    );
    // v_bfe_u32: (a >> b) & ((1 << c) - 1).
    assert_eq!(folded([0xabcd_1234, 8, 12], &three(328)), 0xd12);
    // v_bfi_b32: (a & b) | (~a & c).
    assert_eq!(folded([0x00ff, 0x1234, 0xabcd], &three(330)), 0xab34);
    // v_mad_i32_i24: the low 24 bits, sign-extended: -1 * 3 + 10.
    assert_eq!(folded([0x00ff_ffff, 3, 10], &three(322)), 7);
    // v_mad_u32_u24: 0xffffff * 3 + 10.
    assert_eq!(folded([0x12ff_ffff, 3, 10], &three(323)), 0x02ff_fffd + 10);
}

#[test]
fn conversions_saturate_and_send_nan_to_zero() {
    let signed = |a: f32| folded([a.to_bits(), 0, 0], &[vop1(392, 3, v(1))]);
    assert_eq!(signed(-1.75), (-1_i32).cast_unsigned(), "toward zero");
    assert_eq!(signed(3.0e9), i32::MAX.cast_unsigned());
    assert_eq!(signed(-3.0e9), i32::MIN.cast_unsigned());
    assert_eq!(signed(f32::NAN), 0);
    let unsigned = |a: f32| folded([a.to_bits(), 0, 0], &[vop1(391, 3, v(1))]);
    assert_eq!(unsigned(3.0e9), 3_000_000_000);
    assert_eq!(unsigned(-5.0), 0);
    assert_eq!(unsigned(5.0e9), u32::MAX);
    // v_cvt_f32_f16 reads the low half: 0x3c00 is 1.0.
    let half = folded([0xffff_3c00, 0, 0], &[vop1(395, 3, v(1))]);
    assert_eq!(f32::from_bits(half), 1.0);
    // v_cvt_off_f32_i4: a signed nibble in sixteenths: 0xf is -1/16.
    let offset = folded([0xf, 0, 0], &[vop1(398, 3, v(1))]);
    assert_eq!(f32::from_bits(offset), -0.0625);
}

#[test]
fn vector_adds_write_their_carry_to_vcc() {
    // v_add_i32 v3, vcc, v1, v2 ; v_cndmask_b32 v3, v3, v2 (v2 when it carried).
    let body = [vop2(293, 3, v(1), 2), vop2(256, 3, v(3), 2)];
    assert_eq!(folded([u32::MAX, 5, 0], &body), 5, "0xffffffff + 5 carries");
    assert_eq!(folded([1, 5, 0], &body), 6, "1 + 5 does not");
    // v_addc_u32 v3, vcc, v1, v2, vcc after a carrying add: 1 + 5 + 1.
    let chained = [
        vop2(293, 3, v(1), 1), // v3 = v1 + v1, carry when v1 has its top bit
        vop2(296, 3, v(2), 2), // v3 = v2 + v2 + carry
    ];
    assert_eq!(folded([0x8000_0000, 5, 0], &chained), 11);
    assert_eq!(folded([1, 5, 0], &chained), 10);
    // v_sub_i32 borrows when the right operand is larger.
    let subtract = [vop2(294, 3, v(1), 2), vop2(256, 3, v(3), 2)];
    assert_eq!(folded([3, 5, 0], &subtract), 5, "3 - 5 borrows");
    assert_eq!(folded([5, 3, 0], &subtract), 2);
    // v_mul_hi_u32 and v_max_i32.
    let high = vop3(362, 3, [v(1), v(2), 0], [0, 0]);
    assert_eq!(folded([0x8000_0000, 4, 0], &high), 2);
    assert_eq!(
        folded([u32::MAX, 1, 0], &[vop2(274, 3, v(1), 2)]),
        1,
        "v_max_i32: -1 < 1"
    );
}
