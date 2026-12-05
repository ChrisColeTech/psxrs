//! libSceCoredump: what a title gives the console for its crash report. psxrs keeps the
//! handler a title registers but never calls it (a host crash is not a guest core dump), so
//! the calls that only work inside the handler answer NOT_IN_COREDUMP_HANDLER.
//!
//! - `RegisterCoredumpHandler(handler, stack size, context)`: one per process, a second is
//!   ALREADY_REGISTERED; no handler, or a stack below 16 KiB or from 512 MiB, is
//!   INVALID_ARGUMENT. `UnregisterCoredumpHandler()`: NOT_REGISTERED without one.
//! - `SetUserDataType(type)`: kept. `WriteUserData(data, size)`: null data or a size past
//!   `i32::MAX` is INVALID_ARGUMENT, else NOT_IN_COREDUMP_HANDLER.
//! - `AttachUserMemoryFile(value, memory, size)`: a negative size is 0, else
//!   NOT_IN_COREDUMP_HANDLER. `WriteUserString(slot, text, length)`: slot 0-15, a text, a
//!   length 0-256, else INVALID_ARGUMENT.
//! - `DebugTextOut(text, length)`: the text (to its first NUL, less a final newline) is
//!   written to the log; a negative length, or a null text with a length, stops by name.
//!
//! reference-matched: AnyPS5 `libkernel/System/src/Coredump.cpp` (every check and code here)
//! and rps5e `ps5hle/misc_services.rs:134-160`, `kernel_ext.rs:793-900` (one handler a process,
//! a console measurement; the same codes). Where rps5e refuses an empty region with EINVAL,
//! AnyPS5's answer is used.

use std::sync::Mutex;

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceCoredump";
const INVALID_ARGUMENT: u64 = 0x8118_0000;
const NOT_REGISTERED: u64 = 0x8118_0001;
const ALREADY_REGISTERED: u64 = 0x8118_0002;
const NOT_IN_HANDLER: u64 = 0x8118_0003;
const SMALLEST_STACK: u64 = 0x4000;
const STACK_LIMIT: u64 = 0x2000_0000;
const TEXT_SLOTS: u64 = 15;
const STRING_LIMIT: i64 = 256;
const DEBUG_TEXT: &str = "sceCoredumpDebugTextOut";

/// The registered handler and its context; the user data type.
static HANDLER: Mutex<Option<(u64, u64)>> = Mutex::new(None);
static DATA_TYPE: Mutex<u32> = Mutex::new(0);

type Function = fn(&dyn Args) -> Result<u64, RegistryError>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let rows: [(&str, &str, Function); 7] = [
        (
            "8zLSfEfW5AU",
            "sceCoredumpRegisterCoredumpHandler",
            register_handler,
        ),
        (
            "fFkhOgztiCA",
            "sceCoredumpUnregisterCoredumpHandler",
            |_| {
                Ok(match handler()?.take() {
                    Some(_) => 0,
                    None => NOT_REGISTERED,
                })
            },
        ),
        ("Uxqkdta7wEg", "sceCoredumpSetUserDataType", |args| {
            let mut kept = DATA_TYPE.lock().map_err(|_| poisoned())?;
            *kept = value(args, 0) as u32;
            Ok(0)
        }),
        ("Dbbkj6YHWdo", "sceCoredumpWriteUserData", |args| {
            let (data, size) = (value(args, 0), value(args, 1));
            Ok(if data == 0 || size > i32::MAX as u64 {
                INVALID_ARGUMENT
            } else {
                NOT_IN_HANDLER
            })
        }),
        ("DoKHmUw1yiQ", "sceCoredumpAttachUserMemoryFile", |args| {
            Ok(if (value(args, 2) as i32) < 0 {
                0
            } else {
                NOT_IN_HANDLER
            })
        }),
        ("32KQRUK13kI", "sceCoredumpWriteUserString", |args| {
            let (slot, text, length) = (value(args, 0) as u32, value(args, 1), value(args, 2));
            let length = i64::from(length as i32);
            let known = text != 0 && u64::from(slot) <= TEXT_SLOTS;
            Ok(if known && (0..=STRING_LIMIT).contains(&length) {
                0
            } else {
                INVALID_ARGUMENT
            })
        }),
        ("dei8oUx6DbU", DEBUG_TEXT, debug_text),
    ];
    for (nid, name, function) in rows {
        let call = move |args: &dyn Args| function(args).map(Value::Integer);
        registry.register(LIB, nid, name, std::sync::Arc::new(call))?;
    }
    Ok(())
}

fn value(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn poisoned() -> RegistryError {
    RegistryError::new(LIB, "state", "lock poisoned")
}

fn handler() -> Result<std::sync::MutexGuard<'static, Option<(u64, u64)>>, RegistryError> {
    HANDLER.lock().map_err(|_| poisoned())
}

fn register_handler(args: &dyn Args) -> Result<u64, RegistryError> {
    let (entry, stack, context) = (value(args, 0), value(args, 1), value(args, 2));
    let mut kept = handler()?;
    if kept.is_some() {
        return Ok(ALREADY_REGISTERED);
    }
    if entry == 0 || !(SMALLEST_STACK..STACK_LIMIT).contains(&stack) {
        return Ok(INVALID_ARGUMENT);
    }
    *kept = Some((entry, context));
    Ok(0)
}

/// `(text, length)`: no answer (void).
fn debug_text(args: &dyn Args) -> Result<u64, RegistryError> {
    let (text, length) = (value(args, 0), value(args, 1) as i32);
    if length < 0 || (text == 0 && length != 0) {
        let detail = format!("text at {text:#x} with length {length}");
        return Err(RegistryError::new("Unimplemented", DEBUG_TEXT, detail));
    }
    let mut bytes = vec![0; length as usize];
    args.read_memory(text, &mut bytes)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let shown = bytes[..end].strip_suffix(b"\n").unwrap_or(&bytes[..end]);
    eprintln!("psxrs: coredump text: {}", String::from_utf8_lossy(shown));
    Ok(0)
}
