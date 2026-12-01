//! `ds_swizzle_b32` under a lane mask: a write under EXEC keeps the register's old value for
//! the lanes that are off, and a read by a lane that is on sees what was written. The quad
//! difference is recognised through that, and a read under a mask that does not imply the
//! writer's is not. Every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{CompiledShader, ShaderStage, ValueKind, compile};
use support::{EXEC, LITERAL, S_ENDPGM, int, sop1, v, vop1, vop2, vopc};

const S_NOT_B64: u32 = 8;
const V_MOV_B32: u32 = 385;
const V_CMPX_LT_I32: u32 = 145;
const V_ADD_F32: u32 = 259;
const V_SUB_F32: u32 = 260;
const ORIGIN: u16 = 0x8000;
const RIGHT: u16 = 0x8055;
/// `s_mov_b32 m0, s12`, then `v2` = attribute 0's x through the `v_interp` pair.
const ATTRIBUTE: [u32; 3] = [0xbefc_030c, 0xc808_0000, 0xc809_0001];
/// `exp mrt0 v0, v0, v0, v0 done vm` with only channel x enabled.
const EXPORT_X: [u32; 2] = [0xf800_1801, 0];
const UNUSED: &str = "used outside a difference of two quad lanes";

fn swizzle(destination: u32, source: u32, pattern: u16) -> [u32; 2] {
    [0xd8d4_0000 | u32::from(pattern), destination << 24 | source]
}

/// A pixel program: v2 is an attribute, the registers in `old` hold 7.0, EXEC becomes
/// `0 < v2` (as integers), then `body`, then v0 is exported.
fn pixel(old: &[u32], body: &[u32]) -> Vec<u32> {
    let mut words = ATTRIBUTE.to_vec();
    for register in old {
        words.extend_from_slice(&[vop1(V_MOV_B32, *register, LITERAL), 7.0_f32.to_bits()]);
    }
    words.push(vopc(V_CMPX_LT_I32, int(0), 2));
    words.extend_from_slice(body);
    words.extend_from_slice(&EXPORT_X);
    words.push(S_ENDPGM);
    words
}

/// `v8` and `v9` = the right and the first lane of v2.
fn broadcasts() -> Vec<u32> {
    let mut body = swizzle(8, 2, RIGHT).to_vec();
    body.extend_from_slice(&swizzle(9, 2, ORIGIN));
    body
}

fn compiled(old: &[u32], body: &[u32]) -> CompiledShader {
    let binary = support::binary(ShaderStage::Pixel, &pixel(old, body));
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled
}

fn count(module: &[u32], op: Op) -> usize {
    let (mut offset, mut found) = (5, 0);
    while offset < module.len() {
        found += usize::from(module[offset] as u16 == op as u16);
        offset += (module[offset] >> 16).max(1) as usize;
    }
    found
}

fn differences(compiled: &CompiledShader) -> usize {
    let is = |value: &&shader::Value| matches!(value.kind, ValueKind::QuadDifference { .. });
    compiled.ir.values.iter().filter(is).count()
}

#[test]
fn broadcasts_written_under_a_mask_difference_under_the_same_mask() {
    // v0, v8 and v9 hold older values, so each write keeps the old value for a lane that is
    // off; the subtraction under the same EXEC still reads the two broadcasts.
    let mut body = broadcasts();
    body.push(vop2(V_SUB_F32, 0, v(8), 9));
    let masked = compiled(&[0, 8, 9], &body);
    assert_eq!(differences(&masked), 1);
    assert_eq!(count(&masked.spirv, Op::DPdxCoarse), 1);
    assert_eq!(count(&masked.spirv, Op::FSub), 0);
    // The export runs under that EXEC too, so it reads the derivative itself and the select
    // that keeps the old v0 for a lane that is off is dead.
    assert_eq!(count(&masked.spirv, Op::Select), 0);
}

#[test]
fn a_lane_on_under_a_narrower_mask_reads_what_the_wider_one_wrote() {
    // EXEC is narrowed again (`1 < v2`) before the subtraction: a lane on there was on at
    // the swizzles.
    let mut body = broadcasts();
    body.push(vopc(V_CMPX_LT_I32, int(1), 2));
    body.push(vop2(V_SUB_F32, 0, v(8), 9));
    let narrowed = compiled(&[0, 8, 9], &body);
    assert_eq!(differences(&narrowed), 1);
    assert_eq!(count(&narrowed.spirv, Op::FSub), 0);
}

#[test]
fn a_read_under_a_mask_that_does_not_imply_the_writers_is_refused() {
    // `s_not_b64 exec, exec`: the lanes that subtract are the ones the swizzles skipped.
    let mut body = broadcasts();
    body.push(sop1(S_NOT_B64, EXEC, EXEC));
    body.push(vop2(V_SUB_F32, 0, v(8), 9));
    let binary = support::binary(ShaderStage::Pixel, &pixel(&[0, 8, 9], &body));
    let error = compile(&binary).expect_err("refused").to_string();
    assert!(error.contains(UNUSED), "{error}");
}

#[test]
fn a_register_first_written_by_a_swizzle_keeps_no_broadcast_once_overwritten() {
    // v8 and v9 were never written. The difference goes back into v8 under the same EXEC,
    // and v8 is then read with EXEC inverted: those lanes see 0, not the broadcast.
    let mut body = broadcasts();
    body.push(vop2(V_SUB_F32, 8, v(8), 9));
    body.push(sop1(S_NOT_B64, EXEC, EXEC));
    body.push(vop2(V_ADD_F32, 0, v(8), 8));
    let compiled = compiled(&[0], &body);
    assert_eq!(differences(&compiled), 1);
    assert_eq!(count(&compiled.spirv, Op::DPdxCoarse), 1);
    let zero = ValueKind::Constant(0);
    let holds_zero = compiled.ir.values.iter().any(|value| match value.kind {
        ValueKind::Select { if_false, .. } => compiled.ir.values[if_false.0 as usize].kind == zero,
        _ => false,
    });
    assert!(holds_zero, "the skipped lanes of v8 read as 0");
}
