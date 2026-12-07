//! A dispatch's image bindings: the memory each T# covers, which the check compares with
//! everything else the dispatch and other work use, and what the device binds.

use shader::{BoundMemory, DispatchModule, MemoryRange, Place, ReadDword, TexelNumber};

use super::program::refused;
use crate::model::Error;
use crate::services::platform::ImageArray;
use crate::services::renderer::gfx10::dispatch_images::DispatchTexture;
use crate::services::renderer::gfx10::dispatch_targets::Drawn;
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
    (module, drawn): (&DispatchModule, &Drawn),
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
        let (texture, ..) = drawn
            .placed(words)
            .map_err(|error| refused(&format!("binds an image it can't: {error}")))?;
        let number = texel_number(texture.number_format);
        if number != TexelNumber::Float {
            numbers.push((binding, number));
        }
    }
    numbers.sort_by_key(|(binding, _)| *binding);
    Ok(numbers)
}

/// Each bindless table of T#s (`shader::DispatchInputs::table_images`): every entry that isn't
/// zeros made as a sampled image is, at its element of the table's binding, and the table's
/// elements, the null image after the entries included (`ImageArray`). The binding's memory is
/// the span of all its images'; a table of zeros alone has none. An entry of integer texels
/// is refused by name: the module samples floats.
fn tables(
    (module, name, drawn): (&DispatchModule, &str, &Drawn),
    user_data: &[u32],
    read: ReadDword<'_>,
    (bindings, found): (&mut Vec<BoundMemory>, &mut Vec<DispatchTexture>),
) -> Result<Vec<ImageArray>, Error> {
    let shader = |error: shader::Error| refused(&format!("{name} isn't run: {error}"));
    let tables = module.table_image_words(user_data, read).map_err(shader)?;
    let mut arrays = Vec::with_capacity(tables.len());
    for (binding, entries) in tables {
        let plan = module.resources().table_images.iter();
        let Some(shape) = plan
            .clone()
            .find(|it| it.binding == binding)
            .map(|it| it.shape)
        else {
            return Err(refused(&format!(
                "has no bindless table at binding {binding}"
            )));
        };
        let (mut low, mut high) = (u64::MAX, 0);
        for (element, words) in (0..).zip(entries.iter().copied()) {
            if words == [0; 8] {
                continue;
            }
            let what = || format!("entry {element} of the bindless table at binding {binding}");
            let (texture, _, (start, bytes), _) = drawn
                .placed(words)
                .and_then(|placed| {
                    let (texture, .., target) = &placed;
                    let checked = (*target).then(|| drawn.check(texture, shape, (false, true)));
                    checked.transpose().map(|_| placed)
                })
                .map_err(|error| {
                    let what = what();
                    refused(&format!(
                        "{name} binds an image it can't as {what}: {error}"
                    ))
                })?;
            let number = texture.number_format;
            if texel_number(number) != TexelNumber::Float {
                let what = what();
                return Err(refused(&format!(
                    "{name} samples {what}, of number format {number}, as floats"
                )));
            }
            (low, high) = (
                low.min(texture.address + start),
                high.max(texture.address + start + bytes),
            );
            found.push(DispatchTexture {
                binding,
                element,
                words,
                shape,
                stored: false,
                read: false,
                atomic: false,
            });
        }
        if low < high {
            let range = MemoryRange {
                address: low,
                bytes: high - low,
            };
            bindings.push(BoundMemory { binding, range });
        }
        arrays.push((binding, entries.len() as u32 + 1));
    }
    Ok(arrays)
}

/// Each image's memory, added to `bindings`, the images, and the bindless tables' arrays.
/// `name` is the program's, as a refusal names it.
pub(super) fn bind(
    (module, name, drawn): (&DispatchModule, &str, &Drawn),
    user_data: &[u32],
    read: ReadDword<'_>,
    bindings: &mut Vec<BoundMemory>,
) -> Result<(Vec<DispatchTexture>, Vec<ImageArray>), Error> {
    let shader = |error: shader::Error| refused(&format!("{name} isn't run: {error}"));
    let mut found = Vec::new();
    let arrays = tables(
        (module, name, drawn),
        user_data,
        read,
        (bindings, &mut found),
    )?;
    let words = module.image_words(user_data, read).map_err(shader)?;
    for (binding, words) in words {
        let cant = |error: Error| {
            let uses = module.accesses().iter().filter(|it| it.binding == binding);
            let places: Vec<_> = uses.map(|it| (it.stores, it.place)).collect();
            refused(&format!(
                "{name} binds an image it can't at binding {binding} (stores and places: \
                 {places:?}): {error}"
            ))
        };
        let (texture, _, (start, bytes), target) = drawn.placed(words).map_err(cant)?;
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
        let reads = uses.clone().any(|it| !it.stores);
        let (held, number) = (held_number(module, binding), texture.number_format);
        if numbered(module, binding) && held != texel_number(number) {
            let text = format!("binds texels of number format {number} as {held:?}");
            return Err(refused(&text));
        }
        if target {
            drawn
                .check(&texture, shape, (stored, reads))
                .map_err(cant)?;
        }
        found.push(DispatchTexture {
            binding,
            element: 0,
            words,
            shape,
            stored,
            read: stored && reads,
            atomic: uses.clone().any(|it| matches!(it.place, Place::Atomic(_))),
        });
    }
    Ok((found, arrays))
}
