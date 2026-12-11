//! A gfx7 colour target the device draws in its plain order though the console's is the
//! alternate one: the export carries the program's channels moved (`color_orders`), so the
//! target's bytes are the console's. Second Son's 16_16_16_16 float target in swap 1.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    COLOR_IN_ORDER, COLOR_SWAPPED_ORDER, ExportTarget, Operation, ShaderStage, ValueKind, compile,
};
use support::{LITERAL, S_ENDPGM, vop1};

const V_MOV_B32: u32 = 385;
/// `exp mrt0 v1, v2, v3, v4 done`: all four channels, no valid mask.
const EXPORT_TARGET_0: [u32; 2] = [0xf800_080f, 0x0403_0201];

/// The constants target 0 receives for `v1..v4 = 1.0..4.0` in `order`.
fn exported(order: [u8; 4]) -> Vec<f32> {
    let mut words = Vec::new();
    for register in 1..=4u32 {
        let value = register as f32;
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value.to_bits()]);
    }
    words.extend_from_slice(&EXPORT_TARGET_0);
    words.push(S_ENDPGM);
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.color_orders[0] = order;
    let compiled = compile(&binary).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let found = compiled
        .ir
        .block
        .iter()
        .find_map(|operation| match operation {
            Operation::Export {
                target: ExportTarget::RenderTarget(0),
                values,
                ..
            } => Some(*values),
            _ => None,
        });
    let values = found.unwrap_or_else(|| panic!("no export: {:?}", compiled.ir.block));
    let constant = |value: Option<shader::ValueId>| match &compiled.ir.values
        [value.expect("a channel").0 as usize]
        .kind
    {
        ValueKind::Constant(bits) => f32::from_bits(*bits),
        other => panic!("not a constant: {other:?}"),
    };
    values.into_iter().map(constant).collect()
}

#[test]
fn a_target_in_the_alternate_order_takes_the_channels_moved() {
    assert_eq!(exported(COLOR_IN_ORDER), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(exported(COLOR_SWAPPED_ORDER), [3.0, 2.0, 1.0, 4.0]);
}
