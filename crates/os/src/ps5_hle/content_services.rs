//! libSceContentSearch and libSceContentDelete: a title's search of, and deletion from, the
//! console's media gallery. GTA VI starts and ends both; the searches and deletions themselves
//! are not imported by it and stay unregistered (a call to one stops by name).
//!
//! - `sceContentSearchInit(param)`: the first word is a memory size, not 0 and a multiple of
//!   16 KiB, else INVALID_ARGUMENT; a second Init is ALREADY_INITIALIZED.
//!   `sceContentSearchTerm()`: NOT_INITIALIZED without one.
//! - `sceContentDeleteInitialize(param)`: the heap size at offset 8 must be 16 KiB, else
//!   INVALID_ARGUMENT; ALREADY_INITIALIZED, NOT_INITIALIZED as above.
//!
//! reference-matched: AnyPS5 `libSceContentSearch/Export.cpp:21-23,133-141,228-234` and
//! `libSceContentDelete/Export.cpp:14-31,72-76`, `SceTypes.hpp:1945,2004-2008` (the blocks).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Args, Registry, RegistryError, Value};

/// Per library: its name, error codes (invalid, not initialized, already initialized), the
/// start's NID and name, the end's, and the check of the start's block.
struct Service {
    library: &'static str,
    errors: [u64; 3],
    start: (&'static str, &'static str),
    end: (&'static str, &'static str),
    accepts: fn(&dyn Args, u64) -> Result<bool, RegistryError>,
    /// Search answers ALREADY_INITIALIZED before it reads the block; Delete after.
    checks_started_first: bool,
}

const SEARCH_GRANULE: u64 = 0x4000;
const DELETE_HEAP: u64 = 0x4000;

const SERVICES: [Service; 2] = [
    Service {
        library: "libSceContentSearch",
        errors: [0x809d_1003, 0x809d_1001, 0x809d_1002],
        start: ("dPj4ZtRcIWk", "sceContentSearchInit"),
        end: ("1xSZodB2geA", "sceContentSearchTerm"),
        accepts: |args, param| {
            let size = word(args, param)?;
            Ok(size != 0 && size.is_multiple_of(SEARCH_GRANULE))
        },
        checks_started_first: true,
    },
    Service {
        library: "libSceContentDelete",
        errors: [0x809d_5001, 0x809d_5002, 0x809d_5003],
        start: ("zoxb0wEChEM", "sceContentDeleteInitialize"),
        end: ("5XLSih32qHA", "sceContentDeleteTerminate"),
        accepts: |args, param| Ok(word(args, param + 8)? == DELETE_HEAP),
        checks_started_first: false,
    },
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for service in &SERVICES {
        let started = Arc::new(AtomicBool::new(false));
        let [invalid, not_initialized, already] = service.errors;
        let (open, accepts) = (Arc::clone(&started), service.accepts);
        let checks_first = service.checks_started_first;
        let start = move |args: &dyn Args| {
            if checks_first && open.load(Ordering::Acquire) {
                return Ok(Value::Integer(already));
            }
            let param = args.integer(0).unwrap_or(0);
            if param == 0 || !accepts(args, param)? {
                return Ok(Value::Integer(invalid));
            }
            let first = open.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire);
            Ok(Value::Integer(if first.is_ok() { 0 } else { already }))
        };
        let end = move |_: &dyn Args| {
            let last = started.compare_exchange(true, false, Ordering::AcqRel, Ordering::Acquire);
            Ok(Value::Integer(if last.is_ok() {
                0
            } else {
                not_initialized
            }))
        };
        let ((start_nid, start_name), (end_nid, end_name)) = (service.start, service.end);
        registry.register(service.library, start_nid, start_name, Arc::new(start))?;
        registry.register(service.library, end_nid, end_name, Arc::new(end))?;
    }
    Ok(())
}

fn word(args: &dyn Args, address: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}
