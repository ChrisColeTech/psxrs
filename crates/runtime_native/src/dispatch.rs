use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Args, RuntimeError, Value};

pub type HostFunction = Arc<dyn Fn(&dyn Args) -> Result<Value, RuntimeError> + Send + Sync>;

#[derive(Clone)]
enum Entry {
    Guest(u64),
    Host(HostEntry),
}

#[derive(Clone)]
enum HostEntry {
    Local(HostFunction),
    Shared(os::Registry),
}

#[derive(Clone, Default)]
pub struct EntryTable {
    bundled: BTreeMap<(String, String), u64>,
    host: BTreeMap<(String, String), HostEntry>,
}

impl EntryTable {
    pub fn add_bundled(
        &mut self,
        library: &str,
        nid: &str,
        address: u64,
    ) -> Result<(), RuntimeError> {
        insert_unique(&mut self.bundled, library, nid, address, "bundled export")
    }

    pub fn add_host(
        &mut self,
        library: &str,
        nid: &str,
        function: HostFunction,
    ) -> Result<(), RuntimeError> {
        insert_unique(
            &mut self.host,
            library,
            nid,
            HostEntry::Local(function),
            "host function",
        )
    }

    pub fn add_shared(
        &mut self,
        library: &str,
        nid: &str,
        registry: os::Registry,
    ) -> Result<(), RuntimeError> {
        insert_unique(
            &mut self.host,
            library,
            nid,
            HostEntry::Shared(registry),
            "shared OS function",
        )
    }

    fn resolve(&self, library: &str, nid: &str) -> Result<Entry, RuntimeError> {
        let key = (library.to_owned(), nid.to_owned());
        self.bundled
            .get(&key)
            .copied()
            .map(Entry::Guest)
            .or_else(|| self.host.get(&key).cloned().map(Entry::Host))
            .ok_or_else(|| {
                RuntimeError::new("missing NID", format!("{library}:{nid}"), "not registered")
            })
    }

    pub fn guest_address(&self, library: &str, nid: &str) -> Result<u64, RuntimeError> {
        match self.resolve(library, nid)? {
            Entry::Guest(address) => Ok(address),
            Entry::Host(_) => Err(RuntimeError::new(
                "NID entry",
                format!("{library}:{nid}"),
                "resolved to a host function",
            )),
        }
    }

    pub fn call_host(
        &self,
        library: &str,
        nid: &str,
        args: &dyn Args,
    ) -> Result<Value, RuntimeError> {
        match self.resolve(library, nid)? {
            Entry::Host(HostEntry::Local(function)) => function(args),
            Entry::Host(HostEntry::Shared(registry)) => registry
                .call(os::Call {
                    backend: os::Backend::Native,
                    thread: 0,
                    module: library,
                    nid,
                    caller: 0,
                    args,
                })
                .map_err(|error| {
                    RuntimeError::new("OS NID", format!("{library}:{nid}"), error.to_string())
                }),
            Entry::Guest(address) => Err(RuntimeError::new(
                "NID callback",
                format!("{library}:{nid}"),
                format!("bundled guest target {address:#x} requires native call"),
            )),
        }
    }
}

fn insert_unique<T>(
    entries: &mut BTreeMap<(String, String), T>,
    library: &str,
    nid: &str,
    value: T,
    kind: &'static str,
) -> Result<(), RuntimeError> {
    let key = (library.to_owned(), nid.to_owned());
    if entries.insert(key, value).is_some() {
        return Err(RuntimeError::new(
            kind,
            format!("{library}:{nid}"),
            "duplicate entry",
        ));
    }
    Ok(())
}

#[derive(Clone, Default)]
pub struct RawDispatcher {
    entries: BTreeMap<(String, u64), HostFunction>,
}

impl RawDispatcher {
    pub fn register(
        &mut self,
        trap: &str,
        number: u64,
        function: HostFunction,
    ) -> Result<(), RuntimeError> {
        let key = (trap.to_owned(), number);
        if self.entries.insert(key, function).is_some() {
            return Err(RuntimeError::new(
                "raw dispatcher",
                format!("{trap}:{number}"),
                "duplicate entry",
            ));
        }
        Ok(())
    }

    pub fn call(&self, trap: &str, number: u64, args: &dyn Args) -> Result<Value, RuntimeError> {
        self.entries
            .get(&(trap.to_owned(), number))
            .ok_or_else(|| {
                RuntimeError::new(
                    "unknown raw system call",
                    format!("{trap}:{number}"),
                    "not registered",
                )
            })?(args)
    }
}
