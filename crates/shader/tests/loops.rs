//! Loops: a backward branch becomes an IR loop with its variables, and a structured SPIR-V
//! loop that `spirv-val` accepts. Instruction words come from the helpers in `support`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    CompiledShader, Generation, Program, ShaderStage, ValueId, ValueKind, ValueType, compile,
    disassemble, natural_loops, verify,
};
use support::{
    EXEC, LITERAL, S_ENDPGM, export_x, int, sop1, sop2, sopc, sopp, v, vop1, vop2, vopc,
};

const S_MOV_B32: u32 = 3;
const S_MOV_B64: u32 = 4;
const S_ADD_I32: u32 = 2;
const S_CMP_LT_I32: u32 = 4;
const S_BRANCH: u32 = 2;
const S_CBRANCH_SCC0: u32 = 4;
const S_CBRANCH_SCC1: u32 = 5;
const S_CBRANCH_EXECZ: u32 = 8;
const V_ADD_F32: u32 = 259;
const V_ADD_I32: u32 = 293;
const V_CMPX_LT_I32: u32 = 145;
const OP_LOOP_MERGE: u32 = 246;

/// `v1 = 1.0; v2 = 4; v3 = 0.0`, then `body`, then `exp param0 v3.x; s_endpgm`.
fn program(body: &[u32]) -> Vec<u32> {
    let mut words = Vec::new();
    for (register, value) in [(1, 1.0_f32.to_bits()), (2, 4), (3, 0)] {
        words.extend_from_slice(&[vop1(385, register, LITERAL), value]);
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    words
}

fn compiled(body: &[u32]) -> CompiledShader {
    let compiled =
        compile(&support::binary(ShaderStage::Vertex, &program(body))).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    verify(&compiled.ir).expect("the IR with its loops is well formed");
    compiled
}

fn loop_merges(module: &[u32]) -> usize {
    let (mut at, mut count) = (5, 0);
    while let Some(word) = module.get(at) {
        count += usize::from(word & 0xffff == OP_LOOP_MERGE);
        at += (word >> 16).max(1) as usize;
    }
    count
}

fn carried(program: &Program, ty: ValueType) -> usize {
    let is = |id: &ValueId| program.values[id.0 as usize].ty == ty;
    let variables = program.loops.iter().flat_map(|repeated| &repeated.carried);
    variables.filter(|carry| is(&carry.variable)).count()
}

/// `s20 = 0; do { v3 += v1; s20 += 1 } while (s20 < 4)`.
fn counted() -> Vec<u32> {
    vec![
        sop1(S_MOV_B32, 20, int(0)),
        vop2(V_ADD_F32, 3, v(3), 1),
        sop2(S_ADD_I32, 20, 20, int(1)),
        sopc(S_CMP_LT_I32, 20, int(4)),
        sopp(S_CBRANCH_SCC1, 0xfffc),
    ]
}

#[test]
fn a_counted_loop_carries_the_registers_its_body_changes() {
    let compiled = compiled(&counted());
    let [repeated] = compiled.ir.loops.as_slice() else {
        panic!("{:?}", compiled.ir.loops);
    };
    // The lane's predicate is a bit; v3 and s20 are words. SCC held nothing before the
    // loop, so there is nothing to carry.
    assert_eq!(carried(&compiled.ir, ValueType::Bool), 1);
    assert_eq!(carried(&compiled.ir, ValueType::U32), 2);
    for carry in &repeated.carried {
        assert_eq!(
            compiled.ir.values[carry.variable.0 as usize].kind,
            ValueKind::Carried
        );
        assert!(
            carry.initial.0 < repeated.values.start,
            "set before the loop"
        );
        assert!(repeated.values.contains(&carry.next.0), "changed inside it");
    }
    // The export after the loop reads what the last iteration left in v3. The lane that
    // falls out of the loop was on in that iteration, so it reads the sum itself (the loop
    // variable plus v1), not the select that keeps the old value for a lane that was off.
    let shader::Operation::Export { values, .. } = &compiled.ir.block[0] else {
        panic!("{:?}", compiled.ir.block);
    };
    let exported = values[0].expect("x");
    assert!(repeated.values.contains(&exported.0));
    let ValueKind::Binary { left, .. } = compiled.ir.values[exported.0 as usize].kind else {
        panic!("{:?}", compiled.ir.values[exported.0 as usize]);
    };
    assert_eq!(compiled.ir.values[left.0 as usize].kind, ValueKind::Carried);
    assert_eq!(loop_merges(&compiled.spirv), 1);
}

#[test]
fn a_loop_that_ends_when_exec_clears_and_breaks_forward_is_one_loop() {
    // s24 = exec; while (v2' < v2, by cmpx) { v3 += v1; counter += 1 }; exec = s24
    let body = [
        vop1(385, 4, int(0)),
        sop1(S_MOV_B64, 24, EXEC),
        vopc(V_CMPX_LT_I32, v(4), 2),
        sopp(S_CBRANCH_EXECZ, 3),
        vop2(V_ADD_F32, 3, v(3), 1),
        vop2(V_ADD_I32, 4, int(1), 4),
        sopp(S_BRANCH, 0xfffb),
        sop1(S_MOV_B64, EXEC, 24),
    ];
    let compiled = compiled(&body);
    assert_eq!(compiled.ir.loops.len(), 1);
    // The predicate and EXEC; VCC held nothing before the loop.
    assert_eq!(carried(&compiled.ir, ValueType::Bool), 2);
    assert_eq!(loop_merges(&compiled.spirv), 1);
}

#[test]
fn a_loop_inside_a_loop_nests() {
    let mut body = vec![sop1(S_MOV_B32, 21, int(0))];
    body.extend_from_slice(&counted());
    body.extend_from_slice(&[
        sop2(S_ADD_I32, 21, 21, int(1)),
        sopc(S_CMP_LT_I32, 21, int(3)),
        sopp(S_CBRANCH_SCC1, 0xfff8),
    ]);
    let compiled = compiled(&body);
    let [inner, outer] = compiled.ir.loops.as_slice() else {
        panic!("{:?}", compiled.ir.loops);
    };
    assert!(outer.values.start < inner.values.start && inner.values.end <= outer.values.end);
    assert_eq!(loop_merges(&compiled.spirv), 2);
}

fn shape(body: &[u32]) -> Result<usize, &'static str> {
    let code = support::bytes(&program(body));
    let instructions = disassemble(Generation::Gfx7, &code).expect("decodes");
    natural_loops(&instructions).map_err(|refusal| refusal.reason)
}

#[test]
fn loops_are_counted_and_the_shapes_not_translated_are_named() {
    let nop = sopp(0, 0);
    assert_eq!(shape(&counted()), Ok(1));
    assert_eq!(shape(&[nop]), Ok(0));
    // Two backward branches whose stretches cross.
    let crossing = [
        nop,
        nop,
        sopp(S_CBRANCH_SCC0, 0xfffd),
        nop,
        sopp(S_CBRANCH_SCC0, 0xfffc),
    ];
    assert!(
        shape(&crossing)
            .expect_err("crossing")
            .contains("overlapping")
    );
    // A branch from before the loop to a block inside it that leaves again.
    let entered = [
        sopp(S_CBRANCH_SCC0, 2),
        sopp(S_CBRANCH_SCC1, 2),
        sopp(S_BRANCH, 2),
        sopp(S_BRANCH, 1),
        sopp(S_CBRANCH_SCC1, 0xfffc),
    ];
    assert!(
        shape(&entered)
            .expect_err("entered")
            .contains("second entry")
    );
    let error = compile(&support::binary(ShaderStage::Vertex, &program(&entered)));
    let message = error.expect_err("refused").to_string();
    assert!(
        message.contains("s_cbranch_scc0: a branch into the middle"),
        "{message}"
    );
}
