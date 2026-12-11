//! Which bindings a module decodes sRGB for (`shader::ShaderRegisters::degamma`): the
//! samplers whose S# has `SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA`, and the images whose T# is
//! sRGB already, which their views decode. One rule for a draw's stage (`stage_second.rs`)
//! and a lane dispatch (`compute_lane_run.rs`); a wave-model module reads both words itself
//! at run time (`shader` `wave/emit/image_degamma.rs`).

use crate::model::descriptors::Texture;

/// `SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA`: the console decodes sRGB in what the sampler reads.
const FORCE_DEGAMMA: u32 = 1 << 20;
/// A T#'s sRGB number type: its view decodes already.
const SRGB: u32 = 9;

/// The bindings of the samplers that force the decoding (each with its S#'s first word),
/// then of the images whose views decode already (each with its T#), in binding order:
/// none when no sampler forces it, so a module that decodes nothing has one key.
pub(super) fn bindings(
    samplers: impl Iterator<Item = (u32, u32)>,
    images: impl Iterator<Item = (u32, [u32; 8])>,
) -> Vec<u32> {
    let forced = samplers.filter(|(_, word)| word & FORCE_DEGAMMA != 0);
    let mut bindings: Vec<u32> = forced.map(|(binding, _)| binding).collect();
    if bindings.is_empty() {
        return bindings;
    }
    let decoded = images.filter(|(_, words)| Texture::from_words(*words).number_format == SRGB);
    bindings.extend(decoded.map(|(binding, _)| binding));
    bindings.sort_unstable();
    bindings.dedup();
    bindings
}

#[cfg(test)]
mod tests {
    use super::{FORCE_DEGAMMA, bindings};

    /// A T# of number type `number`.
    fn image(number: u32) -> [u32; 8] {
        [0, number << 26, 0, 0, 0, 0, 0, 0]
    }

    #[test]
    fn a_forcing_sampler_is_listed_with_the_srgb_images() {
        let samplers = [(7, 0x892), (8, 0x892 | FORCE_DEGAMMA)];
        let images = [(2, image(0)), (3, image(9))];
        let found = bindings(samplers.into_iter(), images.into_iter());
        assert_eq!(found, [3, 8]);
    }

    #[test]
    fn nothing_is_listed_when_no_sampler_forces_it() {
        let images = [(3, image(9))];
        assert!(bindings([(7, 0x892)].into_iter(), images.into_iter()).is_empty());
    }
}
