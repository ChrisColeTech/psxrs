//! Whether a module is loaded, shared by the calls that load it and the queries that report it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Always open by default, for a module that is started with the program.
#[derive(Clone, Debug, Default)]
pub struct LoadGate(Option<Arc<AtomicBool>>);

/// Equal when both are always open or both are the same module's.
impl PartialEq for LoadGate {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for LoadGate {}

impl LoadGate {
    /// The gate of a late module, closed until it is loaded.
    pub fn closed() -> Self {
        Self(Some(Arc::default()))
    }

    pub(crate) fn is_open(&self) -> bool {
        self.0
            .as_ref()
            .is_none_or(|open| open.load(Ordering::SeqCst))
    }

    pub(super) fn set(&self, open: bool) {
        if let Some(gate) = &self.0 {
            gate.store(open, Ordering::SeqCst);
        }
    }
}
