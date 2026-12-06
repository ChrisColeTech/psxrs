//! A dispatch's image bindings: the memory each T# covers, which the check compares with
//! everything else the dispatch and other work use, and what the device binds.

use shader::{BoundMemory, DispatchModule, MemoryRange, Place, ReadDword};

use super::program::refused;
use crate::model::Error;
use crate::services::renderer::gfx10::dispatch_images::{DispatchTexture, image_memory};

/// Each image's memory, added to `bindings`, and the images. `name` is the program's, as a
/// refusal names it.
pub(super) fn bind(
    (module, name): (&DispatchModule, &str),
    user_data: &[u32],
    read: ReadDword<'_>,
    bindings: &mut Vec<BoundMemory>,
) -> Result<Vec<DispatchTexture>, Error> {
    let shader = |error: shader::Error| refused(&format!("{name} isn't run: {error}"));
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
        let mut uses = module.accesses().iter().filter(|it| it.binding == binding);
        let stored = uses.clone().any(|it| it.stores);
        found.push(DispatchTexture {
            binding,
            words,
            shape,
            stored,
            read: stored && uses.clone().any(|it| !it.stores),
            atomic: uses.any(|it| matches!(it.place, Place::Atomic(_))),
        });
    }
    Ok(found)
}
