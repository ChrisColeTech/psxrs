//! T#s and S#s in the device's terms: a texture's format, channel selects and the view that
//! has the program's image shape, and a sampler. What has no entry is refused by name.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:14-80` (the numbers; data
//! formats 6, 9 and 16 hold their first channel in the low bits),
//! `renderer_vulkan/liverpool_to_vk.cpp:562-727` (the device formats; BC6 is unsigned float as
//! unorm, signed as snorm), `resource.h:357-478` (clamp modes, filters, levels).

use ash::vk;
use shader::ImageShape;

use super::request::{SamplerSpec, TextureKey, TextureView};
use crate::constants::tiling::*;
use crate::model::Error;
use crate::model::descriptors::{Sampler, Texture};

fn refuse<T>(what: String) -> Result<T, Error> {
    Err(Error::Unsupported(what))
}

/// A texture's format. Integer formats are refused: the modules read floats.
fn format(data: u32, number: u32) -> Option<vk::Format> {
    use vk::Format as F;
    Some(match (data, number) {
        (1, 0) => F::R8_UNORM,
        (1, 1) => F::R8_SNORM,
        (1, 9) => F::R8_SRGB,
        (2, 0) => F::R16_UNORM,
        (2, 1) => F::R16_SNORM,
        (2, 7) => F::R16_SFLOAT,
        (3, 0) => F::R8G8_UNORM,
        (3, 1) => F::R8G8_SNORM,
        (3, 9) => F::R8G8_SRGB,
        (4, 7) => F::R32_SFLOAT,
        (5, 0) => F::R16G16_UNORM,
        (5, 1) => F::R16G16_SNORM,
        (5, 7) => F::R16G16_SFLOAT,
        (6, 7) => F::B10G11R11_UFLOAT_PACK32,
        (9, 0) => F::A2B10G10R10_UNORM_PACK32,
        (10, 0) => F::R8G8B8A8_UNORM,
        (10, 1) => F::R8G8B8A8_SNORM,
        (10, 9) => F::R8G8B8A8_SRGB,
        (11, 7) => F::R32G32_SFLOAT,
        (12, 0) => F::R16G16B16A16_UNORM,
        (12, 1) => F::R16G16B16A16_SNORM,
        (12, 7) => F::R16G16B16A16_SFLOAT,
        (14, 7) => F::R32G32B32A32_SFLOAT,
        // Named from the high bits down, so this one's red is in the low five.
        (16, 0) => F::B5G6R5_UNORM_PACK16,
        (35, 0) => F::BC1_RGBA_UNORM_BLOCK,
        (35, 9) => F::BC1_RGBA_SRGB_BLOCK,
        (36, 0) => F::BC2_UNORM_BLOCK,
        (36, 9) => F::BC2_SRGB_BLOCK,
        (37, 0) => F::BC3_UNORM_BLOCK,
        (37, 9) => F::BC3_SRGB_BLOCK,
        (38, 0) => F::BC4_UNORM_BLOCK,
        (38, 1) => F::BC4_SNORM_BLOCK,
        (39, 0) => F::BC5_UNORM_BLOCK,
        (39, 1) => F::BC5_SNORM_BLOCK,
        (40, 0) => F::BC6H_UFLOAT_BLOCK,
        (40, 1) => F::BC6H_SFLOAT_BLOCK,
        (41, 0) => F::BC7_UNORM_BLOCK,
        (41, 9) => F::BC7_SRGB_BLOCK,
        _ => return None,
    })
}

/// The channel selects over an image whose red, green, blue and alpha are `stored`.
fn channels(
    texture: &Texture,
    stored: [vk::ComponentSwizzle; 4],
) -> Result<vk::ComponentMapping, Error> {
    let channel = |select: u32| match select {
        0 => Ok(vk::ComponentSwizzle::ZERO),
        1 => Ok(vk::ComponentSwizzle::ONE),
        4..=7 => Ok(stored[select as usize - 4]),
        other => {
            let at = texture.address;
            refuse(format!("texture channel select {other} at {at:#x}"))
        }
    };
    let [r, g, b, a] = texture.channels;
    Ok(vk::ComponentMapping {
        r: channel(r)?,
        g: channel(g)?,
        b: channel(b)?,
        a: channel(a)?,
    })
}

const RGBA: [vk::ComponentSwizzle; 4] = {
    use vk::ComponentSwizzle as C;
    [C::R, C::G, C::B, C::A]
};

/// The channel selects of a texture over a render target. A select names a channel by its
/// place in memory; a target with swapped components is a BGRA image, whose first is blue.
pub(crate) fn target_channels(
    texture: &Texture,
    format: vk::Format,
) -> Result<vk::ComponentMapping, Error> {
    let [r, g, b, a] = RGBA;
    match format {
        vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB => channels(texture, [b, g, r, a]),
        _ => channels(texture, RGBA),
    }
}

/// What the texture is and the view the program's `shape` reads it through.
pub(super) fn texture(
    texture: &Texture,
    shape: ImageShape,
) -> Result<(TextureKey, TextureView), Error> {
    let (at, data, number) = (texture.address, texture.data_format, texture.number_format);
    let surface = texture.surface()?;
    let Some(format) = format(data, number) else {
        return refuse(format!(
            "a texture of data format {data}, number format {number} at {at:#x}"
        ));
    };
    let kind = match (shape, texture.kind) {
        (ImageShape::Plane, IMAGE_2D) => vk::ImageViewType::TYPE_2D,
        (ImageShape::Layers, IMAGE_CUBE | IMAGE_2D_ARRAY) => vk::ImageViewType::TYPE_2D_ARRAY,
        (ImageShape::Volume, IMAGE_3D) => vk::ImageViewType::TYPE_3D,
        (shape, kind) => {
            return refuse(format!(
                "a texture of type {kind} read as {shape:?} at {at:#x}"
            ));
        }
    };
    if texture.least_level != 0 {
        return refuse(format!("a texture with a least level at {at:#x}"));
    }
    if texture.base_level > texture.last_level {
        return refuse(format!(
            "a texture whose levels start past their end at {at:#x}"
        ));
    }
    let (address, swizzle) = surface.split_swizzle(at)?;
    let key = TextureKey {
        address,
        swizzle,
        surface,
        volume: texture.kind == IMAGE_3D,
        format,
    };
    let view = TextureView {
        kind,
        channels: channels(texture, RGBA)?,
        levels: (
            texture.base_level,
            texture.last_level - texture.base_level + 1,
        ),
        layers: texture.shown_layers(&surface)?,
    };
    Ok((key, view))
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
    let [least, greatest] = sampler.levels.map(|level| level as f32 / 256.0);
    // Without a mip filter only the first level is read; a greatest level below a half keeps
    // the nearest one there and still tells magnifying from minifying.
    let levels = match sampler.mip {
        0 => [0.0, greatest.min(0.25)],
        _ => [least, greatest.max(least)],
    };
    Ok(SamplerSpec {
        magnify: filter(sampler.magnify)?,
        minify: filter(sampler.minify)?,
        mip: match sampler.mip {
            2 => vk::SamplerMipmapMode::LINEAR,
            _ => vk::SamplerMipmapMode::NEAREST,
        },
        address: [address(x)?, address(y)?, address(z)?],
        levels,
        bias: sampler.bias as f32 / 256.0,
    })
}
