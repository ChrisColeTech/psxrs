//! The sample forms: where each opcode's address registers go in the IR, and which SPIR-V
//! sample instruction and image operands the module carries. Encodings are `llvm-mc
//! -mcpu=bonaire` output; every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{CompiledShader, SampleLevel, ShaderStage, ValueId, ValueKind, compile};
use support::{LITERAL, MIMG_UNORM, S_ENDPGM, export_x, mimg, v, vop1};

const V_MOV_B32: u32 = 385;
const IMAGE_SAMPLE: u32 = 32;
const IMAGE_SAMPLE_CL: u32 = 33;
const IMAGE_SAMPLE_D: u32 = 34;
const IMAGE_SAMPLE_L: u32 = 36;
const IMAGE_SAMPLE_B: u32 = 37;
const IMAGE_SAMPLE_LZ: u32 = 39;
const IMAGE_SAMPLE_C: u32 = 40;
const IMAGE_SAMPLE_C_LZ: u32 = 47;
const IMAGE_SAMPLE_L_O: u32 = 52;
const IMAGE_SAMPLE_LZ_O: u32 = 55;
/// `exp mrt0 v0, v1, v2, v3 done vm`.
const EXPORT_COLOR: [u32; 2] = [0xf800_180f, 0x0302_0100];
/// Image operand mask bits.
const BIAS: u32 = 1;
const LOD: u32 = 2;
const GRAD: u32 = 4;
const CONST_OFFSET: u32 = 8;

/// `v1..v7` hold 1.0..7.0 (or the bits in `replaced`), then `body`, then an export of v0.
fn words(stage: ShaderStage, replaced: &[(u32, u32)], body: &[u32]) -> Vec<u32> {
    let mut words = Vec::new();
    for register in 1..=7 {
        let bits = replaced
            .iter()
            .find(|(replaced, _)| *replaced == register)
            .map_or((register as f32).to_bits(), |(_, bits)| *bits);
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), bits]);
    }
    words.extend_from_slice(body);
    if stage == ShaderStage::Pixel {
        words.extend_from_slice(&EXPORT_COLOR);
    } else {
        words.extend_from_slice(&export_x(0));
    }
    words.push(S_ENDPGM);
    words
}

fn compiled(stage: ShaderStage, replaced: &[(u32, u32)], body: &[u32]) -> CompiledShader {
    let binary = support::binary(stage, &words(stage, replaced, body));
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled
}

fn refused(stage: ShaderStage, replaced: &[(u32, u32)], body: &[u32]) -> String {
    let binary = support::binary(stage, &words(stage, replaced, body));
    compile(&binary).expect_err("refused").to_string()
}

/// The one sample of a program: its coordinates as numbers, level, reference and offset.
type Parts = (Vec<f32>, SampleLevel, Option<f32>, Option<[i8; 3]>);

fn sample(compiled: &CompiledShader) -> Parts {
    let mut samples = compiled.ir.values.iter().filter_map(|v| match &v.kind {
        ValueKind::Sample {
            coordinates,
            level,
            compare,
            offset,
            ..
        } => Some((coordinates, level, compare, offset)),
        _ => None,
    });
    let (coordinates, level, compare, offset) = samples.next().expect("a sample");
    assert!(samples.next().is_none(), "one sample");
    let reference = compare.map(|reference| numbers(compiled, &[reference])[0]);
    let coordinates = numbers(compiled, coordinates);
    (coordinates, level.clone(), reference, *offset)
}

/// The floats the values hold; each address register holds its own number.
fn numbers(compiled: &CompiledShader, ids: &[ValueId]) -> Vec<f32> {
    ids.iter()
        .map(|id| match compiled.ir.values[id.0 as usize].kind {
            ValueKind::Constant(bits) => f32::from_bits(bits),
            ref other => panic!("not a constant: {other:?}"),
        })
        .collect()
}

/// The first instruction with this opcode, as its words.
fn instruction(module: &[u32], op: Op) -> Vec<u32> {
    let mut offset = 5;
    while offset < module.len() {
        let length = (module[offset] >> 16) as usize;
        if module[offset] as u16 == op as u16 {
            return module[offset..offset + length].to_vec();
        }
        offset += length;
    }
    panic!("no {op:?} in the module");
}

#[test]
fn the_helper_encodes_as_llvm_mc_does() {
    // image_sample_lz v[0:3], v[2:3], s[0:7], s[8:11] dmask:0xf, and the others likewise.
    let second = 0x0040_0002;
    assert_eq!(mimg(IMAGE_SAMPLE_LZ, 0xf, 0, 2), [0xf09c_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_L, 0xf, 0, 2), [0xf090_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_B, 0xf, 0, 2), [0xf094_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_D, 0xf, 0, 2), [0xf088_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_C_LZ, 1, 0, 2), [0xf0bc_0100, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_C, 1, 0, 2), [0xf0a0_0100, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_L_O, 0xf, 0, 2), [0xf0d0_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_LZ_O, 0xf, 0, 2), [0xf0dc_0f00, second]);
    assert_eq!(mimg(IMAGE_SAMPLE_CL, 0xf, 0, 2), [0xf084_0f00, second]);
}

#[test]
fn level_zero_and_explicit_level_sample_outside_a_pixel_shader() {
    let zero = compiled(ShaderStage::Vertex, &[], &mimg(IMAGE_SAMPLE_LZ, 0xf, 0, 2));
    let (coordinates, level, reference, offset) = sample(&zero);
    assert_eq!(coordinates, [2.0, 3.0]);
    assert_eq!(level, SampleLevel::Zero);
    assert_eq!((reference, offset), (None, None));
    let emitted = instruction(&zero.spirv, Op::ImageSampleExplicitLod);
    assert_eq!((emitted.len(), emitted[5]), (7, LOD));

    // image_sample_l: the level follows the coordinates.
    let lod = compiled(ShaderStage::Vertex, &[], &mimg(IMAGE_SAMPLE_L, 0xf, 0, 2));
    let (coordinates, level, ..) = sample(&lod);
    assert_eq!(coordinates, [2.0, 3.0]);
    let SampleLevel::Lod(level) = level else {
        panic!("{level:?}");
    };
    assert_eq!(numbers(&lod, &[level]), [4.0]);
    assert_eq!(instruction(&lod.spirv, Op::ImageSampleExplicitLod)[5], LOD);
}

#[test]
fn bias_comes_first_and_gradients_before_the_coordinates() {
    let bias = compiled(ShaderStage::Pixel, &[], &mimg(IMAGE_SAMPLE_B, 0xf, 0, 2));
    let (coordinates, level, ..) = sample(&bias);
    let SampleLevel::Bias(by) = level else {
        panic!("{level:?}");
    };
    assert_eq!(numbers(&bias, &[by]), [2.0]);
    assert_eq!(coordinates, [3.0, 4.0]);
    assert_eq!(
        instruction(&bias.spirv, Op::ImageSampleImplicitLod)[5],
        BIAS
    );
    // A bias needs the implicit level, which only a pixel shader has.
    let error = refused(ShaderStage::Vertex, &[], &mimg(IMAGE_SAMPLE_B, 0xf, 0, 2));
    assert!(error.contains("implicit-LOD"), "{error}");

    let gradient = compiled(ShaderStage::Vertex, &[], &mimg(IMAGE_SAMPLE_D, 0xf, 0, 2));
    let (coordinates, level, ..) = sample(&gradient);
    let SampleLevel::Gradient {
        horizontal,
        vertical,
    } = level
    else {
        panic!("{level:?}");
    };
    assert_eq!(numbers(&gradient, &horizontal), [2.0, 3.0]);
    assert_eq!(numbers(&gradient, &vertical), [4.0, 5.0]);
    assert_eq!(coordinates, [6.0, 7.0]);
    let emitted = instruction(&gradient.spirv, Op::ImageSampleExplicitLod);
    assert_eq!((emitted.len(), emitted[5]), (8, GRAD));
}

#[test]
fn a_depth_compare_reads_its_reference_before_the_coordinates() {
    let body = mimg(IMAGE_SAMPLE_C_LZ, 1, 0, 2);
    let explicit = compiled(ShaderStage::Vertex, &[], &body);
    let (coordinates, level, reference, _) = sample(&explicit);
    assert_eq!(reference, Some(2.0));
    assert_eq!(coordinates, [3.0, 4.0]);
    assert_eq!(level, SampleLevel::Zero);
    let emitted = instruction(&explicit.spirv, Op::ImageSampleDrefExplicitLod);
    assert_eq!(emitted[6], LOD);
    // image_sample_c in a pixel shader: implicit level, no image operands.
    let implicit = compiled(ShaderStage::Pixel, &[], &mimg(IMAGE_SAMPLE_C, 1, 0, 2));
    assert_eq!(
        instruction(&implicit.spirv, Op::ImageSampleDrefImplicitLod).len(),
        6
    );
    // The outcome is one number: a program that asks for four channels is refused.
    let error = refused(
        ShaderStage::Vertex,
        &[],
        &mimg(IMAGE_SAMPLE_C_LZ, 0xf, 0, 2),
    );
    assert!(error.contains("depth compare"), "{error}");
}

#[test]
fn a_packed_offset_is_a_constant_of_signed_texel_counts() {
    // v_mov_b32 v2, 0x3f01: x + 1, y - 1 (six bits each, a byte apart).
    let offset = [(2, 0x3f01)];
    let body = mimg(IMAGE_SAMPLE_L_O, 0xf, 0, 2);
    let moved = compiled(ShaderStage::Vertex, &offset, &body);
    let (coordinates, level, _, by) = sample(&moved);
    assert_eq!(by, Some([1, -1, 0]));
    assert_eq!(coordinates, [3.0, 4.0]);
    let SampleLevel::Lod(level) = level else {
        panic!("{level:?}");
    };
    assert_eq!(numbers(&moved, &[level]), [5.0]);
    let emitted = instruction(&moved.spirv, Op::ImageSampleExplicitLod);
    assert_eq!((emitted.len(), emitted[5]), (8, LOD | CONST_OFFSET));
    let constant = instruction(&moved.spirv, Op::ConstantComposite);
    assert_eq!(constant.len(), 5, "two counts");

    let zero = compiled(
        ShaderStage::Vertex,
        &offset,
        &mimg(IMAGE_SAMPLE_LZ_O, 0xf, 0, 2),
    );
    assert_eq!(sample(&zero).3, Some([1, -1, 0]));
    // An offset the program computes cannot be a module constant: v_mov_b32 v2, v0.
    let mut body = vec![vop1(V_MOV_B32, 2, v(0))];
    body.extend_from_slice(&mimg(IMAGE_SAMPLE_LZ_O, 0xf, 0, 2));
    let error = refused(ShaderStage::Vertex, &[], &body);
    assert!(error.contains("texel offset is computed"), "{error}");
}

#[test]
fn forms_without_a_rule_are_refused_by_name() {
    let clamp = refused(ShaderStage::Pixel, &[], &mimg(IMAGE_SAMPLE_CL, 0xf, 0, 2));
    assert!(clamp.contains("has no gfx7 rule"), "{clamp}");
    let body = mimg(IMAGE_SAMPLE, 0xf, MIMG_UNORM, 2);
    let unorm = refused(ShaderStage::Pixel, &[], &body);
    assert!(unorm.contains("unorm"), "{unorm}");
}
