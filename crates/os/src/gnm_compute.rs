//! libSceGnmDriver's compute queues: `sceGnmMapComputeQueue(pipe, queue, ring_base, ring_size_dw,
//! *read_ptr)` (and its `...WithPriority` form) validates the request and registers a ring,
//! answering the vqueue id in `[1, 56]` and zeroing the guest read pointer; `sceGnmUnmapComputeQueue
//! (vqid)` frees it. The pipe count is seven (the eighth is reserved by system software) and eight
//! queues per pipe. The compute rings are not dispatched: the driver's graphics path serves the
//! title, and a compute dispatch would stop by name where it enters the renderer.
//! reference-matched: shadPS4 `gnmdriver/gnmdriver.cpp:1245-1285` (the checks, the vqueue id, the
//! zeroed read pointer), `:2500-2503` (unmap), `gnmdriver/gnm_error.h:54-60` (the codes);
//! `video_core/amdgpu/liverpool.h:37-39` (`NumComputePipes` 7, `NumQueuesPerPipe` 8); the
//! exports `29oKvKXzEZo`, `A+uGq+3KFtQ`, `ArSg-TGinhk`.

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
const PIPES: u32 = 7;
const QUEUES_PER_PIPE: u32 = 8;
const SLOTS: usize = (PIPES * QUEUES_PER_PIPE) as usize;
const INVALID_PIPE_ID: u64 = 0x80d1_7000;
const INVALID_QUEUE_ID: u64 = 0x80d1_7001;
const INVALID_RING_SIZE: u64 = 0x80d1_7002;
const INVALID_RING_BASE_ADDR: u64 = 0x80d1_7003;
const INVALID_READ_PTR_ADDR: u64 = 0x80d1_7004;
const NO_FREE_QUEUE: u64 = 0x80d1_70ff;

#[derive(Default)]
struct Queues {
    used: Mutex<Vec<bool>>,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(Queues {
        used: Mutex::new(vec![false; SLOTS]),
    });
    let mapped = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "29oKvKXzEZo",
        "sceGnmMapComputeQueue",
        5,
        Arc::new(move |args| map(&mapped, args)),
    )?;
    let mapped = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "A+uGq+3KFtQ",
        "sceGnmMapComputeQueueWithPriority",
        6,
        Arc::new(move |args| map(&mapped, args)),
    )?;
    let unmapped = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "ArSg-TGinhk",
        "sceGnmUnmapComputeQueue",
        1,
        Arc::new(move |args| unmap(&unmapped, args)),
    )
}

fn slots(state: &Queues) -> Result<std::sync::MutexGuard<'_, Vec<bool>>, RegistryError> {
    state
        .used
        .lock()
        .map_err(|_| RegistryError::new(LIBRARY, "compute queues", "lock poisoned"))
}

fn map(state: &Queues, args: &dyn Args) -> Result<Value, RegistryError> {
    let pipe = args.integer(0).unwrap_or(0) as u32;
    let queue = args.integer(1).unwrap_or(0) as u32;
    let ring_base = args.integer(2).unwrap_or(0);
    let ring_size = args.integer(3).unwrap_or(0) as u32;
    let read_ptr = args.integer(4).unwrap_or(0);
    if pipe >= PIPES {
        return Ok(Value::Integer(INVALID_PIPE_ID));
    }
    if queue >= QUEUES_PER_PIPE {
        return Ok(Value::Integer(INVALID_QUEUE_ID));
    }
    if !ring_base.is_multiple_of(256) {
        return Ok(Value::Integer(INVALID_RING_BASE_ADDR));
    }
    if ring_size == 0 || !ring_size.is_power_of_two() {
        return Ok(Value::Integer(INVALID_RING_SIZE));
    }
    if !read_ptr.is_multiple_of(4) {
        return Ok(Value::Integer(INVALID_READ_PTR_ADDR));
    }
    let mut used = slots(state)?;
    let Some(slot) = used.iter().position(|free| !free) else {
        return Ok(Value::Integer(NO_FREE_QUEUE));
    };
    used[slot] = true;
    drop(used);
    if read_ptr != 0 {
        args.write_memory(read_ptr, &0u32.to_le_bytes())?;
    }
    Ok(Value::Integer(slot as u64 + 1))
}

fn unmap(state: &Queues, args: &dyn Args) -> Result<Value, RegistryError> {
    let vqid = args.integer(0).unwrap_or(0) as u32;
    if let Some(slot) = (vqid as usize).checked_sub(1).filter(|slot| *slot < SLOTS) {
        slots(state)?[slot] = false;
    }
    Ok(Value::Integer(0))
}
