//! What a dispatch module takes an image binding's texels as (`images.rs`).

use shader::{DispatchModule, Place, TexelNumber};

/// Whether the module's texels of `binding` are its T#'s numbers: not when it combines them
/// atomically (an atomic's image is `R32ui` whatever its T# says).
pub(super) fn numbered(module: &DispatchModule, binding: u32) -> bool {
    let mut uses = module.accesses().iter().filter(|it| it.binding == binding);
    !uses.any(|it| matches!(it.place, Place::Atomic(_)))
}

/// What the module takes `binding`'s texels as.
pub(super) fn held_number(module: &DispatchModule, binding: u32) -> TexelNumber {
    let numbers = module.texel_numbers().iter();
    let found = numbers.clone().find(|(at, _)| *at == binding);
    found.map_or(TexelNumber::Float, |(_, number)| *number)
}
