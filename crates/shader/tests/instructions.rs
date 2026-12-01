//! Each translated instruction is fed constants; constant folding then yields the result the
//! hardware defines, which is asserted, and every emitted module goes through `spirv-val`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Error, Operation, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, export_x, v, vop1, vop2, vop3};

const V_MOV_B32: u32 = 385;

/// `v1 = a; v2 = b;` then `body`, then `exp param0 v3.x; s_endpgm`.
fn program(a: u32, b: u32, body: &[u32]) -> Vec<u32> {
    let mut words = vec![
        vop1(V_MOV_B32, 1, LITERAL),
        a,
        vop1(V_MOV_B32, 2, LITERAL),
        b,
    ];
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    words
}

/// Compiles the program and returns the value kind exported in channel x.
fn exported(words: &[u32]) -> ValueKind {
    let compiled = compile(&support::binary(ShaderStage::Vertex, words)).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    let id = values[0].expect("channel x");
    compiled.ir.values[id.0 as usize].kind.clone()
}

fn folded(a: u32, b: u32, body: &[u32]) -> u32 {
    match exported(&program(a, b, body)) {
        ValueKind::Constant(value) => value,
        other => panic!("not folded: {other:?}"),
    }
}

fn f(value: f32) -> u32 {
    value.to_bits()
}

#[test]
fn float_arithmetic() {
    let (a, b) = (f(1.5), f(2.25));
    let binary = |opcode: u32| folded(a, b, &[vop2(opcode, 3, v(1), 2)]);
    assert_eq!(binary(259), f(3.75), "v_add_f32");
    assert_eq!(binary(260), f(-0.75), "v_sub_f32");
    assert_eq!(binary(261), f(0.75), "v_subrev_f32");
    assert_eq!(binary(264), f(3.375), "v_mul_f32");
    // v_mad_f32 v3, v1, v2, 1.0
    let mad = vop3(321, 3, [v(1), v(2), 242], [0, 0]);
    assert_eq!(folded(a, b, &mad), f(4.375), "v_mad_f32");
}

#[test]
fn float_source_modifiers() {
    // v_sub_f32 v3, |v1|, -v2 = |-1.5| - (-2.25)
    let body = vop3(260, 3, [v(1), v(2), 0], [0b001, 0b010]);
    assert_eq!(folded(f(-1.5), f(2.25), &body), f(3.75));
    // v_mad_f32 v3, -v1, v2, -|v1|: every modifier bit reaches its own source.
    let body = vop3(321, 3, [v(1), v(2), v(1)], [0b100, 0b101]);
    assert_eq!(folded(f(2.0), f(3.0), &body), f(-8.0));
}

#[test]
fn bitwise_and_shifts() {
    let (a, b) = (0xf0f0_1234, 0x0000_0004);
    let binary = |opcode: u32| folded(a, b, &[vop2(opcode, 3, v(1), 2)]);
    assert_eq!(binary(277), a >> 4, "v_lshr_b32");
    assert_eq!(binary(278), 4 >> (a & 31), "v_lshrrev_b32");
    assert_eq!(binary(279), 0xff0f_0123, "v_ashr_i32");
    assert_eq!(binary(280), 4 >> (a & 31), "v_ashrrev_i32");
    assert_eq!(binary(281), a << 4, "v_lshl_b32");
    assert_eq!(binary(282), 4 << (a & 31), "v_lshlrev_b32");
    assert_eq!(binary(283), a & b, "v_and_b32");
    assert_eq!(binary(284), a | b, "v_or_b32");
    assert_eq!(binary(285), a ^ b, "v_xor_b32");
    // The hardware reads only the low five bits of a shift amount.
    assert_eq!(folded(1, 33, &[vop2(281, 3, v(1), 2)]), 2);
}

#[test]
fn unary_and_moves() {
    let unary = |opcode: u32, a: u32| folded(a, 0, &[vop1(opcode, 3, v(1))]);
    assert_eq!(
        unary(389, (-3_i32).cast_unsigned()),
        f(-3.0),
        "v_cvt_f32_i32"
    );
    assert_eq!(unary(390, u32::MAX), f(4_294_967_296.0), "v_cvt_f32_u32");
    assert_eq!(unary(439, 0x00ff_00ff), 0xff00_ff00, "v_not_b32");
    assert_eq!(unary(V_MOV_B32, 0x1234_5678), 0x1234_5678, "v_mov_b32");
    // Inline operands: 2.0 is operand 244, -16 is operand 208.
    assert_eq!(folded(0, 0, &[vop1(V_MOV_B32, 3, 244)]), f(2.0));
    assert_eq!(
        folded(0, 0, &[vop1(V_MOV_B32, 3, 208)]),
        (-16_i32).cast_unsigned()
    );
}

#[test]
fn values_that_depend_on_inputs_are_not_folded() {
    // v_and_b32 v3, 1, v0 reads the vertex id.
    let words = [
        vop2(283, 3, 129, 0),
        export_x(3)[0],
        export_x(3)[1],
        S_ENDPGM,
    ];
    assert!(matches!(exported(&words), ValueKind::Binary { .. }));
}

fn refused(words: &[u32]) -> (usize, &'static str, String) {
    match compile(&support::binary(ShaderStage::Vertex, words)) {
        Err(Error::Decode {
            offset,
            field,
            reason,
            ..
        }) => (offset, field, reason),
        other => panic!("{other:?}"),
    }
}

#[test]
fn untranslated_and_undefined_fail_by_name() {
    // v_readlane_b32 reads another lane's register; one-lane translation has nothing for it.
    let (offset, field, reason) = refused(&[vop2(257, 3, v(0), 0), S_ENDPGM]);
    assert_eq!((offset, field), (0, "opcode"));
    assert!(reason.contains("v_readlane_b32"), "{reason}");

    // v9 is not loaded at vertex entry and nothing wrote it.
    let (offset, field, reason) = refused(&[S_NOP_LIKE_MOV, vop2(259, 3, v(9), 0), S_ENDPGM]);
    assert_eq!((offset, field), (4, "register"));
    assert!(
        reason.contains("v_add_f32") && reason.contains("Vgpr(9)"),
        "{reason}"
    );

    // v_mad_f32 with the clamp bit set.
    let mut clamped = vop3(321, 3, [v(0), v(0), v(0)], [0, 0]);
    clamped[0] |= 1 << 11;
    let (_, field, _) = refused(&[clamped[0], clamped[1], S_ENDPGM]);
    assert_eq!(field, "modifiers");

    // An integer operation with a negate bit.
    let negated = vop3(283, 3, [v(0), v(0), 0], [0, 0b001]);
    let (_, field, _) = refused(&[negated[0], negated[1], S_ENDPGM]);
    assert_eq!(field, "modifiers");
}

/// `v_mov_b32 v1, v0`: a valid first instruction that keeps the next one at byte 4.
const S_NOP_LIKE_MOV: u32 = 0x7e02_0300;
