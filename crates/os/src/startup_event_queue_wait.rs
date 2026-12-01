//! `sceKernelWaitEqueue` (`startup_event_queues.rs` has the queue and its provenance): delivers
//! up to `num` triggered events as 32-byte `SceKernelEvent`s, each once per trigger (an edge
//! event's data cleared), writes the count, and answers ETIMEDOUT when nothing was delivered.

use std::sync::Arc;

use crate::startup_blocking::{Timeout, step};
use crate::startup_event_queues::{BAD_HANDLE, FLAG_CLEAR, Queues};
use crate::startup_sync::State;
use crate::{Args, Registry, RegistryError, Value};

const FAULT: u64 = 0x8002_000e;
const INVALID: u64 = 0x8002_0016;
const TIMED_OUT: u64 = 0x8002_003c;
const FILTER_USER: i16 = -11;
const EVENT_SIZE: u64 = 32;

pub(crate) fn register(
    registry: &mut Registry,
    queues: &Queues,
    sync: &State,
) -> Result<(), RegistryError> {
    let (state, sync) = (queues.clone(), Arc::clone(sync));
    registry.register(
        "libkernel",
        "fzyMKs9kim0",
        "sceKernelWaitEqueue",
        Arc::new(move |args| wait(args, &state, &sync)),
    )
}

fn wait(args: &dyn Args, queues: &Queues, sync: &State) -> Result<Value, RegistryError> {
    let Some(queue) = queues.find(args.integer(0).unwrap_or(0))? else {
        return Ok(Value::Integer(BAD_HANDLE));
    };
    let list = args.integer(1).unwrap_or(0);
    let count = args.integer(2).unwrap_or(0) as u32 as i32;
    let out = args.integer(3).unwrap_or(0);
    if list == 0 {
        return Ok(Value::Integer(FAULT));
    }
    if count < 1 {
        if out != 0 {
            args.write_memory(out, &0u32.to_le_bytes())?;
        }
        return Ok(Value::Integer(INVALID));
    }
    let timeout = Timeout::read(args, args.integer(4).unwrap_or(0))?;
    let mut pending = queue.lock()?;
    let mut delivered = Vec::new();
    loop {
        if pending.deleted {
            return Ok(Value::Integer(BAD_HANDLE));
        }
        for event in pending.events.iter_mut().filter(|event| event.4) {
            if delivered.len() == count as usize {
                break;
            }
            let mut bytes = [0u8; EVENT_SIZE as usize];
            bytes[..8].copy_from_slice(&event.0.to_le_bytes());
            bytes[8..10].copy_from_slice(&FILTER_USER.to_le_bytes());
            bytes[10..12].copy_from_slice(&event.1.to_le_bytes());
            bytes[16..24].copy_from_slice(&event.2.to_le_bytes());
            bytes[24..].copy_from_slice(&event.3.to_le_bytes());
            delivered.push(bytes);
            event.4 = false;
            if event.1 & FLAG_CLEAR != 0 {
                event.2 = 0;
            }
        }
        for event in pending.system.iter_mut().filter(|event| event.triggered) {
            if delivered.len() == count as usize {
                break;
            }
            delivered.push(event.bytes());
            event.triggered = false;
        }
        if !delivered.is_empty() {
            break;
        }
        let name = "sceKernelWaitEqueue";
        let (guard, late) = step(sync, &queue.wake, pending, timeout.deadline(), name)?;
        pending = guard;
        if late {
            break;
        }
    }
    drop(pending);
    for (index, bytes) in delivered.iter().enumerate() {
        args.write_memory(list + index as u64 * EVENT_SIZE, bytes)?;
    }
    if out != 0 {
        args.write_memory(out, &(delivered.len() as u32).to_le_bytes())?;
    }
    let code = if delivered.is_empty() { TIMED_OUT } else { 0 };
    Ok(Value::Integer(code))
}
