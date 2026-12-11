//! What a stage's second pass is given (`stages.rs`): the words of its image descriptors
//! behind pointers, and each untyped format load's format.

use os::GuestAccess;
use shader::{TexelNumber, UntypedFormat, WordPath};

use super::super::module_key::SHAPE_BITS;
use super::super::modules::{Module, Modules};
use super::super::textures::integer_formats::texel_number;
use super::words_at;
use crate::model::Error;
use crate::model::descriptors::Texture;

/// Each image's texel numbers, and the bindings the module decodes sRGB for (`degamma`).
pub(in crate::services::renderer) type Numbered = (Vec<(u32, TexelNumber)>, Vec<u32>);

/// What a second pass is given: image tables' words, untyped formats, and `Numbered`.
pub(in crate::services::renderer) type Second =
    (Vec<(WordPath, Vec<u32>)>, Vec<UntypedFormat>, Numbered);

/// `SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA`: the console decodes sRGB in what the sampler reads.
const FORCE_DEGAMMA: u32 = 1 << 20;
/// A T#'s sRGB number type: its view decodes already.
const SRGB: u32 = 9;

/// The bindings of the samplers whose S# forces sRGB decoding, then of the images whose
/// views decode already (`shader::ShaderRegisters::degamma`): none when no sampler forces it.
fn degamma(
    module: &Module,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<u32>, Error> {
    let mut bindings = Vec::new();
    for sampler in &module.resources.samplers {
        let words = words_at(&sampler.location, user_data, memory, 4)?;
        if words.first().is_some_and(|word| word & FORCE_DEGAMMA != 0) {
            bindings.push(sampler.binding);
        }
    }
    if bindings.is_empty() {
        return Ok(bindings);
    }
    for image in &module.resources.images {
        let words = words_at(&image.location, user_data, memory, 8)?;
        let described = Texture::from_words(words[..8].try_into().unwrap_or_default());
        if described.number_format == SRGB {
            bindings.push(image.binding);
        }
    }
    Ok(bindings)
}

/// The texel numbers and the decoded samplers of a module's second pass.
pub(super) fn numbered(
    module: &Module,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Numbered, Error> {
    let numbers = texel_numbers(module, user_data, memory)?;
    Ok((numbers, degamma(module, user_data, memory)?))
}

/// The words of each image descriptor behind a pointer, held to the bits a module is compiled
/// for (`module_key::SHAPE_BITS`): what the key keeps, so equal words are an equal key.
pub(super) fn image_tables(
    module: &Module,
    modules: &mut Modules,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<(WordPath, Vec<u32>)>, Error> {
    let images = module.resources.images.iter();
    let behind = images.filter(|r| !r.location.hops.is_empty());
    let reads = &module.image_reads;
    reads.with(&mut modules.read_scratch, user_data, memory, |words| {
        let shape = |words: &[u32]| words.iter().map(|word| word & SHAPE_BITS).collect();
        behind
            .map(|r| Ok((r.location.clone(), shape(words.next()?))))
            .collect()
    })
}

/// Each image's texels' numbers, from its T# (`shader::TexelNumber`): an image of integer
/// texels is compiled and bound as one.
fn texel_numbers(
    module: &Module,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<(u32, TexelNumber)>, Error> {
    let mut numbers = Vec::new();
    for image in &module.resources.images {
        let words = words_at(&image.location, user_data, memory, 8)?;
        let described = Texture::from_words(words[..8].try_into().unwrap_or_default());
        let number = texel_number(described.number_format);
        if number != TexelNumber::Float {
            numbers.push((image.binding, number));
        }
    }
    Ok(numbers)
}

/// Each untyped format load's format, from word 3 of its V# (`shader::UntypedFormat`). A V#
/// without a rule stops the draw by name.
pub(super) fn untyped_formats(
    module: &Module,
    modules: &mut Modules,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<UntypedFormat>, Error> {
    let reads = &module.untyped_reads;
    reads.with(&mut modules.read_scratch, user_data, memory, |words| {
        let each = module.resources.untyped.iter().map(|_| {
            let all = words.next()?;
            // With the draw trace, each untyped load's V# (`docs/waves/M7.md` §26).
            if super::super::draw_trace::traced() {
                eprintln!("draw trace untyped V# {all:08x?}");
            }
            let word = all.get(3).copied().unwrap_or_default();
            UntypedFormat::of_gfx7(word).map_err(|error| Error::Shader(error.to_string()))
        });
        each.collect()
    })
}
