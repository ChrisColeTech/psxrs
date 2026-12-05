//! The two reports libc's heap checks make through `libSceLibcInternalExt` (imported by the
//! title's own `libc.prx`); each returns nothing and its whole effect is the report.
//!
//! - `sceLibcInternalBacktraceForGame(const char *heap)`: says a backtrace was asked for under
//!   the heap's name (none for a null or unreadable name).
//! - `sceLibcInternalHeapErrorReportForGame(mspace *heap, void *block, u32 error)`: the
//!   console's report of a corrupt heap: the mspace's name (at `+0x3b0`) and number (at
//!   `+0x3f4`, shown when not 0), "segment out of range" for error 1, the process and thread.
//!   A null heap stops by name.
//!
//! reference-matched: AnyPS5 `libc/src/HeapDiagnostics.cpp:38-40,72-94` (the layout, the
//! lines, the error code), rps5e `misc_services.rs:55-128` (both are logs; rps5e's name limit).

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceLibcInternalExt";
const HEAP_ERROR: &str = "sceLibcInternalHeapErrorReportForGame";
const NAME_OFFSET: u64 = 0x3b0;
const NUMBER_OFFSET: u64 = 0x3f4;
const SEGMENT_OUT_OF_RANGE: u32 = 1;
const NAME_LIMIT: usize = 256;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "EHsF2i9FXPM",
        "sceLibcInternalBacktraceForGame",
        1,
        Arc::new(|args| {
            let name = name(args, args.integer(0).unwrap_or(0)).unwrap_or_default();
            eprintln!("[{name}] backtrace requested by the title's libc");
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "al3JzFI9MQ0",
        HEAP_ERROR,
        3,
        Arc::new(|args| {
            let (heap, block) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            let error = args.integer(2).unwrap_or(0) as u32;
            if heap == 0 {
                return Err(RegistryError::new(HEAP_ERROR, "heap", "null"));
            }
            let mspace = name(args, heap + NAME_OFFSET).unwrap_or_default();
            let mut number = [0u8; 4];
            args.read_memory(heap + NUMBER_OFFSET, &mut number)?;
            let number = match u32::from_le_bytes(number) {
                0 => String::new(),
                number => format!(" ({number:2})"),
            };
            let mut report = format!(
                "[SceLibc] A heap error is detected.\n[SceLibc] -- Mspace Name --\n\
                 [SceLibc] {mspace}{number}\n"
            );
            if error == SEGMENT_OUT_OF_RANGE {
                report.push_str("[SceLibc] -- Error reason --\n[SceLibc] segment out of range.\n");
            }
            let thread = format!("{:?}", std::thread::current().id());
            report.push_str(&format!(
                "[SceLibc] pid:<{:#x}> tid:<{thread}>",
                std::process::id()
            ));
            eprintln!("{report}\n[libc] heap error {error:#x}: heap {heap:#x}, block {block:#x}");
            Ok(Value::Integer(0))
        }),
    )
}

/// The NUL-terminated name at `address`, if it is readable and within the limit.
fn name(args: &dyn Args, address: u64) -> Option<String> {
    if address == 0 {
        return None;
    }
    let mut bytes = Vec::new();
    for at in 0..NAME_LIMIT as u64 {
        let mut byte = [0u8];
        args.read_memory(address + at, &mut byte).ok()?;
        if byte[0] == 0 {
            return Some(String::from_utf8_lossy(&bytes).into_owned());
        }
        bytes.push(byte[0]);
    }
    None
}
