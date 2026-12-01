//! libSceRemoteplay, for a console no Remote Play client ever connects to. The library is
//! started and ended; a title's prohibition of Remote Play is checked against that state
//! and has nothing further to act on.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceRemoteplay/Export.cpp:11-15` (codes, the
//! smallest heap), `:64-76` (initialize: a second start is refused, a heap that is given
//! must hold 0x1800 bytes; terminate needs a started library), `:257-261` (prohibit needs a
//! started library); rps5e `ps5hle/src/remoteplay.rs` (no client ever connects);
//! shadPS4Plus `remote_play/remoteplay.cpp:167-170` (prohibit answers 0).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceRemoteplay";
const INVALID_ARGUMENT: u64 = 0x80fc_0001;
const ALREADY_INITIALIZED: u64 = 0x80fc_0003;
const NOT_INITIALIZED: u64 = 0x80fc_0004;
const MINIMUM_HEAP: u64 = 0x1800;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let started = Arc::new(AtomicBool::new(false));
    let shared = Arc::clone(&started);
    registry.register_with_arity(
        LIB,
        "k1SwgkMSOM8",
        "sceRemoteplayInitialize",
        2,
        Arc::new(move |args| {
            let heap = args.integer(0).unwrap_or(0);
            let size = args.integer(1).unwrap_or(0);
            let code = if shared.load(Ordering::SeqCst) {
                ALREADY_INITIALIZED
            } else if heap != 0 && size < MINIMUM_HEAP {
                INVALID_ARGUMENT
            } else {
                shared.store(true, Ordering::SeqCst);
                0
            };
            Ok(Value::Integer(code))
        }),
    )?;
    let shared = Arc::clone(&started);
    registry.register_with_arity(
        LIB,
        "BOwybKVa3Do",
        "sceRemoteplayTerminate",
        0,
        Arc::new(move |_| {
            let ended = shared.swap(false, Ordering::SeqCst);
            Ok(Value::Integer(if ended { 0 } else { NOT_INITIALIZED }))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "mrNh78tBpmg",
        "sceRemoteplayProhibit",
        0,
        Arc::new(move |_| {
            // Nothing can connect, so there is no connection for the prohibition to refuse.
            let started = started.load(Ordering::SeqCst);
            Ok(Value::Integer(if started { 0 } else { NOT_INITIALIZED }))
        }),
    )
}
