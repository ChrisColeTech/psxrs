//! A dispatch that stores into a depth target's stencil plane is refused by name. The plane's
//! memory holds what was drawn once its texels were read back for a dispatch that loads it
//! (`renderer/gfx10/stencil_back.rs`), but the device's image does not take what a dispatch
//! stores in memory, so a store would leave its copy stale without a word.

use shader::{BoundMemory, DispatchModule};

use super::super::Outside;
use super::program::refused;
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;

/// The first binding that `stores` through and whose memory `plane` says is in a stencil plane.
pub(super) fn first_store(
    bindings: &[BoundMemory],
    stores: impl Fn(u32) -> bool,
    plane: impl Fn(u64, u64) -> Option<Target>,
) -> Option<(u32, Target)> {
    bindings.iter().find_map(|bound| {
        let range = bound.range;
        let target = plane(range.address, range.bytes).filter(|_| stores(bound.binding))?;
        Some((bound.binding, target))
    })
}

/// Refuses a dispatch whose module stores through a binding in a depth target's stencil plane.
pub(super) fn refuse_stores(
    module: &DispatchModule,
    bindings: &[BoundMemory],
    outside: Outside<'_>,
) -> Result<(), Error> {
    let Some(source) = outside.source else {
        return Ok(());
    };
    let accesses = module.accesses();
    let stores = |binding: u32| accesses.iter().any(|it| it.binding == binding && it.stores);
    let host = source.host()?;
    let renderer = host.renderer()?;
    let plane = |address, bytes| renderer.stencil_target(address, bytes);
    match first_store(bindings, stores, plane) {
        None => Ok(()),
        Some((binding, target)) => Err(refused(&format!(
            "stores through binding {binding} into the stencil plane of the depth target at \
             {:#x}: the device's copy of the plane would be stale",
            target.address
        ))),
    }
}

#[cfg(test)]
#[path = "tests/stencil.rs"]
mod tests;
