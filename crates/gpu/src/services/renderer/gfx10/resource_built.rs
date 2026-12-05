//! The V#s, S#s and T#s a program builds in its registers (`shader::BuiltResource`,
//! `shader::BuiltImageResource`, a T# loaded from a bindless table among them): worked out
//! for the draw from its user data and the memory its tables are in, then bound as a buffer,
//! a sampler or a texture is.

use shader::{CompiledShader, ResourcePlan};

use super::{Sources, sampler_bound};
use crate::model::Error;
use crate::services::renderer::request::Bound;

/// Each built descriptor's binding.
pub(super) fn bound(
    program: &CompiledShader,
    plan: &ResourcePlan,
    sources: Sources<'_>,
) -> Result<Vec<(u32, Bound)>, Error> {
    if plan.built.is_empty() && plan.built_images.is_empty() {
        return Ok(Vec::new());
    }
    let mut reason = None;
    let mut word = |address: u64| {
        let mut bytes = [0; 4];
        let read = sources.guest.memory.read(address, &mut bytes);
        read.map_err(|error| reason.get_or_insert(error)).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let words = program.built_descriptors(sources.user_data, &mut word);
    let images = program.built_images(sources.user_data, &mut word);
    if let Some(reason) = reason {
        return Err(Error::Guest(format!("a built descriptor: {reason}")));
    }
    let failed = |error: shader::Error| Error::Shader(format!("a built descriptor: {error}"));
    let (words, images) = (words.map_err(failed)?, images.map_err(failed)?);
    let pairs = plan.built.iter().zip(words);
    let mut found = pairs
        .map(|(planned, words)| {
            let made = match planned.sampler {
                true => sampler_bound(words)?,
                false => sources.buffer(words)?,
            };
            Ok((planned.binding, made))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    for (planned, words) in plan.built_images.iter().zip(images) {
        found.push((planned.binding, sources.texture(words, planned.shape)?));
    }
    Ok(found)
}
