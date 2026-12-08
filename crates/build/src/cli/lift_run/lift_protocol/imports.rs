//! The host's import indexes: a request names its import by index into the manifest's host
//! imports, sorted and without repeats. Each index is bound once to the run's registry
//! (docs/09 P08a), so a call finds its entry by the index alone.

use os::{BoundImport, Registry};

use crate::lift::Manifest;

/// The runner's index for the runtime's own thread-finish call (`LX_KEY_NEXT`), which is no
/// title's import.
const KEY_NEXT_INDEX: usize = u32::MAX as usize;
/// The runner's indexes for F6's calls that make static objects (`LX_SYNC_MAKE` in the runner),
/// in `os::startup_mutex::make::PROTOCOL`'s order.
pub(crate) const SYNC_MAKE_INDEX: usize = 0xffff_fff0;

/// The run's host imports bound to its registry, by index. Built after the registry is
/// complete; a new registry gets a new table.
pub(crate) struct Bound {
    imports: Vec<BoundImport>,
    key_next: BoundImport,
    makes: Vec<BoundImport>,
}

impl Bound {
    pub(crate) fn new(registry: &Registry, hosts: &[(&str, &str)]) -> Self {
        let runtime = os::RUNTIME_LIBRARY;
        Self {
            imports: hosts
                .iter()
                .map(|&(library, nid)| registry.bind(library, nid))
                .collect(),
            key_next: registry.bind(os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT),
            makes: os::startup_mutex::make::PROTOCOL
                .iter()
                .map(|name| registry.bind(runtime, name))
                .collect(),
        }
    }

    /// The import a request's index names.
    pub(crate) fn get(&self, index: usize) -> Result<&BoundImport, String> {
        if index == KEY_NEXT_INDEX {
            return Ok(&self.key_next);
        }
        if let Some(call) = index.checked_sub(SYNC_MAKE_INDEX) {
            return self
                .makes
                .get(call)
                .ok_or_else(|| format!("F6 make index {index} is invalid"));
        }
        self.imports
            .get(index)
            .ok_or_else(|| format!("import context index {index} is invalid"))
    }
}

pub(crate) fn host_imports(manifest: &Manifest) -> Vec<(&str, &str)> {
    let mut values: Vec<_> = manifest
        .imports
        .iter()
        .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
        .filter(|import| import.symbol_kind == 2)
        .map(|import| (import.library.as_str(), import.nid.as_str()))
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}

/// Each import index's name, for the sampler's lines (the NID when it has no name).
#[cfg(windows)]
pub(super) fn names(hosts: &[(&str, &str)]) -> Vec<String> {
    hosts
        .iter()
        .map(|&(library, nid)| os::nid_name(library, nid).unwrap_or(nid).to_owned())
        .collect()
}
