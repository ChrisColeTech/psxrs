//! Two things a draw module must keep where SPIR-V lets them be, which First Light's
//! programs did not and the NVIDIA driver died on some seconds later
//! (docs/waves/FLWIN.md A4): a value made in a block entered only where a lane runs
//! (`backend/spirv/guarded.rs`) is used only there, and an input variable is a global.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashMap;

use rspirv::dr::{Module, Operand};
use rspirv::spirv::{BuiltIn, Decoration, Op};
use shader::{ShaderRegisters, ShaderStage, compile};
use support::{COPY_USER_DATA, EXEC, LITERAL, PERSPECTIVE_CENTER, S_ENDPGM, VCC};
use support::{int, mimg, sop1, v, vop1, vop2, vopc};

const V_ADD_F32: u32 = 259;
const V_AND_B32: u32 = 283;
const V_CVT_F32_U32: u32 = 390;
const V_CMP_LT_F32: u32 = 1;
const S_MOV_B64: u32 = 4;
const S_AND_SAVEEXEC_B64: u32 = 36;
const IMAGE_SAMPLE_LZ: u32 = 39;
/// The pixel input bit of the face (`PS_INPUT_FRONT_FACE_BIT`).
const FRONT_FACE: u32 = 1 << 12;

/// `if (0 < attr0.w) v[0:3] = sample_lz(attr0.xy); mrt0 = (v0, v1, v2, attr0.x + attr0.y)`:
/// the sample runs under a narrowed EXEC, and its coordinates are read as floats again after.
fn sample_under_a_mask() -> Vec<u32> {
    let mut words = vec![
        0xbefc_030c,                    // s_mov_b32 m0, s12
        0xc810_0000,                    // v_interp_p1_f32 v4, v0, attr0.x
        0xc811_0001,                    // v_interp_p2_f32 v4, v1, attr0.x
        0xc814_0100,                    // v_interp_p1_f32 v5, v0, attr0.y
        0xc815_0101,                    // v_interp_p2_f32 v5, v1, attr0.y
        0xc818_0300,                    // v_interp_p1_f32 v6, v0, attr0.w
        0xc819_0301,                    // v_interp_p2_f32 v6, v1, attr0.w
        vop2(V_AND_B32, 4, LITERAL, 4), // v_and_b32 v4, 0x7fffffff, v4: a word, no float yet
        0x7fff_ffff,
        vopc(V_CMP_LT_F32, int(0), 6),     // v_cmp_lt_f32 vcc, 0, v6
        sop1(S_AND_SAVEEXEC_B64, 14, VCC), // s_and_saveexec_b64 s14, vcc
    ];
    words.extend_from_slice(&mimg(IMAGE_SAMPLE_LZ, 15, 0, 4));
    words.extend_from_slice(&[
        sop1(S_MOV_B64, EXEC, 14),   // s_mov_b64 exec, s14
        vop2(V_ADD_F32, 7, v(4), 5), // v_add_f32 v7, v4, v5
        0xf800_180f,                 // exp mrt0 v0, v1, v2, v7 done vm
        0x0702_0100,
        S_ENDPGM,
    ]);
    words
}

/// An id, the block that uses it, and the instruction that does.
type Use = (u32, u32, Op);

/// The block each id is made in, and every use of an id.
fn placed(module: &Module) -> (HashMap<u32, u32>, Vec<Use>) {
    let (mut made, mut uses) = (HashMap::new(), Vec::new());
    for block in module.functions.iter().flat_map(|it| it.blocks.iter()) {
        let label = block
            .label
            .as_ref()
            .and_then(|it| it.result_id)
            .expect("a label");
        for it in &block.instructions {
            if let Some(id) = it.result_id {
                made.insert(id, label);
            }
            for operand in &it.operands {
                if let Operand::IdRef(id) = operand {
                    uses.push((*id, label, it.class.opcode));
                }
            }
        }
    }
    (made, uses)
}

#[test]
fn a_value_made_where_a_lane_runs_is_not_used_after_that_block() {
    let binary = support::binary(ShaderStage::Pixel, &sample_under_a_mask());
    let compiled = compile(&binary).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let module = rspirv::dr::load_words(&compiled.spirv).expect("a module");
    // The blocks entered by one side of a branch that names its merge block.
    let mut guarded = Vec::new();
    for block in module.functions.iter().flat_map(|it| it.blocks.iter()) {
        let [.., merge, branch] = block.instructions.as_slice() else {
            continue;
        };
        if (merge.class.opcode, branch.class.opcode) == (Op::SelectionMerge, Op::BranchConditional)
        {
            let after = &merge.operands[0];
            guarded.extend(
                branch.operands[1..3]
                    .iter()
                    .filter(|it| *it != after)
                    .cloned(),
            );
        }
    }
    let guarded: Vec<u32> = guarded.iter().filter_map(Operand::id_ref_any).collect();
    assert!(!guarded.is_empty(), "the sample is in a block of its own");
    let (made, uses) = placed(&module);
    for (id, user, opcode) in uses {
        let Some(block) = made.get(&id).filter(|block| guarded.contains(block)) else {
            continue;
        };
        // What the block found leaves it through the merge block's phi.
        assert!(
            user == *block || opcode == Op::Phi,
            "{id} of block {block} is used in {user}"
        );
    }
}

#[test]
fn the_face_is_one_input_variable_outside_the_function() {
    // `mrt0 = float(face)` in every channel; the face is the first register after the
    // barycentric pair.
    let words = [
        vop1(V_CVT_F32_U32, 3, v(2)),
        vop2(V_ADD_F32, 4, v(3), 3),
        0xf800_180f,
        0x0403_0403,
        S_ENDPGM,
    ];
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    let inputs = PERSPECTIVE_CENTER | FRONT_FACE;
    binary.registers = ShaderRegisters::graphics(COPY_USER_DATA.to_vec(), inputs);
    let compiled = compile(&binary).expect("compiles");
    support::spirv_val(&compiled.spirv);
    let module = rspirv::dr::load_words(&compiled.spirv).expect("a module");
    let face = Operand::BuiltIn(BuiltIn::FrontFacing);
    let decorated: Vec<u32> = (module.annotations.iter())
        .filter(|it| it.operands.get(1) == Some(&Operand::Decoration(Decoration::BuiltIn)))
        .filter(|it| it.operands.get(2) == Some(&face))
        .filter_map(|it| it.operands[0].id_ref_any())
        .collect();
    assert_eq!(decorated.len(), 1, "one variable for the face");
    let global = |id: &u32| {
        let globals = &module.types_global_values;
        globals
            .iter()
            .any(|it| it.class.opcode == Op::Variable && it.result_id == Some(*id))
    };
    assert!(
        decorated.iter().all(global),
        "declared outside the function"
    );
}
