//! Imports resolved once (docs/09 P08a): a backend that names its imports by index binds each
//! one to the registry after every function is registered and wrapped, and then calls the
//! bound entry without building a `(module, NID)` key per call. The call goes through the same
//! answer as `Registry::call`: the same function, the same refusal for an unknown import, the
//! same history entry and count. A bound import belongs to the registry that bound it; another
//! registry (or one changed after binding) is bound again.

use super::{Call, Entry, Registry};
use crate::registry_error::RegistryError;
use crate::{Args, Backend, Value};

/// One import resolved against a registry: its names, and its entry (none when the registry
/// has no function by that name, which the call then refuses as `Registry::call` does).
#[derive(Clone)]
pub struct BoundImport {
    module: String,
    nid: String,
    entry: Option<Entry>,
}

impl BoundImport {
    pub fn module(&self) -> &str {
        &self.module
    }

    pub fn nid(&self) -> &str {
        &self.nid
    }

    /// Whether the registry had a function (or a refusal trap) by this name when it was bound.
    pub fn registered(&self) -> bool {
        self.entry.is_some()
    }
}

/// What a bound call carries besides the import: `Call` without the names.
#[derive(Clone, Copy)]
pub struct BoundCall<'a> {
    pub backend: Backend,
    pub thread: u64,
    pub caller: u64,
    pub args: &'a dyn Args,
}

impl Registry {
    /// Resolves `module:nid` once. Bind after the last `register` or `wrap`.
    pub fn bind(&self, module: &str, nid: &str) -> BoundImport {
        let entry = self.entries.get(&(module.to_owned(), nid.to_owned()));
        BoundImport {
            module: module.to_owned(),
            nid: nid.to_owned(),
            entry: entry.cloned(),
        }
    }

    /// Calls a bound import, with no lookup and no key built.
    pub fn call_bound(
        &self,
        bound: &BoundImport,
        call: BoundCall<'_>,
    ) -> Result<Value, RegistryError> {
        let call = Call {
            backend: call.backend,
            thread: call.thread,
            module: &bound.module,
            nid: &bound.nid,
            caller: call.caller,
            args: call.args,
        };
        self.answer(&call, bound.entry.as_ref())
    }
}

#[cfg(test)]
#[path = "tests/bound.rs"]
mod tests;
