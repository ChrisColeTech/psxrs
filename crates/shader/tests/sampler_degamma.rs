//! A sample through a sampler that forces sRGB decoding (`ShaderRegisters::degamma`,
//! `backend/spirv/image_degamma.rs`): the module decodes its red, green and blue, unless its
//! image's view decodes already. What the device shows is in `gpu`'s `device_degamma.rs`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{CompiledShader, ShaderStage, compile};
use support::{LITERAL, S_ENDPGM, mimg, vop1};

const V_MOV_B32: u32 = 385;
const IMAGE_SAMPLE_LZ: u32 = 39;
/// `exp mrt0 v0, v1, v2, v3 done vm`.
const EXPORT_COLOR: [u32; 2] = [0xf800_180f, 0x0302_0100];
/// `OpExtInst`, and `GLSL.std.450`'s `Pow`.
const EXT_INST: u32 = 12;
const POW: u32 = 26;

/// `image_sample_lz v[0:3], v[1:2], s[0:7], s[8:11]`, exported.
fn compiled(degamma: &[u32]) -> CompiledShader {
    let mut words = Vec::new();
    for register in 1..=2 {
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), 0.5_f32.to_bits()]);
    }
    words.extend_from_slice(&mimg(IMAGE_SAMPLE_LZ, 15, 0, 1));
    words.extend_from_slice(&EXPORT_COLOR);
    words.push(S_ENDPGM);
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.degamma = degamma.to_vec();
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled
}

/// How many times the module raises to a power.
fn powers(compiled: &CompiledShader) -> usize {
    powers_in(&compiled.spirv)
}

fn powers_in(spirv: &[u32]) -> usize {
    let mut count = 0;
    let mut at = 5;
    while at < spirv.len() {
        let (length, op) = (spirv[at] >> 16, spirv[at] & 0xffff);
        if op == EXT_INST && spirv.get(at + 4) == Some(&POW) {
            count += 1;
        }
        at += length.max(1) as usize;
    }
    count
}

/// A wave-model module reads its slot's S# and T# at run time (`wave/emit/image_degamma.rs`),
/// so every sample can decode its three colour channels and a gather of red its four
/// values; a fetch has no sampler and decodes nothing.
#[test]
fn a_wave_module_can_decode_each_sample_and_gather() {
    use support::wave_images::{GATHER4_LZ, IMAGE_RESOURCES, LOAD, SAMPLE_LZ, image_program};
    for (read, decoded) in [(&SAMPLE_LZ[..], 3), (&GATHER4_LZ[..], 4), (&LOAD[..], 0)] {
        let binary = support::wave_programs::program(&image_program(read), vec![0; 16]);
        let module = shader::compile_wave(&binary, IMAGE_RESOURCES).expect("compiles");
        assert!(support::spirv_val(&module.spirv), "spirv-val is required");
        assert_eq!(powers_in(&module.spirv), decoded, "{read:x?}");
    }
}

#[test]
fn only_a_listed_samplers_sample_is_decoded_and_never_twice() {
    let plain = compiled(&[]);
    let (image, sampler) = (
        plain.resources.images[0].binding,
        plain.resources.samplers[0].binding,
    );
    assert_eq!(powers(&plain), 0);
    // Red, green and blue; alpha is not decoded.
    assert_eq!(powers(&compiled(&[sampler])), 3);
    // An image whose view decodes already is not decoded again.
    let both = compiled(&[sampler, image]);
    assert_eq!(both.spirv, plain.spirv);
    // The image alone, or a binding that is neither, changes nothing.
    assert_eq!(compiled(&[image]).spirv, plain.spirv);
    assert_eq!(compiled(&[image + sampler + 7]).spirv, plain.spirv);
}
