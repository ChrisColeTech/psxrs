//! The host's import indexes: a request names its import by index into the manifest's host
//! imports, sorted and without repeats.

use crate::lift::Manifest;

/// The runner's index for the runtime's own thread-finish call (`LX_KEY_NEXT`), which is no
/// title's import.
const KEY_NEXT_INDEX: usize = u32::MAX as usize;

/// The (library, NID) a request's import index names.
pub(super) fn import_of<S: AsRef<str>>(
    hosts: &[(S, S)],
    index: usize,
) -> Result<(&str, &str), String> {
    if index == KEY_NEXT_INDEX {
        return Ok((os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT));
    }
    hosts
        .get(index)
        .map(|(library, nid)| (library.as_ref(), nid.as_ref()))
        .ok_or_else(|| format!("import context index {index} is invalid"))
}

pub(super) fn host_imports(manifest: &Manifest) -> Vec<(&str, &str)> {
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
pub(super) fn names(hosts: &[(&str, &str)]) -> Vec<String> {
    hosts
        .iter()
        .map(|&(library, nid)| os::nid_name(library, nid).unwrap_or(nid).to_owned())
        .collect()
}
