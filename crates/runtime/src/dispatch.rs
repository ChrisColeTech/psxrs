use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DispatchError(pub u64);

impl Display for DispatchError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown_indirect_target_{:#x}", self.0)
    }
}

impl std::error::Error for DispatchError {}

/// Deterministic mapping keyed by the exact guest byte address.
#[derive(Clone, Debug, Default)]
pub struct DispatchTable<T> {
    entries: BTreeMap<u64, T>,
}

impl<T> DispatchTable<T> {
    pub fn insert(&mut self, address: u64, value: T) -> Option<T> {
        self.entries.insert(address, value)
    }

    pub fn get(&self, address: u64) -> Result<&T, DispatchError> {
        self.entries.get(&address).ok_or(DispatchError(address))
    }

    pub fn addresses(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries.keys().copied()
    }
}
