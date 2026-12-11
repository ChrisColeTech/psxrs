//! S#s in the device's terms. What has no entry is refused by name.
//! reference-matched: shadPS4Plus `video_core/renderer_vulkan/liverpool_to_vk.cpp` and
//! `amdgpu/resource.h:357-496` (clamp modes, filters, levels, the ratio a step of two each),
//! `texture_cache/sampler.cpp:14-19` (one anisotropic filter of the two turns it on, and the
//! ratio is at most the device's; a filter without it ignores the ratio).

use ash::vk;

use super::request::SamplerSpec;
use crate::model::Error;
use crate::model::descriptors::Sampler;

fn refuse<T>(what: String) -> Result<T, Error> {
    Err(Error::Unsupported(what))
}

/// The least of the filter numbers that are anisotropic: 2 point, 3 bilinear.
const ANISOTROPIC: u32 = 2;
/// The greatest ratio number: 16 to one.
const GREATEST_RATIO: u32 = 4;

/// How many samples along a texel footprint's longer side, or `None` without it.
fn anisotropy(sampler: &Sampler) -> Result<Option<f32>, Error> {
    if sampler.magnify.max(sampler.minify) < ANISOTROPIC {
        return Ok(None);
    }
    match sampler.ratio {
        ratio @ 0..=GREATEST_RATIO => Ok(Some(f32::from(1u8 << ratio))),
        other => refuse(format!("sampler anisotropy ratio {other}")),
    }
}

/// A sampler for an image of integer texels: filtering and mip filtering off, and no
/// anisotropy. Integer formats have no filtered reads on the device (and the console reads an
/// integer texture point-wise whatever the S# says). reference-matched: shadPS4
/// `texture_cache/image_view.cpp:70-73` (an integer image's view drops the RawOne swizzles,
/// read through the same image instruction as floats).
pub(super) fn point(mut spec: SamplerSpec) -> SamplerSpec {
    spec.magnify = vk::Filter::NEAREST;
    spec.minify = vk::Filter::NEAREST;
    spec.mip = vk::SamplerMipmapMode::NEAREST;
    spec.anisotropy = None;
    spec
}

pub(super) fn sampler(sampler: &Sampler) -> Result<SamplerSpec, Error> {
    // The numbers are two bits: bit 0 is bilinear, bit 1 anisotropic.
    let filter = |number: u32| match number & 1 {
        0 => vk::Filter::NEAREST,
        _ => vk::Filter::LINEAR,
    };
    // Clamp to the border is the device's own; the half-border modes (4, 5) and mirror once
    // to the border (7) have none, and mirror once (3) needs a feature not turned on.
    let address = |mode: u32| match mode {
        0 => Ok(vk::SamplerAddressMode::REPEAT),
        1 => Ok(vk::SamplerAddressMode::MIRRORED_REPEAT),
        2 => Ok(vk::SamplerAddressMode::CLAMP_TO_EDGE),
        6 => Ok(vk::SamplerAddressMode::CLAMP_TO_BORDER),
        other => refuse(format!("sampler clamp mode {other}")),
    };
    let [x, y, z] = sampler.clamp;
    let border = match sampler.border {
        0 => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
        1 => vk::BorderColor::FLOAT_OPAQUE_BLACK,
        2 => vk::BorderColor::FLOAT_OPAQUE_WHITE,
        // Only a border clamp reads it.
        _ if !sampler.clamp.contains(&6) => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
        other => return refuse(format!("a sampler border colour of type {other}")),
    };
    let [least, greatest] = sampler.levels.map(|level| level as f32 / 256.0);
    // Without a mip filter only the first level is read; a greatest level below a half keeps
    // the nearest one there and still tells magnifying from minifying.
    let levels = match sampler.mip {
        0 => [0.0, greatest.min(0.25)],
        _ => [least, greatest.max(least)],
    };
    Ok(SamplerSpec {
        magnify: filter(sampler.magnify),
        minify: filter(sampler.minify),
        mip: match sampler.mip {
            2 => vk::SamplerMipmapMode::LINEAR,
            _ => vk::SamplerMipmapMode::NEAREST,
        },
        address: [address(x)?, address(y)?, address(z)?],
        levels,
        bias: sampler.bias as f32 / 256.0,
        anisotropy: anisotropy(sampler)?,
        border,
    })
}

#[cfg(test)]
#[path = "tests/samplers.rs"]
mod tests;
