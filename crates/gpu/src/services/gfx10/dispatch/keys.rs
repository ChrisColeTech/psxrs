//! A dispatch that only stores into a drawn colour target's DCC keys: a fast clear
//! (`renderer/gfx10/dcc_fill.rs`); or one that rewrites a drawn depth surface's HTILE, whose
//! depth no draw of ours wrote (`renderer/gfx10/htile_fill.rs`); or one that only stores into a
//! depth surface's stencil plane, a fill (`renderer/gfx10/stencil_fill.rs`). Its memory there is
//! opened to it, and only there: every other use still goes through the check (`Checked`).
//! After it ran, the target becomes the keys' clear colour, the HTILE's cleared depth or the
//! plane's one byte, or the run stops by name.

use std::sync::atomic::Ordering;

use os::GuestAccess;
use shader::{BoundMemory, DispatchModule};

use super::super::{HostSource, Outside, device};
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Target};

/// The keys a dispatch fills: a binding's range, and the target whose keys hold it.
pub(super) type Filled = Vec<((u64, u64), Target)>;

/// The bindings the module only stores to that lie inside a drawn target's DCC keys.
pub(super) fn filled(
    module: &DispatchModule,
    bindings: &[BoundMemory],
    outside: Outside<'_>,
) -> Result<Filled, Error> {
    let Some(source) = outside.source else {
        return Ok(Vec::new());
    };
    // A load and a store in a depth target's stencil plane would leave the device's copy stale;
    // only a store is a fill (`stencil_fill.rs`).
    super::stencil::refuse_stores(module, bindings, outside)?;
    let accesses = module.accesses();
    let stored_only = |binding: u32| {
        let mut uses = accesses.iter().filter(|access| access.binding == binding);
        let first = uses.next();
        first.is_some_and(|it| it.stores) && uses.all(|it| it.stores)
    };
    // A depth surface's HTILE may also be loaded: it is the console's (`htile_fill.rs`).
    let stores = |binding: u32| {
        let mut uses = accesses.iter().filter(|access| access.binding == binding);
        uses.any(|it| it.stores)
    };
    let host = source.host()?;
    let renderer = host.renderer()?;
    let found = bindings.iter().filter_map(|bound| {
        let (address, bytes, binding) = (bound.range.address, bound.range.bytes, bound.binding);
        let keys = || {
            renderer
                .keys_target(address, bytes)
                .filter(|_| stored_only(binding))
        };
        let htile = || {
            renderer
                .htile_target(address, bytes)
                .filter(|_| stores(binding))
        };
        let stencil = || {
            renderer
                .stencil_target(address, bytes)
                .filter(|_| stored_only(binding))
        };
        let target = keys().or_else(htile).or_else(stencil)?;
        Some(((address, bytes), target))
    });
    Ok(found.collect())
}

/// Whether a use of `bytes` at `address` is the memory's check's, or a filled range's.
pub(super) fn check(
    filled: &Filled,
    (source, guest): (Option<&dyn HostSource>, &dyn GuestAccess),
    address: u64,
    bytes: u64,
) -> Result<(), String> {
    let inside = |((at, size), _): &((u64, u64), Target)| {
        address >= *at && address.saturating_add(bytes) <= at + size
    };
    match filled.iter().any(inside) {
        true => Ok(()),
        false => device::check_memory((source, guest), address, bytes),
    }
}

/// After the dispatch: each filled target becomes its keys' colour.
pub(super) fn apply(filled: &Filled, outside: Outside<'_>) -> Result<(), Error> {
    let Some(source) = outside.source else {
        return Ok(());
    };
    for (range, target) in filled {
        let host = source.host()?;
        let mut renderer = host.renderer()?;
        match target.layout.format {
            Format::Depth(_) if renderer.stencil_target(range.0, range.1).is_some() => {
                renderer.stencil_filled(target, *range, outside.guest)?;
            }
            Format::Depth(_) => {
                let point = outside.points.load(Ordering::Relaxed);
                renderer.htile_filled(target, *range, (outside.guest, point))?;
            }
            Format::Color { .. } => renderer.keys_filled(target, *range, outside.guest)?,
        }
    }
    Ok(())
}
