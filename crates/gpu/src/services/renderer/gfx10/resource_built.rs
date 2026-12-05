//! The V#s and S#s a program builds in its registers (`shader::BuiltResource`): worked out
//! for the draw from its user data and the memory its tables are in, then bound as a buffer
//! or a sampler is.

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
    if plan.built.is_empty() {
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
    if let Some(reason) = reason {
        return Err(Error::Guest(format!("a built descriptor: {reason}")));
    }
    let words = words.map_err(|error| Error::Shader(format!("a built descriptor: {error}")))?;
    let pairs = plan.built.iter().zip(words);
    pairs
        .map(|(planned, words)| {
            let made = match planned.sampler {
                true => sampler_bound(words)?,
                false => sources.buffer(words)?,
            };
            Ok((planned.binding, made))
        })
        .collect()
}
