mod bound;
mod history;
pub(crate) mod lifecycle;
mod sync_trace;
mod wrap;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::registry_error::RegistryError;
use crate::{Args, Backend, Value};
pub use bound::{BoundCall, BoundImport};
use history::History;

pub type HostFunction = Arc<dyn Fn(&dyn Args) -> Result<Value, RegistryError> + Send + Sync>;
pub type LifecycleStop = Arc<dyn Fn() + Send + Sync>;

/// Kind carried by refusals raised while a lifecycle stop breaks blocked waiters.
pub const LIFECYCLE_STOP: &str = "lifecycle-stop";

#[derive(Clone)]
struct Entry {
    name: String,
    function: HostFunction,
    argument_count: usize,
    implemented: bool,
}

#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub backend: Backend,
    pub thread: u64,
    pub module: &'a str,
    pub nid: &'a str,
    pub caller: u64,
    pub args: &'a dyn Args,
}

#[derive(Clone, Default)]
pub struct Registry {
    entries: BTreeMap<(String, String), Entry>,
    history: Arc<History>,
    stop: Arc<Mutex<Option<LifecycleStop>>>,
    lifecycle: Arc<lifecycle::Lifecycle>,
    sync_trace: sync_trace::Config,
}

impl Registry {
    pub(crate) fn lifecycle(&self) -> Arc<lifecycle::Lifecycle> {
        Arc::clone(&self.lifecycle)
    }

    /// Installs the lifecycle stop invoked when a backend tears down a session.
    pub fn set_lifecycle_stop(&self, stop: LifecycleStop) -> Result<(), RegistryError> {
        self.stop
            .lock()
            .map_err(|_| RegistryError::new("lifecycle stop", "state", "lock poisoned"))?
            .replace(stop);
        Ok(())
    }

    /// Breaks every blocked HLE waiter with a named refusal; a registry without
    /// blocking HLE has nothing to break and returns without action.
    pub fn stop_lifecycle(&self) {
        self.lifecycle.stop();
        let stop = self.stop.lock().ok().and_then(|state| state.clone());
        if let Some(stop) = stop {
            stop();
        }
    }

    /// Whether `stop_lifecycle` has run: the session is being torn down by its host.
    pub fn lifecycle_stopped(&self) -> bool {
        self.lifecycle.stopped()
    }

    /// The implemented function registered for `module:nid`, for an export that is another
    /// library's same work (`libScePosix` over `libkernel`).
    pub(crate) fn function(&self, module: &str, nid: &str) -> Option<HostFunction> {
        self.entries
            .get(&(module.to_owned(), nid.to_owned()))
            .filter(|entry| entry.implemented)
            .map(|entry| Arc::clone(&entry.function))
    }

    pub fn contains(&self, module: &str, nid: &str) -> bool {
        self.entries
            .contains_key(&(module.to_owned(), nid.to_owned()))
    }

    pub fn register_unimplemented(
        &mut self,
        module: &str,
        nid: &str,
        name: &str,
    ) -> Result<(), RegistryError> {
        let identity = format!("{module}:{nid}:{name}");
        self.insert(
            module,
            nid,
            Entry {
                name: name.to_owned(),
                function: Arc::new(move |_| {
                    Err(RegistryError::new(
                        "Unimplemented",
                        &identity,
                        "no sourced implementation",
                    ))
                }),
                argument_count: 6,
                implemented: false,
            },
        )
    }

    pub fn register(
        &mut self,
        module: &str,
        nid: &str,
        name: &str,
        function: HostFunction,
    ) -> Result<(), RegistryError> {
        self.register_with_arity(module, nid, name, 6, function)
    }

    pub fn register_with_arity(
        &mut self,
        module: &str,
        nid: &str,
        name: &str,
        argument_count: usize,
        function: HostFunction,
    ) -> Result<(), RegistryError> {
        self.insert(
            module,
            nid,
            Entry {
                name: name.to_owned(),
                function,
                argument_count,
                implemented: true,
            },
        )
    }

    /// The (module, NID, name) inventory of implemented entries, excluding refusal traps;
    /// the static bring-up diff compares a title's imports against exactly this set.
    pub fn implemented(&self) -> Vec<(&str, &str, &str)> {
        self.entries
            .iter()
            .filter(|(_, entry)| entry.implemented)
            .map(|((module, nid), entry)| (module.as_str(), nid.as_str(), entry.name.as_str()))
            .collect()
    }

    fn insert(&mut self, module: &str, nid: &str, entry: Entry) -> Result<(), RegistryError> {
        let key = (module.to_owned(), nid.to_owned());
        let name = entry.name.clone();
        if self.entries.insert(key, entry).is_some() {
            return Err(RegistryError::new(
                "duplicate NID",
                format!("{module}:{nid}"),
                name,
            ));
        }
        Ok(())
    }

    pub fn call(&self, call: Call<'_>) -> Result<Value, RegistryError> {
        let key = (call.module.to_owned(), call.nid.to_owned());
        self.answer(&call, self.entries.get(&key))
    }

    /// The one answer for a looked-up call and a bound one (`bound.rs`).
    fn answer(&self, call: &Call<'_>, entry: Option<&Entry>) -> Result<Value, RegistryError> {
        let trace = sync_trace::enter(&self.sync_trace, call, entry);
        let result = entry.map_or_else(
            || {
                Err(RegistryError::new(
                    "unknown import",
                    format!("{}:{}", call.module, call.nid),
                    "not registered",
                ))
            },
            |entry| (entry.function)(call.args),
        );
        self.history.record(call, entry, &result);
        if let Some(trace) = trace {
            trace.leave(&result);
        }
        result
    }
}
