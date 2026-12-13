//! What a stage's second pass is given (`stages.rs`): the words of its image descriptors
//! behind pointers, and each untyped format load's format.

use os::GuestAccess;
use shader::{TexelNumber, UntypedFormat, WordPath};

use super::super::module_key::SHAPE_BITS;
use super::super::modules::{Module, Modules};
use super::super::textures::integer_formats::texel_number;
use super::{terminal, words_at};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::measured::{self, Kind};

/// Each image's texel numbers, and the bindings the module decodes sRGB for (`degamma`).
pub(in crate::services::renderer) type Numbered = (Vec<(u32, TexelNumber)>, Vec<u32>);

/// What a second pass is given: image tables' words, untyped formats, and `Numbered`.
pub(in crate::services::renderer) type Second =
    (Vec<(WordPath, Vec<u32>)>, Vec<UntypedFormat>, Numbered);

/// Fixed-width T# and S# consumers need no temporary vectors. Only the draw's
/// register slice is stable. Resolve and read a table anew at every use, even
/// when the shape plan will visit the same address later (possibly at half width).
fn descriptor<const N: usize>(
    path: &WordPath,
    user: &[u32],
    memory: &dyn GuestAccess,
) -> Result<[u32; N], Error> {
    if path.hops.len() > 1 {
        let words = words_at(path, user, memory, N)?;
        return Ok(std::array::from_fn(|i| words[i]));
    }
    let Some(address) = terminal(path, user, memory, N)? else {
        // terminal checked the entire register range.
        return Ok(std::array::from_fn(|i| user[path.register as usize + i]));
    };
    let mut bytes = [[0; 4]; N];
    measured::read(Kind::Descriptors, address, (N * 4) as u64, || {
        memory.read(address, bytes.as_flattened_mut())
    })
    .map_err(|error| Error::Guest(error.to_string()))?;
    Ok(bytes.map(u32::from_le_bytes))
}

/// The bindings the module decodes sRGB for (`degamma.rs`): its samplers whose S# forces
/// it, and its images whose views decode already.
fn degamma(
    module: &Module,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<u32>, Error> {
    let mut samplers = Vec::new();
    for sampler in &module.resources.samplers {
        let words = descriptor::<4>(&sampler.location, user_data, memory)?;
        samplers.push((sampler.binding, words[0]));
    }
    // No T# is read for a draw none of whose samplers forces it: nearly every draw.
    use super::super::degamma::bindings;
    if bindings(samplers.iter().copied(), std::iter::empty()).is_empty() {
        return Ok(Vec::new());
    }
    let mut images = Vec::new();
    for image in &module.resources.images {
        let words = descriptor(&image.location, user_data, memory)?;
        images.push((image.binding, words));
    }
    Ok(bindings(samplers.into_iter(), images.into_iter()))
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
        let words = descriptor(&image.location, user_data, memory)?;
        let described = Texture::from_words(words);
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

#[cfg(test)]
#[path = "tests/stage_second.rs"]
mod stage_second;
