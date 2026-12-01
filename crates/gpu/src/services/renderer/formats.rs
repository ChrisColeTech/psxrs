//! Register and descriptor numbers as the device's formats and modes. What has no entry is
//! refused by name.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:14-78` (data and number
//! format numbers), `regs_color.h:16-44` (blend factors and functions), `:97-130` (a colour
//! target's number types and component swap: 0 is R, G, B, A in memory; 1 is B, G, R, A),
//! `regs_vertex.h:11-29` (primitive types), `resource.h:357-408` (clamp modes and filters).

use ash::vk;

use super::request::SamplerSpec;
use crate::model::Error;
use crate::model::descriptors::{BufferView, Sampler, Texture};
use crate::model::draw_state::ColorTarget;

const FORMAT_8_8_8_8: u32 = 10;

fn refuse<T>(what: String) -> Result<T, Error> {
    Err(Error::Unsupported(what))
}

/// A colour target's format: 8-bit RGBA or BGRA, unorm or sRGB.
pub(super) fn color(target: &ColorTarget) -> Result<vk::Format, Error> {
    match (target.format, target.number_type, target.component_swap) {
        (FORMAT_8_8_8_8, 0, 0) => Ok(vk::Format::R8G8B8A8_UNORM),
        (FORMAT_8_8_8_8, 6, 0) => Ok(vk::Format::R8G8B8A8_SRGB),
        (FORMAT_8_8_8_8, 0, 1) => Ok(vk::Format::B8G8R8A8_UNORM),
        (FORMAT_8_8_8_8, 6, 1) => Ok(vk::Format::B8G8R8A8_SRGB),
        // One 32-bit float channel (data format 4, number type 7), in red.
        (4, 7, 0) => Ok(vk::Format::R32_SFLOAT),
        (format, number, swap) => refuse(format!(
            "a colour target of data format {format}, number type {number}, component swap \
             {swap} at {:#x}",
            target.address
        )),
    }
}

pub(super) fn depth(format: u32) -> Result<vk::Format, Error> {
    match format {
        1 => Ok(vk::Format::D16_UNORM),
        3 => Ok(vk::Format::D32_SFLOAT),
        other => refuse(format!("depth format {other}")),
    }
}

/// A vertex attribute's format. Integer formats are refused: the modules read floats.
pub(super) fn vertex(view: &BufferView) -> Result<vk::Format, Error> {
    use vk::Format as F;
    match (view.data_format, view.number_format) {
        (4, 7) => Ok(F::R32_SFLOAT),
        (11, 7) => Ok(F::R32G32_SFLOAT),
        (13, 7) => Ok(F::R32G32B32_SFLOAT),
        (14, 7) => Ok(F::R32G32B32A32_SFLOAT),
        (10, 0) => Ok(F::R8G8B8A8_UNORM),
        (10, 1) => Ok(F::R8G8B8A8_SNORM),
        (10, 2) => Ok(F::R8G8B8A8_USCALED),
        (5, 0) => Ok(F::R16G16_UNORM),
        (5, 1) => Ok(F::R16G16_SNORM),
        (12, 0) => Ok(F::R16G16B16A16_UNORM),
        (12, 1) => Ok(F::R16G16B16A16_SNORM),
        (data, number) => refuse(format!(
            "a vertex attribute of data format {data}, number format {number} at {:#x}",
            view.address
        )),
    }
}

/// A texture's format and channel mapping. Only linear 2D 8-bit RGBA textures are read.
pub(super) fn texture(texture: &Texture) -> Result<(vk::Format, vk::ComponentMapping), Error> {
    let at = texture.address;
    let format = match (texture.data_format, texture.number_format) {
        (FORMAT_8_8_8_8, 0) => vk::Format::R8G8B8A8_UNORM,
        (FORMAT_8_8_8_8, 9) => vk::Format::R8G8B8A8_SRGB,
        (data, number) => {
            return refuse(format!(
                "a texture of data format {data}, number format {number} at {at:#x}"
            ));
        }
    };
    if texture.kind != 9 {
        return refuse(format!("a texture of type {} at {at:#x}", texture.kind));
    }
    // 8 is the aligned linear layout, 31 the general one; every other mode is tiled.
    if !matches!(texture.tile_mode, 8 | 31) {
        let mode = texture.tile_mode;
        return refuse(format!(
            "a tiled texture (tile mode {mode}) at {at:#x}: no detiler yet"
        ));
    }
    let channel = |select: u32| match select {
        0 => Ok(vk::ComponentSwizzle::ZERO),
        1 => Ok(vk::ComponentSwizzle::ONE),
        4 => Ok(vk::ComponentSwizzle::R),
        5 => Ok(vk::ComponentSwizzle::G),
        6 => Ok(vk::ComponentSwizzle::B),
        7 => Ok(vk::ComponentSwizzle::A),
        other => refuse(format!("texture channel select {other} at {at:#x}")),
    };
    let [r, g, b, a] = texture.channels;
    let channels = vk::ComponentMapping {
        r: channel(r)?,
        g: channel(g)?,
        b: channel(b)?,
        a: channel(a)?,
    };
    Ok((format, channels))
}

pub(super) fn sampler(sampler: &Sampler) -> Result<SamplerSpec, Error> {
    let filter = |number: u32| match number {
        0 => Ok(vk::Filter::NEAREST),
        1 => Ok(vk::Filter::LINEAR),
        other => refuse::<vk::Filter>(format!("sampler filter {other} (anisotropic)")),
    };
    let address = |mode: u32| match mode {
        0 => Ok(vk::SamplerAddressMode::REPEAT),
        1 => Ok(vk::SamplerAddressMode::MIRRORED_REPEAT),
        2 => Ok(vk::SamplerAddressMode::CLAMP_TO_EDGE),
        other => refuse(format!("sampler clamp mode {other}")),
    };
    let [x, y, z] = sampler.clamp;
    Ok(SamplerSpec {
        magnify: filter(sampler.magnify)?,
        minify: filter(sampler.minify)?,
        mip: match sampler.mip {
            2 => vk::SamplerMipmapMode::LINEAR,
            _ => vk::SamplerMipmapMode::NEAREST,
        },
        address: [address(x)?, address(y)?, address(z)?],
    })
}

pub(super) fn topology(primitive: u32) -> Result<vk::PrimitiveTopology, Error> {
    use vk::PrimitiveTopology as T;
    match primitive {
        1 => Ok(T::POINT_LIST),
        2 => Ok(T::LINE_LIST),
        3 => Ok(T::LINE_STRIP),
        4 => Ok(T::TRIANGLE_LIST),
        5 => Ok(T::TRIANGLE_FAN),
        6 => Ok(T::TRIANGLE_STRIP),
        17 => refuse("a rectangle list".to_owned()),
        19 => refuse("a quad list".to_owned()),
        other => refuse(format!("primitive type {other}")),
    }
}

pub(super) fn blend_factor(number: u32) -> Result<vk::BlendFactor, Error> {
    use vk::BlendFactor as B;
    // 15 to 18 read a second colour output: dual-source blending is not enabled.
    const FACTORS: [(u32, vk::BlendFactor); 15] = [
        (0, B::ZERO),
        (1, B::ONE),
        (2, B::SRC_COLOR),
        (3, B::ONE_MINUS_SRC_COLOR),
        (4, B::SRC_ALPHA),
        (5, B::ONE_MINUS_SRC_ALPHA),
        (6, B::DST_ALPHA),
        (7, B::ONE_MINUS_DST_ALPHA),
        (8, B::DST_COLOR),
        (9, B::ONE_MINUS_DST_COLOR),
        (10, B::SRC_ALPHA_SATURATE),
        (13, B::CONSTANT_COLOR),
        (14, B::ONE_MINUS_CONSTANT_COLOR),
        (19, B::CONSTANT_ALPHA),
        (20, B::ONE_MINUS_CONSTANT_ALPHA),
    ];
    FACTORS
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, factor)| *factor)
        .ok_or_else(|| Error::Unsupported(format!("blend factor {number}")))
}

pub(super) fn blend_function(number: u32) -> Result<vk::BlendOp, Error> {
    match number {
        0 => Ok(vk::BlendOp::ADD),
        1 => Ok(vk::BlendOp::SUBTRACT),
        2 => Ok(vk::BlendOp::MIN),
        3 => Ok(vk::BlendOp::MAX),
        4 => Ok(vk::BlendOp::REVERSE_SUBTRACT),
        other => refuse(format!("blend function {other}")),
    }
}
