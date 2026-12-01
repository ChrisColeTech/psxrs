//! What a registry keeps about the calls it answered: an entry each, until it is told to keep
//! none. Every call is counted either way.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::{Call, Entry, Registry};
use crate::args::summary;
use crate::registry_error::RegistryError;
use crate::{ImportTrace, TraceResult, Value};

#[derive(Default)]
pub(super) struct History {
    answered: AtomicU64,
    forgets: AtomicBool,
    entries: Mutex<Vec<ImportTrace>>,
}

impl History {
    pub(super) fn record(
        &self,
        call: &Call<'_>,
        entry: Option<&Entry>,
        result: &Result<Value, RegistryError>,
    ) {
        if self.forgets.load(Ordering::Relaxed) {
            self.answered.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let trace_result = match result {
            Ok(Value::Integer(value)) => TraceResult::Return(format!("integer:{value:#x}")),
            Ok(Value::Float(value)) => TraceResult::Return(format!("float:{:#x}", value.to_bits())),
            Err(error) => TraceResult::Error(error.to_string()),
        };
        if let Ok(mut entries) = self.entries.lock() {
            entries.push(ImportTrace {
                // Taken under the lock, so an entry's number is its place.
                sequence: self.answered.fetch_add(1, Ordering::Relaxed),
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
    }
}

impl Registry {
    /// Keeps no entry for the calls from here on, and drops the ones kept: for a run that has
    /// no end, whose entries nothing reads. Calls are still counted.
    pub fn forget_calls(&self) -> Result<(), RegistryError> {
        self.history.forgets.store(true, Ordering::Relaxed);
        *self.kept()? = Vec::new();
        Ok(())
    }

    /// How many calls were answered since the start (or the last `clear_trace`).
    pub fn calls(&self) -> u64 {
        self.history.answered.load(Ordering::Relaxed)
    }

    pub fn trace(&self) -> Result<Vec<ImportTrace>, RegistryError> {
        self.kept().map(|entries| entries.clone())
    }

    pub fn clear_trace(&self) -> Result<(), RegistryError> {
        let mut entries = self.kept()?;
        entries.clear();
        self.history.answered.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn kept(&self) -> Result<std::sync::MutexGuard<'_, Vec<ImportTrace>>, RegistryError> {
        self.history
            .entries
            .lock()
            .map_err(|_| RegistryError::new("import trace", "registry", "trace lock is poisoned"))
    }
}

#[cfg(test)]
#[path = "tests/history.rs"]
mod tests;
