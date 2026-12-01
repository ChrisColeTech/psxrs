//! libSceErrorDialog: the library's life around a dialog. It is started and ended and its
//! status read; a well-formed open stops by name, the front having no surface to show the
//! error on, so no dialog ever runs and a close answers "invalid state".
//!
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceErrorDialog/Export.cpp:15-27` (statuses,
//! codes, the 16-byte parameter that starts with its own size), `:47-93` (each call's
//! checks, in order).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceErrorDialog";
const NOT_INITIALIZED: u64 = 0x80ed_0001;
const ALREADY_INITIALIZED: u64 = 0x80ed_0002;
const PARAMETER: u64 = 0x80ed_0003;
const INVALID_STATE: u64 = 0x80ed_0005;
const STATUS_INITIALIZED: u64 = 1;
const PARAMETER_BYTES: usize = 16;

#[derive(Clone, Copy)]
enum Call {
    Initialize,
    Terminate,
    Open,
    Status,
    Close,
}

const CALLS: [(&str, &str, usize, Call); 6] = [
    (
        "I88KChlynSs",
        "sceErrorDialogInitialize",
        0,
        Call::Initialize,
    ),
    ("9XAxK2PMwk8", "sceErrorDialogTerminate", 0, Call::Terminate),
    ("M2ZF-ClLhgY", "sceErrorDialogOpen", 1, Call::Open),
    ("WWiGuh9XfgQ", "sceErrorDialogUpdateStatus", 0, Call::Status),
    ("t2FvHRXzgqk", "sceErrorDialogGetStatus", 0, Call::Status),
    ("ekXHb1kDBl0", "sceErrorDialogClose", 0, Call::Close),
];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let started = Arc::new(AtomicBool::new(false));
    for (nid, name, arity, call) in CALLS {
        let started = Arc::clone(&started);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(move |args| {
                let code = match call {
                    Call::Initialize if started.swap(true, Ordering::SeqCst) => ALREADY_INITIALIZED,
                    Call::Initialize => 0,
                    Call::Terminate if started.swap(false, Ordering::SeqCst) => 0,
                    Call::Terminate => NOT_INITIALIZED,
                    Call::Open if !started.load(Ordering::SeqCst) => INVALID_STATE,
                    Call::Open => {
                        let mut parameter = [0u8; PARAMETER_BYTES];
                        let address = args.integer(0).unwrap_or(0);
                        let read =
                            address != 0 && args.read_memory(address, &mut parameter).is_ok();
                        let [a, b, c, d, code @ ..] = parameter;
                        if !read || i32::from_le_bytes([a, b, c, d]) != PARAMETER_BYTES as i32 {
                            return Ok(Value::Integer(PARAMETER));
                        }
                        let error = u32::from_le_bytes([code[0], code[1], code[2], code[3]]);
                        let reason = format!(
                            "error {error:#010x}: the front has no surface to show a dialog on"
                        );
                        return Err(RegistryError::new(name, "dialog", reason));
                    }
                    Call::Status => u64::from(started.load(Ordering::SeqCst)) * STATUS_INITIALIZED,
                    Call::Close => INVALID_STATE,
                };
                Ok(Value::Integer(code))
            }),
        )?;
    }
    Ok(())
}
