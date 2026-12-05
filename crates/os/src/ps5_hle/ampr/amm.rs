//! libSceAmpr's AMM calls beside its command buffers:
//!
//! - `sceAmprAmmGetVirtualAddressRanges(start*, end*, multimapStart*, multimapEnd*)`: the AMM
//!   window (`mapper::AMM_BASE`, 512 GiB) and an empty multimap range at its end; a null
//!   output is EFAULT, nothing written (AnyPS5 refuses any null).
//! - `sceAmprAmmGiveDirectMemory(searchStart, searchEnd, size, alignment, usage, *offset)`:
//!   direct memory allocated as `sceKernelAllocateDirectMemory` does it (one allocator), in
//!   2 MiB blocks (an alignment of 0 is one block); usage 1 (automatic) puts it in the pool
//!   that AMM's automatic maps draw on, usage 0 leaves it to direct maps.
//! - `sceAmprAmmSubmitCommandBuffer(memory, uint32 bytes, uint32 priority)`: the commands
//!   recorded in the first `bytes` of the command memory, queued on the AMM engine at a
//!   priority up to 2. No memory, a priority above 2, or `bytes` 0 or past what was written is
//!   EINVAL.
//!
//! reference-matched: rps5e `ps5hle/ampr/mod.rs:922-962,986-990` and `engine.rs:260-289`,
//! AnyPS5 `libSceAmpr/Export.cpp:1068-1095`.

use std::sync::{Arc, Mutex};

use super::amm_pool::{INVALID, Pool};
use super::buffer::Buffers;
use super::commands::{LIBRARY, integer};
use super::engine::Engine;
use crate::mapper::{AMM_BASE, AMM_SIZE};
use crate::ps5_args::Rearranged;
use crate::{Args, Registry, RegistryError, Value};

const FAULT: u64 = 0x8002_000e;
const BLOCK: u64 = 0x20_0000;
const AUTOMATIC: u64 = 1;
const PRIORITY_MOST: u64 = 2;
/// `sceKernelAllocateDirectMemory`.
const ALLOCATE: (&str, &str) = ("libkernel", "rTXw65xmLIA");

pub(super) fn register(
    registry: &mut Registry,
    buffers: &Buffers,
    (engine, pool): (&Engine, &Arc<Mutex<Pool>>),
) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "wkQR9+xTFKY",
        "sceAmprAmmGetVirtualAddressRanges",
        4,
        Arc::new(|args| ranges(args).map(Value::Integer)),
    )?;
    let allocate = registry.function(ALLOCATE.0, ALLOCATE.1).ok_or_else(|| {
        RegistryError::new(LIBRARY, "sceAmprAmmGiveDirectMemory", "no direct memory")
    })?;
    let given = Arc::clone(pool);
    registry.register_with_arity(
        LIBRARY,
        "Q07J7XpvhrU",
        "sceAmprAmmGiveDirectMemory",
        6,
        Arc::new(move |args| {
            let value = |index| integer(args, index);
            let (start, end, size, alignment) = (value(0), value(1), value(2), value(3));
            let (usage, output) = (value(4), value(5));
            let blocks = size % BLOCK == 0 && alignment % BLOCK == 0;
            let bounds = (start as i64) >= 0 && end > start;
            if output == 0 || size == 0 || !blocks || usage > AUTOMATIC || !bounds {
                return Ok(Value::Integer(INVALID));
            }
            let alignment = if alignment == 0 { BLOCK } else { alignment };
            let integers = [start, end, size, alignment, 0, output];
            let caller = args;
            match allocate(&Rearranged { caller, integers })? {
                Value::Integer(0) if usage == AUTOMATIC => {
                    let mut offset = [0u8; 8];
                    args.read_memory(output, &mut offset)?;
                    let mut pool = given.lock().map_err(|_| super::engine::poisoned())?;
                    pool.give(u64::from_le_bytes(offset), size);
                    Ok(Value::Integer(0))
                }
                answer => Ok(answer),
            }
        }),
    )?;
    let (buffers, engine) = (buffers.clone(), engine.clone());
    registry.register_with_arity(
        LIBRARY,
        "lwS-7y3jcBI",
        "sceAmprAmmSubmitCommandBuffer",
        3,
        Arc::new(move |args| submit(&buffers, &engine, args).map(Value::Integer)),
    )
}

fn ranges(args: &dyn Args) -> Result<u64, RegistryError> {
    let outputs = [0, 1, 2, 3].map(|index| integer(args, index));
    if outputs.contains(&0) {
        return Ok(FAULT);
    }
    let end = AMM_BASE + AMM_SIZE;
    for (output, value) in outputs.into_iter().zip([AMM_BASE, end, end, end]) {
        args.write_memory(output, &value.to_le_bytes())?;
    }
    Ok(0)
}

fn submit(buffers: &Buffers, engine: &Engine, args: &dyn Args) -> Result<u64, RegistryError> {
    let memory = integer(args, 0);
    let (bytes, priority) = (
        integer(args, 1) as u32 as u64,
        integer(args, 2) as u32 as u64,
    );
    if memory == 0 || priority > PRIORITY_MOST {
        return Ok(INVALID);
    }
    let state = buffers.snapshot(args, memory)?;
    if bytes == 0 || bytes > state.offset {
        return Ok(INVALID);
    }
    let commands = (state.commands.into_iter())
        .filter(|(at, _)| *at < bytes)
        .collect();
    engine.submit(priority as usize, commands, (0, 0))?;
    Ok(0)
}
