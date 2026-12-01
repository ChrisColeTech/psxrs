//! An alpha test as compilers write it: the lanes that pass go on to the colour export and
//! `s_endpgm`; the lanes that fail branch to a kill tail after it (`s_mov_b64 exec, 0`, an
//! export that only carries the valid mask, a second `s_endpgm`). The translated program is
//! run here for one pixel, by evaluating its lane bits for a given alpha.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Operation, Program, ShaderStage, ValueId, ValueKind, compile};
use support::{EXEC, LITERAL, S_ENDPGM, VCC, int, sop1, sop2, sopp, vop1, vopc};

const V_MOV_B32: u32 = 385;
const V_CMP_GE_F32: u32 = 6;
const S_MOV_B64: u32 = 4;
const S_AND_B64: u32 = 15;
const S_ANDN2_B64: u32 = 21;
const S_CBRANCH_SCC0: u32 = 4;
const EXPORT_DONE_VM: u32 = 0xf800_1800;

/// `discard if (0 >= attr0.w); mrt0 = (0.5, 0.5, 0.5, attr0.w)`.
fn alpha_test() -> Vec<u32> {
    vec![
        0xbefc_030c,                       // s_mov_b32 m0, s12
        0xc808_0300,                       // v_interp_p1_f32 v2, v0, attr0.w
        0xc809_0301,                       // v_interp_p2_f32 v2, v1, attr0.w
        vopc(V_CMP_GE_F32, int(0), 2),     // v_cmp_ge_f32 vcc, 0, v2
        sop2(S_AND_B64, VCC, VCC, EXEC),   // s_and_b64 vcc, vcc, exec
        sop2(S_ANDN2_B64, VCC, EXEC, VCC), // s_andn2_b64 vcc, exec, vcc
        sopp(S_CBRANCH_SCC0, 6),           // no lane passes: to the kill tail
        sop1(S_MOV_B64, EXEC, VCC),        // s_mov_b64 exec, vcc
        vop1(V_MOV_B32, 3, LITERAL),       // v_mov_b32 v3, 0.5
        0.5_f32.to_bits(),
        EXPORT_DONE_VM | 0xf, // exp mrt0 v3, v3, v3, v2 done vm
        0x0203_0303,
        S_ENDPGM,
        sop1(S_MOV_B64, EXEC, int(0)), // the kill tail: s_mov_b64 exec, 0
        EXPORT_DONE_VM,                // exp mrt0 (no channel) done vm
        0,
        S_ENDPGM,
    ]
}

fn word(program: &Program, id: ValueId, alpha: f32) -> u32 {
    match &program.values[id.0 as usize].kind {
        ValueKind::Constant(bits) => *bits,
        ValueKind::Attribute {
            index: 0,
            channel: 3,
            ..
        } => alpha.to_bits(),
        other => panic!("not a word this test knows: {other:?}"),
    }
}

/// One lane bit of the translated program, for a pixel whose attribute 0 has this alpha.
fn bit(program: &Program, id: ValueId, alpha: f32) -> bool {
    let bit = |id| bit(program, id, alpha);
    match &program.values[id.0 as usize].kind {
        ValueKind::Flag(flag) => *flag,
        ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        } => domain.compare(
            *mask,
            word(program, *left, alpha),
            word(program, *right, alpha),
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

/// What the pixel does: `None` when it is discarded, otherwise the alpha it exports.
fn pixel(program: &Program, alpha: f32) -> Option<f32> {
    let mut exported = None;
    for operation in &program.block {
        match operation {
            Operation::Discard { unless } if !bit(program, *unless, alpha) => return None,
            Operation::Export { values, guard, .. }
                if guard.is_none_or(|guard| bit(program, guard, alpha)) =>
            {
                let alpha_out = values[3].expect("the alpha channel");
                let ValueKind::Attribute { channel: 3, .. } =
                    program.values[alpha_out.0 as usize].kind
                else {
                    panic!("{:?}", program.values[alpha_out.0 as usize]);
                };
                exported = Some(alpha);
            }
            _ => {}
        }
    }
    exported
}

#[test]
fn a_pixel_that_passes_the_alpha_test_is_not_discarded_by_the_kill_tail() {
    let binary = support::binary(ShaderStage::Pixel, &alpha_test());
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let program = &compiled.ir;
    assert_eq!(pixel(program, 1.0), Some(1.0), "{:?}", program.block);
    assert_eq!(pixel(program, 0.25), Some(0.25));
    // 0 >= alpha: the lane takes the kill tail.
    assert_eq!(pixel(program, 0.0), None);
    assert_eq!(pixel(program, -1.0), None);
    // An unordered compare is false, so NaN passes, as on the hardware.
    assert!(pixel(program, f32::NAN).is_some_and(f32::is_nan));
    // The tail's discard is for the lanes that reach the tail: it is not unconditional.
    let discards = program
        .block
        .iter()
        .filter_map(|operation| match operation {
            Operation::Discard { unless } => Some(&program.values[unless.0 as usize].kind),
            _ => None,
        });
    for unless in discards {
        assert_ne!(*unless, ValueKind::Flag(false), "{:?}", program.block);
    }
}

/// The same test with the kill tail first reached by a pixel whose lane was already taken
/// out of EXEC: a lane that reaches a valid-mask export while off is still discarded.
#[test]
fn a_lane_that_reaches_a_valid_mask_export_while_off_is_discarded() {
    // v_cmpx_ge_f32 vcc, 0, v2 leaves EXEC holding "0 >= alpha"; the export runs for them.
    let words = [
        0xbefc_030c,
        0xc808_0300,
        0xc809_0301,
        vopc(16 + V_CMP_GE_F32, int(0), 2),
        vop1(V_MOV_B32, 3, LITERAL),
        0.5_f32.to_bits(),
        EXPORT_DONE_VM | 0xf,
        0x0203_0303,
        S_ENDPGM,
    ];
    let compiled = compile(&support::binary(ShaderStage::Pixel, &words)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    assert_eq!(pixel(&compiled.ir, 1.0), None);
    assert_eq!(pixel(&compiled.ir, -1.0), Some(-1.0));
}
