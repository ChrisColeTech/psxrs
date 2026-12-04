//! What a stage's second pass is given (`stages.rs`): the words of its image descriptors
//! behind pointers, and each untyped format load's format.

use os::GuestAccess;
use shader::{UntypedFormat, WordPath};

use super::super::module_key::SHAPE_BITS;
use super::super::modules::{Module, Modules};
use crate::model::Error;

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
            let word = words.next()?.get(3).copied().unwrap_or_default();
            UntypedFormat::of_gfx7(word).map_err(|error| Error::Shader(error.to_string()))
        });
        each.collect()
    })
}
