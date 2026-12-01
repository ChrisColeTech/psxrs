//! The PS5 forms of the direct-memory calls, run by the registered PS4 functions on rearranged
//! arguments (one allocator, one set of checks).
//!
//! - `sceKernelAllocateMainDirectMemory(length, alignment, type, *out)`: a null output is EINVAL;
//!   otherwise `sceKernelAllocateDirectMemory` over the whole direct range (search start 0, end
//!   clamped to the direct-memory size). reference-matched: rps5e
//!   `ps5hle/memory.rs:2668-2680`.
//! - `sceKernelMapDirectMemory2(*inout, length, type, protection, flags, physical, alignment)`
//!   (the alignment is the seventh argument, on the stack): the flags as an unsigned 32-bit
//!   value must be below `0x1000000` and the alignment 0 or a power of two from 16 KiB to 1 GiB,
//!   else EINVAL before anything else is looked at; then `sceKernelMapDirectMemory`.
//!   console-sourced through rps5e `memory.rs:2759-2777` (the checks libkernel 13.42 makes
//!   before the system call). The type argument is the mapping's own, which only
//!   `sceKernelVirtualQuery` reports (unimplemented by name), so it is not kept. The
//!   allocation keeps the type it was given, which `sceKernelDirectMemoryQuery` reports
//!   (rps5e `memory.rs:933-951,2137-2141`: the type goes on the mapping; AnyPS5
//!   `DirectMemory/Export.cpp:390-400` ignores it).
//! - A PS5 allocation may have any memory type (`accept_any_direct_memory_type`), and keeps it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::ps5_args::Rearranged;
use crate::{HostFunction, KernelServices, Registry, RegistryError, Value};

const LIBRARY: &str = "libkernel";
const ALLOCATE: &str = "rTXw65xmLIA";
const MAP: &str = "L-Q3LEjIbgA";
const INVALID: u64 = 0x8002_0016;
const FLAG_LIMIT: u32 = 0x0100_0000;
const SMALLEST_ALIGNMENT: u64 = 0x4000;
const LARGEST_ALIGNMENT: u64 = 1 << 30;
/// The greatest search end `sceKernelAllocateDirectMemory` accepts; it clamps it to the size.
const WHOLE_RANGE: u64 = i64::MAX as u64;

impl KernelServices {
    /// Direct memory may be allocated with any memory type, as on the PS5; every other check
    /// stays. Without this call a type above the PS4's limit is EINVAL.
    /// reference-matched: rps5e `ps5hle/memory.rs:2374-2380,2650-2680` and AnyPS5
    /// `DirectMemory/Export.cpp:314-330`, which do not check the type.
    pub fn accept_any_direct_memory_type(&self) {
        self.direct.any_type.store(true, Ordering::SeqCst);
    }
}

fn kernel(registry: &Registry, nid: &str, name: &str) -> Result<HostFunction, RegistryError> {
    registry.function(LIBRARY, nid).ok_or_else(|| {
        RegistryError::new(
            "PS5 direct memory",
            name,
            format!("{LIBRARY}:{nid} missing"),
        )
    })
}

/// Call after the PS4 direct-memory family is registered.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let allocate = kernel(registry, ALLOCATE, "sceKernelAllocateDirectMemory")?;
    registry.register_with_arity(
        LIBRARY,
        "B+vc2AO2Zrc",
        "sceKernelAllocateMainDirectMemory",
        4,
        Arc::new(move |args| {
            let value = |index| args.integer(index).unwrap_or(0);
            let output = value(3);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            allocate(&Rearranged {
                caller: args,
                integers: [0, WHOLE_RANGE, value(0), value(1), value(2), output],
            })
        }),
    )?;
    let map = kernel(registry, MAP, "sceKernelMapDirectMemory")?;
    registry.register_with_arity(
        LIBRARY,
        "BQQniolj9tQ",
        "sceKernelMapDirectMemory2",
        7,
        Arc::new(move |args| {
            let value = |index| args.integer(index).unwrap_or(0);
            let flags = value(4);
            let alignment = args.stack(0).unwrap_or(0);
            if flags as u32 >= FLAG_LIMIT || !alignment_valid(alignment) {
                return Ok(Value::Integer(INVALID));
            }
            map(&Rearranged {
                caller: args,
                integers: [value(0), value(1), value(3), flags, value(5), alignment],
            })
        }),
    )
}

fn alignment_valid(alignment: u64) -> bool {
    alignment == 0
        || (alignment.is_power_of_two()
            && (SMALLEST_ALIGNMENT..=LARGEST_ALIGNMENT).contains(&alignment))
}
