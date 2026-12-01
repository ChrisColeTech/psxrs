//! Extending a registered function: a family that adds to another's call (file descriptors
//! behind the console's `write`, the save family's session behind the initialize calls).

use std::sync::Arc;

use super::{HostFunction, Registry};

impl Registry {
    /// Replaces an implemented function by `wrap` of it. False: nothing to wrap.
    pub(crate) fn wrap(
        &mut self,
        module: &str,
        nid: &str,
        wrap: impl FnOnce(HostFunction) -> HostFunction,
    ) -> bool {
        let entry = self.entries.get_mut(&(module.to_owned(), nid.to_owned()));
        let Some(entry) = entry.filter(|entry| entry.implemented) else {
            return false;
        };
        entry.function = wrap(Arc::clone(&entry.function));
        true
    }
}
