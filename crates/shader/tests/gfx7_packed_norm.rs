//! gfx7 `v_cvt_pknorm_u16_f32`/`v_cvt_pknorm_i16_f32` (M7.md §14.4): two floats packed as
//! 16-bit normalized integers, the first in the low half, clamped and rounded to nearest even.
//! Constant-folded, and every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Operation, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, export_x, v, vop1, vop3};

const V_MOV_B32: u32 = 385;
const V_CVT_PKNORM_I16_F32: u32 = 301;
const V_CVT_PKNORM_U16_F32: u32 = 302;

/// `v3 = pack(a, b)` then `exp param0 v3.x`: the packed word, folded.
fn packed(opcode: u32, a: f32, b: f32) -> u32 {
    let mut words = Vec::new();
    for (register, value) in [(1, a), (2, b)] {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value.to_bits()]);
    }
    words.extend_from_slice(&vop3(opcode, 3, [v(1), v(2), v(0)], [0, 0]));
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let compiled = compile(&support::binary(ShaderStage::Vertex, &words)).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    match compiled.ir.values[values[0].expect("x").0 as usize].kind {
        ValueKind::Constant(bits) => bits,
        ref other => panic!("not folded: {other:?}"),
    }
}

#[test]
fn the_first_float_is_the_low_half_and_both_clamp() {
    let unorm = V_CVT_PKNORM_U16_F32;
    // 0.5 * 65535 = 32767.5, ties to even: 32768; 0.25 is 16384.
    assert_eq!(packed(unorm, 0.5, 0.25), 0x4000_8000);
    // Held to 0..=1: 2.0 is all ones, -1.0 is zero.
    assert_eq!(packed(unorm, 2.0, -1.0), 0x0000_ffff);
    // The signed form scales by 32767: 0.5 rounds to 16384, -1.0 to -32767.
    let snorm = V_CVT_PKNORM_I16_F32;
    assert_eq!(packed(snorm, 0.5, -1.0), 0x8001_4000);
    assert_eq!(packed(snorm, -2.0, 2.0), 0x7fff_8001);
}
