//! A dispatch that only stores into a drawn colour target's DCC keys: a fast clear
//! (`renderer/gfx10/dcc_fill.rs`). Its memory there is opened to it, and only there: every
//! other use still goes through the check (`Checked`). After it ran, the target becomes the
//! keys' clear colour, or the run stops by name.

use os::GuestAccess;
use shader::{BoundMemory, DispatchModule};

use super::super::{HostSource, Outside, device};
use crate::model::Error;
use crate::model::gfx10::surfaces::Target;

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
    let accesses = module.accesses();
    let stored_only = |binding: u32| {
        let mut uses = accesses.iter().filter(|access| access.binding == binding);
        let first = uses.next();
        first.is_some_and(|it| it.stores) && uses.all(|it| it.stores)
    };
    let host = source.host()?;
    let renderer = host.renderer()?;
    let found = bindings.iter().filter(|bound| stored_only(bound.binding));
    let found = found.filter_map(|bound| {
        let (address, bytes) = (bound.range.address, bound.range.bytes);
        let target = renderer.keys_target(address, bytes)?;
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
    for (_, target) in filled {
        let host = source.host()?;
        host.renderer()?.keys_filled(target, outside.guest)?;
    }
    Ok(())
}
