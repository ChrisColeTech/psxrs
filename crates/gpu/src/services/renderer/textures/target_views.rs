//! A texture over a render target, viewed in the texture's own number type. The console's
//! texture unit reads the target's memory as the T# says: an SRGB T# over an `8_8_8_8_UNORM`
//! target decodes the same bytes as SRGB, a UNORM T# over an SRGB target reads them raw. The
//! device's target is made able to take views of every number type of its data format (its
//! `family`, `VK_IMAGE_CREATE_MUTABLE_FORMAT_BIT` with that format list), and the view is in
//! the T#'s, so the device does the decoding. A T# of another data format, or one with no
//! device format, is viewed in the target's own format, as before.
//! reference-matched: AnyPS5 `Graphics/src/Texture.cpp:629,1557,1976-1994` (a mutable image
//! with an SRGB twin view of its UNORM or SNORM format), rps5e `ps5gpu/src/images/mod.rs:2816`
//! (every colour image mutable, views in the descriptor's format).

use ash::vk;

use super::integer_formats::integer_format;
use super::{RGBA, channels, format};
use crate::model::Error;
use crate::model::descriptors::Texture;

#[path = "store_order.rs"]
pub(crate) mod store_order;

/// How many of a family's formats are number types of its data format.
const NUMBER_TYPES: usize = 5;

/// The data formats a target holds, each in every number type a T# may read it as.
const FAMILIES: [&[vk::Format]; 2] = {
    use vk::Format as F;
    [
        &[
            F::R8G8B8A8_UNORM,
            F::R8G8B8A8_SNORM,
            F::R8G8B8A8_SRGB,
            F::R8G8B8A8_UINT,
            F::R8G8B8A8_SINT,
            F::R32_UINT,
            F::R32_SINT,
        ],
        &[
            F::B8G8R8A8_UNORM,
            F::B8G8R8A8_SNORM,
            F::B8G8R8A8_SRGB,
            F::B8G8R8A8_UINT,
            F::B8G8R8A8_SINT,
            F::R32_UINT,
            F::R32_SINT,
        ],
    ]
};

/// The formats an image of target format `format` may be viewed in, itself among them; empty
/// when only its own.
pub(crate) fn view_family(format: vk::Format) -> &'static [vk::Format] {
    // A format's family is the one it is a number type of; the 32-bit integer views at the end
    // (the same four bytes read as one word) belong to no family of their own.
    let family = FAMILIES
        .iter()
        .find(|family| family[..NUMBER_TYPES].contains(&format));
    family.copied().unwrap_or(&[])
}

/// The channel selects of a texture over a render target. A select names a channel by its
/// place in memory; a target with swapped components is a BGRA image, whose first is blue.
fn target_channels(texture: &Texture, format: vk::Format) -> Result<vk::ComponentMapping, Error> {
    let [r, g, b, a] = RGBA;
    let (zero, one) = (vk::ComponentSwizzle::ZERO, vk::ComponentSwizzle::ONE);
    match format {
        vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SNORM | vk::Format::B8G8R8A8_SRGB => {
            channels(texture, [b, g, r, a])
        }
        // An alpha-only image holds a one-channel target's first channel (`formats::color`).
        vk::Format::A8_UNORM_KHR => channels(texture, [a, zero, zero, one]),
        _ => channels(texture, RGBA),
    }
}

/// The format a texture over a target of format `target` is viewed in, and its selects. A
/// view of the BGRA family takes the T#'s number type in the target's order.
pub(crate) fn target_view(
    texture: &Texture,
    target: vk::Format,
) -> Result<(vk::Format, vk::ComponentMapping), Error> {
    let family = view_family(target);
    // An integer T# (UINT, SINT) over an 8-bit four-channel target reads its bytes raw.
    let (data, number) = (texture.data_format, texture.number_format);
    let own = format(data, number).or_else(|| integer_format(data, number));
    let place = own.and_then(|own| FAMILIES[0].iter().position(|known| *known == own));
    let ordered = match (place, family.first()) {
        (Some(place), Some(first)) if FAMILIES[1].contains(first) => Some(FAMILIES[1][place]),
        _ => own,
    };
    let view = ordered
        .filter(|view| family.contains(view))
        .unwrap_or(target);
    Ok((view, target_channels(texture, view)?))
}

#[cfg(test)]
#[path = "../tests/target_views.rs"]
mod tests;
