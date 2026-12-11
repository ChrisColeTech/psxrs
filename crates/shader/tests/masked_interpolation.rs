//! `v_interp_p1_f32` / `v_interp_p2_f32` after an alpha test narrowed EXEC: the hardware
//! writes the register only in the lanes that passed, so a lane that failed keeps what the
//! register held. First Light's hair cards export that register: a failed lane must export
//! the 0 the program put there, not the interpolated attribute (a world position, which
//! showed as a pure green patch).

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Operation, Program, ShaderStage, ValueId, ValueKind, compile};
use support::{EXEC, LITERAL, S_ENDPGM, VCC, int, sop1, vop1, vopc};

const V_MOV_B32: u32 = 385;
const V_CMP_LT_F32: u32 = 1;
const S_MOV_B64: u32 = 4;
const S_AND_SAVEEXEC_B64: u32 = 36;
const EXPORT_DONE_VM: u32 = 0xf800_1800;
/// What the program leaves in `v3` before the test.
const HELD: f32 = 0.25;

/// `v3 = HELD; if (0 < attr0.w) v3 = attr0.x; mrt0 = (v3, v3, v3, attr0.w)`, the `if` as a
/// narrowed EXEC. `between` goes between the pair's halves.
fn masked_pair(between: &[u32]) -> Vec<u32> {
    let mut words = vec![
        0xbefc_030c,                 // s_mov_b32 m0, s12
        0xc808_0300,                 // v_interp_p1_f32 v2, v0, attr0.w
        0xc809_0301,                 // v_interp_p2_f32 v2, v1, attr0.w
        vop1(V_MOV_B32, 3, LITERAL), // v_mov_b32 v3, HELD
        HELD.to_bits(),
        vopc(V_CMP_LT_F32, int(0), 2),    // v_cmp_lt_f32 vcc, 0, v2
        sop1(S_AND_SAVEEXEC_B64, 4, VCC), // s_and_saveexec_b64 s4, vcc
        0xc80c_0000,                      // v_interp_p1_f32 v3, v0, attr0.x
    ];
    words.extend_from_slice(between);
    words.extend_from_slice(&[
        0xc80d_0001,              // v_interp_p2_f32 v3, v1, attr0.x
        sop1(S_MOV_B64, EXEC, 4), // s_mov_b64 exec, s4
        EXPORT_DONE_VM | 0xf,     // exp mrt0 v3, v3, v3, v2 done vm
        0x0203_0303,
        S_ENDPGM,
    ]);
    words
}

/// A pixel: attribute 0's x and w.
type Pixel = (f32, f32);

fn bit(program: &Program, id: ValueId, pixel: Pixel) -> bool {
    let bit = |id| bit(program, id, pixel);
    match &program.values[id.0 as usize].kind {
        ValueKind::Flag(flag) => *flag,
        ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        } => domain.compare(
            *mask,
            word(program, *left, pixel),
            word(program, *right, pixel),
        ),
        ValueKind::Logic { op, left, right } => op.evaluate(bit(*left), bit(*right)),
        ValueKind::LogicNot { value } => !bit(*value),
        ValueKind::Select {
            condition,
            if_true,
            if_false,
        } => bit(if bit(*condition) { *if_true } else { *if_false }),
        other => panic!("not a lane bit this test knows: {other:?}"),
    }
}

fn word(program: &Program, id: ValueId, pixel: Pixel) -> u32 {
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(bits) => *bits,
        ValueKind::Attribute {
            index: 0, channel, ..
        } => match channel {
            0 => pixel.0.to_bits(),
            3 => pixel.1.to_bits(),
            other => panic!("channel {other} is not read"),
        },
        ValueKind::Select {
            condition,
            if_true,
            if_false,
        } => {
            let taken = if bit(program, *condition, pixel) {
                *if_true
            } else {
                *if_false
            };
            word(program, taken, pixel)
        }
        other => panic!("not a word this test knows: {other:?}"),
    }
}

/// The red the pixel exports.
fn red(words: &[u32], pixel: Pixel) -> f32 {
    let compiled = compile(&support::binary(ShaderStage::Pixel, words)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let program = &compiled.ir;
    let exported = program.block.iter().find_map(|operation| match operation {
        Operation::Export { values, .. } => values[0],
        _ => None,
    });
    f32::from_bits(word(program, exported.expect("a red channel"), pixel))
}

#[test]
fn a_lane_the_mask_leaves_out_keeps_the_register() {
    let words = masked_pair(&[]);
    // The lane passes: the attribute.
    assert_eq!(red(&words, (-510.0, 1.0)), -510.0);
    // The lane fails: what the register held, not the attribute.
    assert_eq!(red(&words, (-510.0, 0.0)), HELD);
    assert_eq!(red(&words, (-510.0, -1.0)), HELD);
}

#[test]
fn an_instruction_between_the_halves_changes_nothing() {
    // v_mov_b32 v4, 1.0 between the pair, as compilers interleave them.
    let words = masked_pair(&[vop1(V_MOV_B32, 4, LITERAL), 1.0_f32.to_bits()]);
    assert_eq!(red(&words, (7.0, 2.0)), 7.0);
    assert_eq!(red(&words, (7.0, 0.0)), HELD);
}

#[test]
fn a_pair_every_lane_runs_is_the_attribute_alone() {
    // No mask: the register is the attribute, with nothing selected.
    let words = [
        0xbefc_030c,
        0xc808_0300,
        0xc809_0301,
        EXPORT_DONE_VM | 0xf,
        0x0202_0202,
        S_ENDPGM,
    ];
    let compiled = compile(&support::binary(ShaderStage::Pixel, &words)).expect("compiles");
    let program = &compiled.ir;
    let exported = program.block.iter().find_map(|operation| match operation {
        Operation::Export { values, .. } => values[0],
        _ => None,
    });
    let kind = &program.values[exported.expect("a red channel").0 as usize].kind;
    assert!(
        matches!(kind, ValueKind::Attribute { channel: 3, .. }),
        "{kind:?}"
    );
}
