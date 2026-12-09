//! gfx7's v1 and v2 at entry (M7.md §14.6): the instance index over the draw's step rate, or
//! 0 without one. v1 goes through v_mov_b32 into the exported parameter and the IR is checked.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{BinaryOp, Operation, ShaderStage, ValueKind, compile};
use support::{S_ENDPGM, export_x, v, vop1};

const V_MOV_B32: u32 = 385;

/// The kind of the value exported from v1, with `rates` as the draw's step rates.
fn step_read(rates: [u32; 2]) -> ValueKind {
    let words: Vec<u32> = [&[vop1(V_MOV_B32, 3, v(1))][..], &export_x(3), &[S_ENDPGM]].concat();
    let mut binary = support::binary(ShaderStage::Vertex, &words);
    binary.registers.vertex_step_rates = rates;
    let compiled = compile(&binary).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    compiled.ir.values[values[0].expect("x").0 as usize]
        .kind
        .clone()
}

#[test]
fn v1_is_the_instance_index_over_the_first_step_rate() {
    let ValueKind::Binary { op, .. } = step_read([2, 0]) else {
        panic!("v1 is not the step-rate index");
    };
    assert_eq!(op, BinaryOp::UnsignedDivide);
    // Without a step rate v1 is 0, and the constant folds.
    assert_eq!(step_read([0, 0]), ValueKind::Constant(0));
}
