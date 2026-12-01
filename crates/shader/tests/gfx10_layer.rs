//! The layer a vertex program exports, for targets with one or several layers. The program is
//! this test's own. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::vertex::{EXPORT, FIRST_WORD, binary};
use gfx10_support::world::World;
use shader::{ExportTarget, ShaderBinary, compile};

/// v_cvt_f32_i32 v0, v5, and the same for v1 to v3 (so that `EXPORT`'s registers are set).
const POSITION: [u32; 4] = [0x7e00_0b05, 0x7e02_0b05, 0x7e04_0b05, 0x7e06_0b05];
/// exp pos1, off, off, v8, off
const LAYER: [u32; 2] = [0xf800_00d4, 0x0008_0000];
const CONTROL: u32 = 0x0124_0000;

fn program(control: u32, layers: Option<u32>) -> ShaderBinary {
    let mut binary = binary(&[&LAYER, &POSITION, &EXPORT], 0);
    binary.registers.position_control = control;
    binary.registers.target_layers = layers;
    binary
}

#[test]
fn the_layer_is_held_to_the_targets_last_one() {
    for (layers, instance, expected) in [
        (1, 0, None),
        (1, 5, None),
        (6, 0, Some(0)),
        (6, 5, Some(5)),
        (6, 6, Some(5)),
        (6, 0x7ff, Some(5)),
        // Only eleven bits are the layer.
        (6, 0x803, Some(3)),
        (6, u32::MAX, Some(5)),
    ] {
        let program = Program::new(program(CONTROL, Some(layers)));
        let mut world = World::new(0, 0);
        world.instance = instance;
        let agreement = program.compare(&world).expect("agrees");
        let mut exports = agreement.exports.iter();
        let layer = exports.find(|(target, _)| *target == ExportTarget::Layer);
        let layer = layer.and_then(|(_, values)| values[0]);
        assert_eq!(layer, expected, "{layers} layers, instance {instance:#x}");
        support::spirv_val(&program.compiled.spirv);
    }
}

#[test]
fn a_layer_without_its_register_or_its_target_is_refused() {
    for (control, layers, part) in [
        (0, Some(1), "PA_CL_VS_OUT_CNTL 0x00000000"),
        // Also the point size, or a viewport in the same channel.
        (CONTROL | 1 << 16, Some(1), "PA_CL_VS_OUT_CNTL 0x01250000"),
        (CONTROL | 1 << 19, Some(1), "PA_CL_VS_OUT_CNTL 0x012c0000"),
        (CONTROL, None, "was not supplied"),
        (CONTROL, Some(0), "was not supplied"),
    ] {
        let text = compile(&program(control, layers)).expect_err("refused");
        let text = text.to_string();
        assert!(text.contains("field layer export"), "{text}");
        assert!(text.contains(part), "{text}");
        assert!(
            text.ends_with(&format!("(word 0x{FIRST_WORD:x})")),
            "{text}"
        );
    }
}
