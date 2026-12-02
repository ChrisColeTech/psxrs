//! The modules a title loads while it runs, from the lift manifest: what `os::late_modules` loads
//! them with, what a call into one that is not loaded does, and where nothing is ever mapped.

use std::ops::Range;
use std::sync::Arc;

use os::late_modules::LoadableModule;
use os::{ModuleRecord, Registry, RegistryError};
use relinker::ImportResolution::Deferred;

use crate::lift::{Manifest, relink};

const FUNCTION: u8 = 2;

/// The build's modules in its order, as `records` are.
pub fn loadable(
    manifest: &Manifest,
    records: &[ModuleRecord],
) -> Result<Vec<LoadableModule>, RegistryError> {
    let failed = |what: &str, why: &str| RegistryError::new("late modules", what, why);
    let addends = manifest.link.as_ref().map(|link| &link.addends);
    let late = manifest
        .runtime_modules
        .iter()
        .any(|module| module.late.is_some());
    let plans = match addends.filter(|addends| addends.len() == manifest.imports.len()) {
        Some(addends) => relink::native(manifest, addends).imports,
        None if late => return Err(failed("imports", "the build does not record their addends")),
        None => Vec::new(),
    };
    let mut modules = Vec::with_capacity(records.len());
    for (module, record) in manifest.runtime_modules.iter().zip(records) {
        let exports = || {
            let exports = manifest.exports.iter();
            exports.filter(|export| export.module == module.path)
        };
        let mut slots = Vec::new();
        let deferred = plans.iter().filter(|plan| plan.resolution == Deferred);
        for plan in deferred.filter(|plan| plan.provider.as_ref() == Some(&module.path)) {
            let found = exports().find(|export| export.provides(plan));
            let what = format!("{}: {}:{}", module.path, plan.library, plan.nid);
            let export = found.ok_or_else(|| failed(&what, "it does not export it"))?;
            slots.push((plan.slot, export.address.wrapping_add_signed(plan.addend)));
        }
        modules.push(LoadableModule {
            path: module.path.clone(),
            main: module.main,
            late: module.late.is_some(),
            refused: module.late.as_ref().and_then(|late| late.refused.clone()),
            start: module.initializer,
            stop: module.finalizer,
            exports: exports()
                .map(|export| (export.nid.clone(), export.address))
                .collect(),
            slots,
            gate: record.gate.clone(),
        });
    }
    Ok(modules)
}

/// Makes each function imported from a late module stop by name, for a call before the load. Call
/// this after every other function is registered: one that the HLE also has is not settled.
pub fn register_unloaded(
    registry: &mut Registry,
    manifest: &Manifest,
) -> Result<(), RegistryError> {
    let mut added = std::collections::BTreeSet::new();
    let imports = manifest.imports.iter();
    let deferred = imports.filter(|one| one.resolution == Deferred && one.symbol_kind == FUNCTION);
    for import in deferred {
        let (library, nid) = (import.library.as_str(), import.nid.as_str());
        if !added.insert((library, nid)) {
            continue;
        }
        let name = os::nid_name(library, nid).unwrap_or(nid);
        let provider = import.provider.clone().unwrap_or_default();
        let identity = format!("{library}:{nid}:{name}");
        if registry.contains(library, nid) {
            let both = format!("{provider} exports it, and this program implements it too");
            return Err(RegistryError::new("late modules", identity, both));
        }
        let stop = move |_: &dyn os::Args| {
            let why = format!("{provider} is not loaded, and the title called a function of it");
            Err(RegistryError::new("Not loaded", &identity, why))
        };
        registry.register(library, nid, name, Arc::new(stop))?;
    }
    Ok(())
}

/// Where the slots of late modules' data point until the load. Nothing may be mapped there, in a
/// title that has any; the range is empty for the others.
pub fn closed(manifest: &Manifest) -> Range<u64> {
    let mut imports = manifest.imports.iter();
    match imports.any(|one| one.resolution == Deferred && one.symbol_kind != FUNCTION) {
        true => relinker::constants::LATE_UNBOUND,
        false => 0..0,
    }
}

#[cfg(test)]
#[path = "tests/late_modules.rs"]
mod tests;
