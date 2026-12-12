//! Binary64 on the lane path (docs/waves/FLWIN-STALL.md item 1): with `doubles` (a device with
//! `shaderFloat64`) every `v_*_f64` form compiles to SPIR-V doubles and the module validates;
//! without it the first form is refused by name, so such a program goes to the wave model as
//! before. The device run against the wave model and the host is `gpu`'s `lane_f64.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, Op};
use shader::{DoubleOp, ShaderBinary, ValueKind, compile_lane};
use support::lane_programs::binary;
use support::wave_binary64::{BINARY64, BINARY64_RESOURCES};
use support::wave_programs::buffer;

fn program(doubles: bool) -> ShaderBinary {
    let mut user = buffer(0x1000_0000, 0x8000);
    user.extend(buffer(0x1000_8000, 0x8000));
    user.extend(buffer(0x1000_c000, 0x8000));
    let mut binary = binary(&BINARY64, user, BINARY64_RESOURCES, [64, 1, 1]);
    binary.registers.doubles = doubles;
    binary
}

#[test]
fn every_binary64_form_compiles_to_doubles_and_validates() {
    let module = compile_lane(&program(true)).unwrap_or_else(|error| panic!("{error}"));
    let ops: Vec<DoubleOp> = (module.program().values.iter())
        .filter_map(|value| match value.kind {
            ValueKind::Double(op, ..) => Some(op),
            _ => None,
        })
        .collect();
    for op in [
        DoubleOp::Add,
        DoubleOp::Multiply,
        DoubleOp::FusedMultiplyAdd,
        DoubleOp::Reciprocal,
        DoubleOp::ToFloat,
        DoubleOp::FromSigned,
        DoubleOp::FromUnsigned,
        DoubleOp::FromFloat,
    ] {
        assert!(ops.contains(&op), "{op:?} in {ops:?}");
    }
    let words = module.words_to_validate();
    let loaded = rspirv::dr::load_words(words).expect("a module");
    let float64 = Operand::Capability(Capability::Float64);
    let declared = (loaded.capabilities.iter()).filter(|it| it.operands[0] == float64);
    assert_eq!(declared.count(), 1, "Float64 declared once");
    let doubles = (loaded.types_global_values.iter()).filter(|it| {
        it.class.opcode == Op::TypeFloat && it.operands[0] == Operand::LiteralBit32(64)
    });
    assert_eq!(doubles.count(), 1, "one double type");
    assert!(
        support::spirv_val(words) || std::env::var_os("PSXRS_REQUIRE_SPIRV_VAL").is_none(),
        "no validator"
    );
}

#[test]
fn without_doubles_the_first_binary64_form_is_refused_by_name() {
    let error = compile_lane(&program(false))
        .expect_err("refused")
        .to_string();
    assert!(error.contains("v_add_f64"), "{error}");
    assert!(error.contains("shaderFloat64"), "{error}");
}

#[test]
fn the_host_evaluates_each_form_as_binary64() {
    let pair = |value: f64| {
        let bits = value.to_bits();
        [bits as u32, (bits >> 32) as u32]
    };
    let [a0, a1] = pair(1.5);
    let [b0, b1] = pair(-0.25);
    let [c0, c1] = pair(3.0);
    let words = [a0, a1, b0, b1, c0, c1];
    let both = |op: DoubleOp| {
        let (low, high) = (op.evaluate(words, false), op.evaluate(words, true));
        f64::from_bits(u64::from(high) << 32 | u64::from(low))
    };
    assert_eq!(both(DoubleOp::Add), 1.25);
    assert_eq!(both(DoubleOp::Multiply), -0.375);
    assert_eq!(both(DoubleOp::FusedMultiplyAdd), 2.625);
    assert_eq!(both(DoubleOp::Reciprocal), 1.0 / 1.5);
    let word = |value: u32| [value, 0, 0, 0, 0, 0];
    let from = |op: DoubleOp, value: u32| {
        let words = word(value);
        let bits = u64::from(op.evaluate(words, true)) << 32 | u64::from(op.evaluate(words, false));
        f64::from_bits(bits)
    };
    assert_eq!(from(DoubleOp::FromSigned, (-7i32).cast_unsigned()), -7.0);
    assert_eq!(from(DoubleOp::FromUnsigned, u32::MAX), 4_294_967_295.0);
    assert_eq!(
        from(DoubleOp::FromFloat, 0.1f32.to_bits()),
        f64::from(0.1f32)
    );
    assert_eq!(DoubleOp::ToFloat.evaluate(words, false), 1.5f32.to_bits());
}
