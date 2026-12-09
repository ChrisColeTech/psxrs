//! T#s in the device's terms: a texture's format, channel selects and the view that has the
//! program's image shape. What has no entry is refused by name.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:14-80` (the numbers; data
//! formats 6, 9 and 16 hold their first channel in the low bits), `renderer_vulkan/
//! liverpool_to_vk.cpp:562-727` (the device formats; BC6 unsigned float as unorm, signed snorm).

use ash::vk;
use shader::ImageShape;

use super::request::{StoredKey, TextureKey, TextureView};
use crate::constants::tiling::*;
use crate::model::Error;
use crate::model::descriptors::Texture;

fn refuse<T>(what: String) -> Result<T, Error> {
    Err(Error::Unsupported(what))
}

/// A texture's format. Integer formats are refused here: the modules sample floats.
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
        (34, 7) => F::E5B9G9R9_UFLOAT_PACK32,
        (9, 0) => F::A2B10G10R10_UNORM_PACK32,
        (9, 1) => F::A2B10G10R10_SNORM_PACK32,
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

#[path = "textures/biased.rs"]
pub(crate) mod biased;
#[path = "textures/integer_formats.rs"]
pub(crate) mod integer_formats;
#[path = "textures/target_views.rs"]
pub(crate) mod target_views;

/// The data format and number type of `32_UINT`, which an image atomic's `R32ui` image takes.
const UINT32: (u32, u32) = (4, 4);

/// What the texture is and the view the program's `shape` reads it through; the gfx10 test's
/// own entry (`tests/build.rs`), as the draw path asks `shaped` with the texels it knows.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn texture(
    texture: &Texture,
    shape: ImageShape,
) -> Result<(TextureKey, TextureView), Error> {
    shaped(texture, shape, (false, false))
}

/// As `texture`; an `atomic` image may also be `32_UINT`, and one a dispatch's module takes as
/// `integers` (`shader::TexelNumber`) integer texels; so may a kept table's entry.
pub(crate) fn shaped(
    texture: &Texture,
    shape: ImageShape,
    (atomic, integers): (bool, bool),
) -> Result<(TextureKey, TextureView), Error> {
    let (at, (data, number, biased)) = (texture.address, biased::uploaded(texture));
    let surface = texture.surface()?;
    let uint = (atomic && (data, number) == UINT32).then_some(vk::Format::R32_UINT);
    let integer = integers.then(|| integer_formats::integer_format(data, number));
    let Some(format) = format(data, number).or(uint).or(integer.flatten()) else {
        return refuse(format!(
            "a texture of data format {data}, number format {number} at {at:#x}"
        ));
    };
    let kind = match (shape, texture.kind) {
        (ImageShape::Line, IMAGE_1D) => vk::ImageViewType::TYPE_1D,
        (ImageShape::LineLayers, IMAGE_1D_ARRAY) => vk::ImageViewType::TYPE_1D_ARRAY,
        (ImageShape::Plane, IMAGE_2D) => vk::ImageViewType::TYPE_2D,
        (ImageShape::Layers, IMAGE_CUBE | IMAGE_2D_ARRAY) => vk::ImageViewType::TYPE_2D_ARRAY,
        (ImageShape::Volume, IMAGE_3D) => vk::ImageViewType::TYPE_3D,
        (shape, kind) => {
            return refuse(format!(
                "a texture of type {kind} read as {shape:?} at {at:#x}"
            ));
        }
    };
    // A least level (MIN_LOD) only clamps the level sampled; a view says it with
    // VK_EXT_image_view_min_lod alone, which this device path doesn't use, so it is not
    // applied (reference-matched: shadPS4 `texture_cache/image_view.cpp:101-107`).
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
        line: matches!(texture.kind, IMAGE_1D | IMAGE_1D_ARRAY),
        format,
        biased,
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

/// The device image a texture is kept as when a dispatch stores to it, and the part of it a
/// program addressing it as `shape` reads. The key is the whole surface's (every level and
/// layer), so a T# that shows other levels or layers of it finds the same image; a draw that
/// samples the image later finds it by the same key. An `atomic` binding's may be `32_UINT`,
/// and one a module takes as `integers` of integer texels.
pub(crate) fn stored_key(
    texture: &Texture,
    shape: ImageShape,
    (atomic, integers): (bool, bool),
) -> Result<(StoredKey, TextureView), Error> {
    let (key, view) = shaped(texture, shape, (atomic, integers))?;
    let depth = if key.volume { texture.depth } else { 1 };
    let stored = StoredKey {
        address: texture.address,
        format: key.format,
        extent: vk::Extent3D {
            width: texture.width,
            height: texture.height,
            depth,
        },
        volume: key.volume,
        line: key.line,
        levels: key.surface.levels,
        layers: key.surface.layers,
    };
    Ok((stored, view))
}
