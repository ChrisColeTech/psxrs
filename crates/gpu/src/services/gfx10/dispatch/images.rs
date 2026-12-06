//! A dispatch's image bindings: the memory each T# covers, which the check compares with
//! everything else the dispatch and other work use, and what the device binds.

use shader::{BoundMemory, DispatchModule, MemoryRange, Place, ReadDword, TexelNumber};

use super::program::refused;
use crate::model::Error;
use crate::services::renderer::gfx10::dispatch_images::{DispatchTexture, image_memory};
use crate::services::renderer::textures::integer_formats::texel_number;

/// Whether the module's texels of `binding` are its T#'s numbers: not when it combines them
/// atomically (an atomic's image is `R32ui` whatever its T# says).
fn numbered(module: &DispatchModule, binding: u32) -> bool {
    let mut uses = module.accesses().iter().filter(|it| it.binding == binding);
    !uses.any(|it| matches!(it.place, Place::Atomic(_)))
}

/// What the module takes `binding`'s texels as.
fn held_number(module: &DispatchModule, binding: u32) -> TexelNumber {
    let numbers = module.texel_numbers().iter();
    let found = numbers.clone().find(|(at, _)| *at == binding);
    found.map_or(TexelNumber::Float, |(_, number)| *number)
}

/// The numbers the T#s of the module's images hold (`numbered`), by binding, where they are
/// integers: the module the dispatch needs is compiled for them (`program.rs`).
pub(super) fn texel_numbers(
    module: &DispatchModule,
    user_data: &[u32],
    read: ReadDword<'_>,
) -> Result<Vec<(u32, TexelNumber)>, Error> {
    let shader = |error: shader::Error| refused(&format!("isn't run: {error}"));
    let words = module.image_words(user_data, read).map_err(shader)?;
    let mut numbers = Vec::new();
    for (binding, words) in words {
        if !numbered(module, binding) {
            continue;
        }
        let (texture, ..) = image_memory(words)
            .map_err(|error| refused(&format!("binds an image it can't: {error}")))?;
        let number = texel_number(texture.number_format);
        if number != TexelNumber::Float {
            numbers.push((binding, number));
        }
    }
    numbers.sort_by_key(|(binding, _)| *binding);
    Ok(numbers)
}

/// Each image's memory, added to `bindings`, and the images. `name` is the program's, as a
/// refusal names it.
pub(super) fn bind(
    (module, name): (&DispatchModule, &str),
    user_data: &[u32],
    read: ReadDword<'_>,
    bindings: &mut Vec<BoundMemory>,
) -> Result<Vec<DispatchTexture>, Error> {
    let shader = |error: shader::Error| refused(&format!("{name} isn't run: {error}"));
    // The module and its check take a bindless table of T#s (`shader::DispatchInputs::
    // table_images`); the device side binds no image arrays in a dispatch yet.
    if !module.resources().table_images.is_empty() {
        let reason = "samples a bindless table of T#s, which a dispatch can't bind yet";
        return Err(refused(&format!("{name} {reason}")));
    }
    let words = module.image_words(user_data, read).map_err(shader)?;
    let mut found = Vec::with_capacity(words.len());
    for (binding, words) in words {
        let (texture, _, (start, bytes)) = image_memory(words).map_err(|error| {
            let uses = module.accesses().iter().filter(|it| it.binding == binding);
            let places: Vec<_> = uses.map(|it| (it.stores, it.place)).collect();
            refused(&format!(
                "{name} binds an image it can't at binding {binding} (stores and places: \
                 {places:?}): {error}"
            ))
        })?;
        let range = MemoryRange {
            address: texture.address + start,
            bytes,
        };
        bindings.push(BoundMemory { binding, range });
        // A T# in draw words, or one the dispatch works out (`built_images`).
        let resources = module.resources();
        let planned = resources.images.iter().map(|it| (it.binding, it.shape));
        let mut planned = planned.chain(
            resources
                .built_images
                .iter()
                .map(|it| (it.binding, it.shape)),
        );
        let Some((_, shape)) = planned.find(|it| it.0 == binding) else {
            return Err(refused(&format!("has no image at binding {binding}")));
        };
        let uses = module.accesses().iter().filter(|it| it.binding == binding);
        let stored = uses.clone().any(|it| it.stores);
        let (held, number) = (held_number(module, binding), texture.number_format);
        if numbered(module, binding) && held != texel_number(number) {
            let text = format!("binds texels of number format {number} as {held:?}");
            return Err(refused(&text));
        }
        found.push(DispatchTexture {
            binding,
            words,
            shape,
            stored,
            read: stored && uses.clone().any(|it| !it.stores),
            atomic: uses.clone().any(|it| matches!(it.place, Place::Atomic(_))),
        });
    }
    Ok(found)
}
