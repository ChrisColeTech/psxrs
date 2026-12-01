//! `ds_swizzle_b32`: a broadcast of one lane of the pixel quad, and the difference of two
//! broadcasts as a coarse derivative. Encodings are `llvm-mc -mcpu=bonaire` output; every
//! module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::{Capability, Op};
use shader::{
    Class, CompiledShader, Control, Generation, Operand, ShaderStage, ValueKind, compile,
    disassemble, has_translation,
};
use support::{S_ENDPGM, export_x, v, vop2};

const V_ADD_F32: u32 = 259;
const V_SUB_F32: u32 = 260;
const ORIGIN: u16 = 0x8000;
const RIGHT: u16 = 0x8055;
const BELOW: u16 = 0x80aa;
/// `s_mov_b32 m0, s12`, then `v2` = attribute 0's x through the `v_interp` pair.
const ATTRIBUTE: [u32; 3] = [0xbefc_030c, 0xc808_0000, 0xc809_0001];
/// `exp mrt0 v0, v0, v0, v0 done vm` with only channel x enabled.
const EXPORT_X: [u32; 2] = [0xf800_1801, 0];

/// `ds_swizzle_b32 v[destination], v[source] offset:pattern`.
fn swizzle(destination: u32, source: u32, pattern: u16) -> [u32; 2] {
    [0xd8d4_0000 | u32::from(pattern), destination << 24 | source]
}

/// A pixel program: v2 is an attribute, `body`, then v0 is exported.
fn pixel(body: &[u32]) -> Vec<u32> {
    let mut words = ATTRIBUTE.to_vec();
    words.extend_from_slice(body);
    words.extend_from_slice(&EXPORT_X);
    words.push(S_ENDPGM);
    words
}

/// `v0 = swizzle(v2, left) <op> swizzle(v[source], right)`.
fn pair(op: u32, left: u16, right: u16, source: u32) -> Vec<u32> {
    let mut body = swizzle(8, 2, left).to_vec();
    body.extend_from_slice(&swizzle(9, source, right));
    body.push(vop2(op, 0, v(8), 9));
    body
}

fn compiled(body: &[u32]) -> CompiledShader {
    let compiled = compile(&support::binary(ShaderStage::Pixel, &pixel(body))).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled
}

fn refused(stage: ShaderStage, words: &[u32]) -> String {
    compile(&support::binary(stage, words))
        .expect_err("refused")
        .to_string()
}

/// The operand words of every instruction with this opcode.
fn instructions(module: &[u32], op: Op) -> Vec<Vec<u32>> {
    let (mut offset, mut found) = (5, Vec::new());
    while offset < module.len() {
        let length = (module[offset] >> 16).max(1) as usize;
        if module[offset] as u16 == op as u16 {
            found.push(module[offset + 1..offset + length].to_vec());
        }
        offset += length;
    }
    found
}

/// The one quad difference of a program: whether it is vertical, and what it differences.
fn difference(compiled: &CompiledShader) -> (bool, &ValueKind) {
    let mut found = compiled
        .ir
        .values
        .iter()
        .filter_map(|value| match value.kind {
            ValueKind::QuadDifference { value, vertical } => Some((vertical, value)),
            _ => None,
        });
    let (vertical, value) = found.next().expect("a quad difference");
    assert!(found.next().is_none(), "one quad difference");
    (vertical, &compiled.ir.values[value.0 as usize].kind)
}

#[test]
fn the_helper_encodes_as_llvm_mc_does_and_the_pattern_is_decoded() {
    // ds_swizzle_b32 v8, v2 offset:swizzle(QUAD_PERM,1,1,1,1), and lanes 0 and 2 likewise.
    assert_eq!(swizzle(8, 2, RIGHT), [0xd8d4_8055, 0x0800_0002]);
    assert_eq!(swizzle(9, 2, ORIGIN), [0xd8d4_8000, 0x0900_0002]);
    assert_eq!(swizzle(10, 2, BELOW), [0xd8d4_80aa, 0x0a00_0002]);
    // v_sub_f32 v0, v8, v9
    assert_eq!(vop2(V_SUB_F32, 0, v(8), 9), 0x0800_1308);
    let code = support::bytes(&swizzle(10, 2, BELOW));
    let decoded = disassemble(Generation::Gfx7, &code).expect("decodes");
    let [instruction] = decoded.as_slice() else {
        panic!("{decoded:?}");
    };
    assert_eq!(instruction.class, Class::Ds);
    assert_eq!(instruction.mnemonic(), "ds_swizzle_b32");
    assert_eq!(instruction.destination, Operand::Vgpr(10));
    assert_eq!(instruction.sources[0], Operand::Vgpr(2));
    assert_eq!(instruction.control, Control::Immediate(BELOW));
    assert!(has_translation(instruction));
}

#[test]
fn the_right_lane_minus_the_first_is_a_coarse_horizontal_derivative() {
    let compiled = compiled(&pair(V_SUB_F32, RIGHT, ORIGIN, 2));
    let (vertical, source) = difference(&compiled);
    assert!(!vertical);
    assert!(
        matches!(
            source,
            ValueKind::Attribute {
                index: 0,
                channel: 0,
                ..
            }
        ),
        "{source:?}"
    );
    let module = &compiled.spirv;
    assert_eq!(instructions(module, Op::DPdxCoarse).len(), 1);
    assert!(instructions(module, Op::DPdyCoarse).is_empty());
    // No subtraction is left: the two broadcasts are dead.
    assert!(instructions(module, Op::FSub).is_empty());
    let capabilities = instructions(module, Op::Capability);
    assert!(capabilities.contains(&vec![Capability::DerivativeControl as u32]));
}

#[test]
fn the_lane_below_minus_the_first_is_a_coarse_vertical_derivative() {
    // Both differences of one value, added: the capability is declared once.
    let mut body = pair(V_SUB_F32, BELOW, ORIGIN, 2);
    body.extend_from_slice(&swizzle(10, 2, RIGHT));
    body.push(vop2(V_SUB_F32, 1, v(10), 9));
    body.push(vop2(V_ADD_F32, 0, v(0), 1));
    let compiled = compiled(&body);
    let module = &compiled.spirv;
    let (across, down) = (Op::DPdxCoarse, Op::DPdyCoarse);
    assert_eq!(instructions(module, down).len(), 1);
    assert_eq!(instructions(module, across).len(), 1);
    // Both take the same float: the attribute channel.
    assert_eq!(
        instructions(module, down)[0][2],
        instructions(module, across)[0][2]
    );
    let control = vec![Capability::DerivativeControl as u32];
    let capabilities = instructions(module, Op::Capability);
    assert_eq!(capabilities.iter().filter(|c| **c == control).count(), 1);
    assert_eq!(directions(&compiled), [true, false]);
}

/// Whether each quad difference of a program is vertical, in program order.
fn directions(compiled: &CompiledShader) -> Vec<bool> {
    let values = compiled.ir.values.iter();
    values
        .filter_map(|value| match value.kind {
            ValueKind::QuadDifference { vertical, .. } => Some(vertical),
            _ => None,
        })
        .collect()
}

#[test]
fn a_broadcast_used_any_other_way_is_refused_by_name() {
    let unused = "used outside a difference of two quad lanes";
    // The first lane minus the right one, a sum, and broadcasts of two different values.
    let reversed = refused(
        ShaderStage::Pixel,
        &pixel(&pair(V_SUB_F32, ORIGIN, RIGHT, 2)),
    );
    assert!(reversed.contains(unused), "{reversed}");
    let sum = refused(
        ShaderStage::Pixel,
        &pixel(&pair(V_ADD_F32, RIGHT, ORIGIN, 2)),
    );
    assert!(sum.contains(unused), "{sum}");
    let mut body = vec![vop2(V_ADD_F32, 3, v(2), 2)];
    body.extend_from_slice(&pair(V_SUB_F32, RIGHT, ORIGIN, 3));
    let apart = refused(ShaderStage::Pixel, &pixel(&body));
    assert!(apart.contains(unused), "{apart}");
}

#[test]
fn other_patterns_and_other_stages_are_refused_by_name() {
    // swizzle(QUAD_PERM,1,0,3,2), a swap inside each row, and swizzle(SWAP,1).
    for pattern in [0x80b1_u16, 0x041f, 0xc055] {
        let mut body = swizzle(8, 2, pattern).to_vec();
        body.push(vop2(V_ADD_F32, 0, v(8), 8));
        let error = refused(ShaderStage::Pixel, &pixel(&body));
        let named = format!("ds_swizzle_b32: pattern 0x{pattern:04x} is not a broadcast");
        assert!(error.contains(&named), "{error}");
        assert!(error.contains("field swizzle pattern"), "{error}");
    }
    // A vertex program has no pixel quad: v0 is the vertex index.
    let mut words = swizzle(8, 0, RIGHT).to_vec();
    words.extend_from_slice(&export_x(8));
    words.push(S_ENDPGM);
    let error = refused(ShaderStage::Vertex, &words);
    assert!(
        error.contains("ds_swizzle_b32: a quad read outside a pixel shader"),
        "{error}"
    );
}
