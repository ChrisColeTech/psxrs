#![allow(clippy::expect_used)]
//! The existing texture_scene sample-l program shape, paired with requests::cover; no title data.
use super::super::requests::{RED, SIDE, draw};
use crate::model::descriptors::Texture;
use crate::services::renderer::request::{Bound, DrawRequest, SamplerSpec, StageRequest};
use ash::vk;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

pub const SOURCE: u64 = 0x2_0000;
pub const INTO: u64 = 0x4_0000;
pub const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
pub const SMALL: u32 = 8;

pub fn small_sampling(address: u64, swapped: bool, linear: bool) -> DrawRequest {
    let mut request = draw((address, SMALL), RED, SMALL);
    request.pixel = sampling(2, swapped, linear).pixel;
    request
}

pub fn sampling(side: u32, swapped: bool, linear: bool) -> DrawRequest {
    let code: [u32; 12] = [
        0xbefc_030c,
        0xc808_0000,
        0xc809_0001,
        0xc80c_0100,
        0xc80d_0101,
        0x7e08_0280,
        0x7e0a_0280,
        0xf090_0f00,
        0x0040_0002,
        0xf800_180f,
        0x0302_0100,
        0xbf81_0000,
    ];
    let channels = if swapped {
        6 | 5 << 3 | 4 << 6 | 7 << 9
    } else {
        0xfac
    };
    let words = [
        (SOURCE >> 8) as u32,
        10 << 20,
        (side - 1) | (side - 1) << 14,
        channels | 8 << 20 | 9 << 28,
        (side - 1) << 13,
        0,
        0,
        0,
    ];
    let sampler_words = [0x92, 0xfff << 12, 1 << 26, 0];
    let compiled = shader::compile(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Pixel,
        code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics([&words[..], &sampler_words].concat(), 2),
    })
    .expect("sampling program");
    let image = &compiled.resources.images[0];
    let sampler = &compiled.resources.samplers[0];
    let filter = if linear {
        vk::Filter::LINEAR
    } else {
        vk::Filter::NEAREST
    };
    let bound = vec![
        (
            image.binding,
            Bound::Target(SOURCE, Texture::from_words(words)),
        ),
        (
            sampler.binding,
            Bound::Sampler(SamplerSpec {
                magnify: filter,
                minify: filter,
                mip: vk::SamplerMipmapMode::NEAREST,
                address: [vk::SamplerAddressMode::CLAMP_TO_EDGE; 3],
                levels: [0.0, 0.0],
                bias: 0.0,
                anisotropy: None,
                border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            }),
        ),
    ];
    let mut request = draw((INTO, SIDE), RED, SIDE);
    request.pixel = Some(StageRequest {
        spirv: gpu::formats::spirv::relink(&compiled.spirv, 1, &Some)
            .expect("set 1")
            .into(),
        bound,
        trace: None,
    });
    request
}
