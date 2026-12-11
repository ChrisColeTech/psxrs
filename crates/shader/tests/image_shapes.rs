//! Texel reads, the shape a T# gives an image, and the cube instructions. Encodings are
//! `llvm-mc -mcpu=bonaire` output; every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{
    CompiledShader, ImageShape, Operation, ShaderBinary, ShaderStage, ValueKind, compile,
};
use support::{LITERAL, MIMG_DA, S_ENDPGM, export_x, mimg, v, vop1, vop3};

const V_MOV_B32: u32 = 385;
const V_CUBEID_F32: u32 = 324;
const V_CUBESC_F32: u32 = 325;
const V_CUBETC_F32: u32 = 326;
const V_CUBEMA_F32: u32 = 327;
const IMAGE_SAMPLE_LZ: u32 = 39;
/// `image_load v[0:3], v[2:3], s[0:7] dmask:0xf unorm`.
const IMAGE_LOAD: [u32; 2] = [0xf000_1f00, 0x0000_0002];
/// `image_load_mip v[0:3], v[2:4], s[0:7] dmask:0xf unorm`.
const IMAGE_LOAD_MIP: [u32; 2] = [0xf004_1f00, 0x0000_0002];
/// T# word 3 holds the type in its top four bits.
const TYPE_WORD: usize = 3;
const TYPE_SHIFT: u32 = 28;

/// A vertex program: `v1..v7` hold `values`, then `body`, then `exp param0 v[exported].x`.
fn binary(values: [u32; 7], body: &[u32], exported: u32) -> ShaderBinary {
    let mut words = Vec::new();
    for (register, bits) in (1..).zip(values) {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), bits]);
    }
    words.extend_from_slice(body);
    words.extend_from_slice(&export_x(exported));
    words.push(S_ENDPGM);
    support::binary(ShaderStage::Vertex, &words)
}

fn validated(binary: &ShaderBinary) -> CompiledShader {
    let compiled = compile(binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled
}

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

fn constants(compiled: &CompiledShader, ids: &[shader::ValueId]) -> Vec<u32> {
    ids.iter()
        .map(|id| match compiled.ir.values[id.0 as usize].kind {
            ValueKind::Constant(bits) => bits,
            ref other => panic!("not a constant: {other:?}"),
        })
        .collect()
}

fn read(compiled: &CompiledShader) -> &ValueKind {
    let reads =
        |kind: &&ValueKind| matches!(kind, ValueKind::Sample { .. } | ValueKind::Texel { .. });
    let mut found = compiled.ir.values.iter().map(|v| &v.kind).filter(reads);
    let first = found.next().expect("an image read");
    assert!(found.next().is_none(), "one image read");
    first
}

#[test]
fn image_load_fetches_a_texel_by_integer_coordinates() {
    let values = [1, 2, 3, 4, 5, 6, 7];
    let base = validated(&binary(values, &IMAGE_LOAD, 0));
    let ValueKind::Texel {
        coordinates, lod, ..
    } = read(&base)
    else {
        panic!("{:?}", read(&base));
    };
    assert_eq!(constants(&base, coordinates), [2, 3]);
    assert_eq!(*lod, None);
    assert!(base.resources.samplers.is_empty(), "a load has no sampler");
    // OpImageFetch result-type result image coordinate Lod <level>
    assert_eq!(instruction(&base.spirv, Op::ImageFetch).len(), 7);

    let mip = validated(&binary(values, &IMAGE_LOAD_MIP, 0));
    let ValueKind::Texel {
        coordinates, lod, ..
    } = read(&mip)
    else {
        panic!("{:?}", read(&mip));
    };
    assert_eq!(constants(&mip, coordinates), [2, 3]);
    assert_eq!(constants(&mip, &[lod.expect("a level")]), [4]);
}

#[test]
fn the_type_field_of_the_descriptor_gives_the_shape() {
    let floats = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].map(f32::to_bits);
    let sample = mimg(IMAGE_SAMPLE_LZ, 0xf, 0, 2);
    let typed = |kind: u32, body: &[u32]| {
        let mut binary = binary(floats, body, 0);
        binary.registers.user_sgprs[TYPE_WORD] = kind << TYPE_SHIFT;
        binary
    };
    // (type, shape, coordinates, OpTypeImage dimension, arrayed): 1D, 2D, 3D, cube, 2D array.
    for (kind, shape, count, dimension, arrayed) in [
        (8, ImageShape::Line, 1, 0, 0),
        (9, ImageShape::Plane, 2, 1, 0),
        (10, ImageShape::Volume, 3, 2, 0),
        (11, ImageShape::Layers, 3, 1, 1),
        (13, ImageShape::Layers, 3, 1, 1),
    ] {
        let compiled = validated(&typed(kind, &sample));
        let ValueKind::Sample { coordinates, .. } = read(&compiled) else {
            panic!();
        };
        assert_eq!(coordinates.len(), count, "type {kind}");
        assert_eq!(compiled.resources.images[0].shape, shape, "type {kind}");
        let image = instruction(&compiled.spirv, Op::TypeImage);
        assert_eq!((image[3], image[5]), (dimension, arrayed), "type {kind}");
    }
    // A cube's faces are fetched as layers too.
    let load = validated(&typed(11, &IMAGE_LOAD));
    let ValueKind::Texel { coordinates, .. } = read(&load) else {
        panic!();
    };
    assert_eq!(coordinates.len(), 3);
    // 2D MSAA (14) has no rule and is refused with its type.
    let error = compile(&typed(14, &sample))
        .expect_err("2D MSAA")
        .to_string();
    assert!(error.contains("has type 14"), "{error}");
}

#[test]
fn without_a_descriptor_the_instruction_says_whether_it_addresses_layers() {
    let floats = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].map(f32::to_bits);
    let assumed = |body: &[u32]| {
        let mut binary = binary(floats, body, 0);
        binary.registers.assume_2d_images = true;
        validated(&binary)
    };
    let shape = |compiled: &CompiledShader| compiled.resources.images[0].shape;
    let plain = assumed(&mimg(IMAGE_SAMPLE_LZ, 0xf, 0, 2));
    assert_eq!(shape(&plain), ImageShape::Plane);
    let array = assumed(&mimg(IMAGE_SAMPLE_LZ, 0xf, MIMG_DA, 2));
    assert_eq!(shape(&array), ImageShape::Layers);
    // v_cubeid_f32 v7, v1, v2, v3; image_sample_lz v[0:3], v[5:7]: the third coordinate is
    // a face number, so the image is a cube addressed by face.
    let mut body = vop3(V_CUBEID_F32, 7, [v(1), v(2), v(3)], [0, 0]).to_vec();
    body.extend_from_slice(&mimg(IMAGE_SAMPLE_LZ, 0xf, 0, 5));
    let cube = assumed(&body);
    assert_eq!(shape(&cube), ImageShape::Layers);
    let ValueKind::Sample { coordinates, .. } = read(&cube) else {
        panic!();
    };
    // The direction (1, 2, 3) points at +z: face 4.
    let expected = [5.0_f32, 6.0, 4.0].map(f32::to_bits);
    assert_eq!(constants(&cube, coordinates), expected);
}

/// The folded result of a cube instruction on the direction (x, y, z).
fn cube(opcode: u32, [x, y, z]: [f32; 3]) -> f32 {
    let values = [x, y, z, 0.0, 0.0, 0.0, 0.0].map(f32::to_bits);
    let body = vop3(opcode, 4, [v(1), v(2), v(3)], [0, 0]);
    let compiled = validated(&binary(values, &body, 4));
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    f32::from_bits(constants(&compiled, &[values[0].expect("x")])[0])
}

#[test]
fn cube_instructions_give_face_coordinates_and_doubled_major_axis() {
    // The first dwords are llvm-mc's for `v_cube*_f32 v4, v1, v2, v3`.
    let first = |opcode: u32| vop3(opcode, 4, [v(1), v(2), v(3)], [0, 0]);
    assert_eq!(first(V_CUBEID_F32), [0xd288_0004, 0x040e_0501]);
    assert_eq!(first(V_CUBESC_F32)[0], 0xd28a_0004);
    assert_eq!(first(V_CUBETC_F32)[0], 0xd28c_0004);
    assert_eq!(first(V_CUBEMA_F32)[0], 0xd28e_0004);
    // (direction, face, s, t, doubled major axis) for +x, -x, +y, -y, +z, -z.
    let cases = [
        ([2.0, 0.5, -1.0], 0.0, 1.0, -0.5, 4.0),
        ([-2.0, 0.5, -1.0], 1.0, -1.0, -0.5, -4.0),
        ([0.5, 2.0, -1.0], 2.0, 0.5, -1.0, 4.0),
        ([0.5, -2.0, -1.0], 3.0, 0.5, 1.0, -4.0),
        ([0.5, 1.0, 2.0], 4.0, 0.5, -1.0, 4.0),
        ([0.5, 1.0, -2.0], 5.0, -0.5, -1.0, -4.0),
    ];
    for (direction, face, s, t, major) in cases {
        assert_eq!(cube(V_CUBEID_F32, direction), face, "{direction:?}");
        assert_eq!(cube(V_CUBESC_F32, direction), s, "{direction:?}");
        assert_eq!(cube(V_CUBETC_F32, direction), t, "{direction:?}");
        assert_eq!(cube(V_CUBEMA_F32, direction), major, "{direction:?}");
    }
    // Ties go to z, then y.
    assert_eq!(cube(V_CUBEID_F32, [1.0, 1.0, 1.0]), 4.0);
    assert_eq!(cube(V_CUBEID_F32, [1.0, 1.0, 0.0]), 2.0);
    assert_eq!(cube(V_CUBEID_F32, [1.0, -1.0, 0.0]), 3.0);
}

#[test]
fn resinfo_gives_the_sizes_of_a_level_and_the_level_count() {
    // `image_get_resinfo v[0:n], v2, s[0:7]` with dmask 0x3, 0x9 and 0xf (llvm-mc).
    let resinfo = |data_mask: u32| [0xf038_0000 | data_mask << 8, 0x0000_0002];
    let values = [1, 2, 3, 4, 5, 6, 7];
    let components = |compiled: &CompiledShader| -> Vec<(u32, u8)> {
        let info = |value: &shader::Value| match value.kind {
            ValueKind::ImageInfo { lod, component, .. } => {
                Some((constants(compiled, &[lod])[0], component))
            }
            _ => None,
        };
        compiled.ir.values.iter().filter_map(info).collect()
    };
    // Width in v0 and height in v1, both of the level in v2; v1 is exported.
    let sizes = validated(&binary(values, &resinfo(0x3), 1));
    assert_eq!(components(&sizes), [(2, 0), (2, 1)]);
    // OpImageQuerySizeLod result-type result image level
    assert_eq!(instruction(&sizes.spirv, Op::ImageQuerySizeLod).len(), 5);
    // The enabled numbers are packed: with dmask 0x9 the level count lands in v1.
    let levels = validated(&binary(values, &resinfo(0x9), 1));
    assert_eq!(components(&levels), [(2, 0), (2, 3)]);
    assert_eq!(instruction(&levels.spirv, Op::ImageQueryLevels).len(), 4);
    // A 2D image has no depth to give; a 3D one (type 10) has.
    let error = compile(&binary(values, &resinfo(0xf), 2)).expect_err("2D");
    assert!(error.to_string().contains("third size"), "{error}");
    let mut volume = binary(values, &resinfo(0xf), 2);
    volume.registers.user_sgprs[TYPE_WORD] = 10 << TYPE_SHIFT;
    let volume = validated(&volume);
    assert_eq!(components(&volume), [(2, 0), (2, 1), (2, 2), (2, 3)]);
}
