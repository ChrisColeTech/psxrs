use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::sync::{Arc, Mutex};

use crate::args::summary;
use crate::{Args, Backend, ImportTrace, TraceResult, Value};

pub type HostFunction = Arc<dyn Fn(&dyn Args) -> Result<Value, RegistryError> + Send + Sync>;
pub type LifecycleStop = Arc<dyn Fn() + Send + Sync>;

/// Kind carried by refusals raised while a lifecycle stop breaks blocked waiters.
pub const LIFECYCLE_STOP: &str = "lifecycle-stop";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryError {
    pub kind: &'static str,
    pub import: String,
    pub detail: String,
}

impl RegistryError {
    pub fn new(kind: &'static str, import: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind,
            import: import.into(),
            detail: detail.into(),
        }
    }
}

impl Display for RegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} {}: {}", self.kind, self.import, self.detail)
    }
}

impl std::error::Error for RegistryError {}

#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub backend: Backend,
    pub thread: u64,
    pub module: &'a str,
    pub nid: &'a str,
    pub caller: u64,
    pub args: &'a dyn Args,
}

#[derive(Clone)]
struct Entry {
    name: String,
    function: HostFunction,
    argument_count: usize,
}

#[derive(Clone, Default)]
pub struct Registry {
    entries: BTreeMap<(String, String), Entry>,
    trace: Arc<Mutex<Vec<ImportTrace>>>,
    stop: Arc<Mutex<Option<LifecycleStop>>>,
}

impl Registry {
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
        let stop = self.stop.lock().ok().and_then(|state| state.clone());
        if let Some(stop) = stop {
            stop();
        }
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
        self.register(
            module,
            nid,
            name,
            Arc::new(move |_| {
                Err(RegistryError::new(
                    "Unimplemented",
                    &identity,
                    "no sourced implementation",
                ))
            }),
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
        let key = (module.to_owned(), nid.to_owned());
        let entry = Entry {
            name: name.to_owned(),
            function,
            argument_count,
        };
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
        let entry = self.entries.get(&key);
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
        let trace_result = match &result {
            Ok(Value::Integer(value)) => TraceResult::Return(format!("integer:{value:#x}")),
            Ok(Value::Float(value)) => TraceResult::Return(format!("float:{:#x}", value.to_bits())),
            Err(error) => TraceResult::Error(error.to_string()),
        };
        if let Ok(mut trace) = self.trace.lock() {
            let sequence = trace.len() as u64;
            trace.push(ImportTrace {
                sequence,
                backend: call.backend,
                thread: call.thread,
                module: call.module.to_owned(),
                nid: call.nid.to_owned(),
                name: entry.map(|value| value.name.clone()),
                caller: call.caller,
                args: summary(call.args, entry.map_or(6, |value| value.argument_count)),
                result: trace_result,
            });
        }
        result
    }

    pub fn trace(&self) -> Result<Vec<ImportTrace>, RegistryError> {
        self.trace
            .lock()
            .map(|trace| trace.clone())
            .map_err(|_| RegistryError::new("import trace", "registry", "trace lock is poisoned"))
    }

    pub fn clear_trace(&self) -> Result<(), RegistryError> {
        self.trace
            .lock()
            .map(|mut trace| trace.clear())
            .map_err(|_| RegistryError::new("import trace", "registry", "trace lock is poisoned"))
    }
}
