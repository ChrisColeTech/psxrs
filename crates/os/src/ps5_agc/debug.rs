//! `sceAgcDebugRaiseException(id)`: a title's report to development tools. A retail console
//! carries on; the call answers 0 and the caller goes on. The id is written to the log, which
//! is where a developer would see it here.
//!
//! reference-matched: rps5e `agc/driver.rs:610-613` and AnyPS5 `Misc/src/Debug.cpp` (both log
//! the id and answer 0; AnyPS5's test checks that the caller is not stopped).

use super::{Row, value};

pub(super) const FUNCTIONS: [Row; 1] = [("T6xuVw0KUJo", "sceAgcDebugRaiseException", 1, |args| {
    let id = value(args, 0) as u32;
    eprintln!("psxrs: sceAgcDebugRaiseException {id:#010x}");
    Ok(0)
})];
