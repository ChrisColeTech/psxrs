use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use super::execution_dynamic::DynamicMappings;
use super::execution_guest_calls::GuestCalls;
use crate::{RawDispatcher, RuntimeError};

#[derive(Clone)]
pub(crate) struct Active {
    pub raw: RawDispatcher,
    pub sites: BTreeMap<u64, (usize, String)>,
    pub imports: BTreeMap<u64, (String, String)>,
    pub registry: os::Registry,
    pub dynamic: DynamicMappings,
    pub guest_calls: GuestCalls,
    pub ranges: Vec<(u64, u64)>,
    pub boundary: Option<u64>,
    pub boundary_hit: Arc<AtomicBool>,
    pub main_thread: u32,
}

pub(crate) struct HandlerConfig {
    pub registry: os::Registry,
    pub imports: BTreeMap<u64, (String, String)>,
    pub dynamic: DynamicMappings,
    pub guest_calls: GuestCalls,
    pub boundary: Option<u64>,
    pub boundary_hit: Arc<AtomicBool>,
    pub main_thread: u32,
}

impl HandlerConfig {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        registry: os::Registry,
        imports: BTreeMap<u64, (String, String)>,
        dynamic: DynamicMappings,
        guest_calls: GuestCalls,
        boundary: Option<u64>,
        boundary_hit: Arc<AtomicBool>,
        main_thread: u32,
    ) -> Self {
        Self {
            registry,
            imports,
            dynamic,
            guest_calls,
            boundary,
            boundary_hit,
            main_thread,
        }
    }
}

static ACTIVE: OnceLock<Mutex<Option<Active>>> = OnceLock::new();

pub(crate) fn current() -> Result<Active, ()> {
    ACTIVE
        .get()
        .ok_or(())?
        .lock()
        .map_err(|_| ())?
        .clone()
        .ok_or(())
}

pub(crate) fn set(value: Active) -> Result<(), RuntimeError> {
    let active = ACTIVE.get_or_init(|| Mutex::new(None));
    let mut guard = active
        .lock()
        .map_err(|_| RuntimeError::new("VEH", "state", "lock poisoned"))?;
    if guard.is_some() {
        return Err(RuntimeError::new("VEH", "state", "runtime already active"));
    }
    *guard = Some(value);
    Ok(())
}

pub(crate) fn clear() {
    if let Some(active) = ACTIVE.get()
        && let Ok(mut guard) = active.lock()
    {
        *guard = None;
    }
}

/// The running guest's own memory: its modules' segments and its mappings.
pub(crate) fn guest_ranges() -> Result<Vec<(u64, u64)>, RuntimeError> {
    let active =
        current().map_err(|()| RuntimeError::new("guest memory", "ranges", "no active runtime"))?;
    let mut ranges = active.ranges;
    ranges.extend(active.dynamic.ranges()?);
    Ok(ranges)
}

pub(crate) fn contains_rip(rip: u64) -> bool {
    current().is_ok_and(|active| {
        active
            .ranges
            .iter()
            .any(|&(start, end)| rip >= start && rip < end)
    })
}
