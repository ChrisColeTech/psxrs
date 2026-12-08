//! libSceGnmDriver's compute queues: `sceGnmMapComputeQueue(pipe, queue, ring_base, ring_size_dw,
//! *read_ptr)` (and its `...WithPriority` form) validates the request and registers a ring,
//! answering the vqueue id in `[1, 56]` and zeroing the guest read pointer; `sceGnmUnmapComputeQueue
//! (vqid)` frees it. The pipe count is seven (the eighth is reserved by system software) and eight
//! queues per pipe. A mapped ring is what `sceGnmDingDong` submits (`gnm_ding_dong.rs`); otherwise
//! the driver's graphics path serves the title and a compute dispatch would stop by name where it
//! enters the renderer.
//! reference-matched: shadPS4 `gnmdriver/gnmdriver.cpp:1245-1285` (the checks, the vqueue id, the
//! zeroed read pointer, the registered ring), `:2500-2503` (unmap), `gnm_error.h:54-60` (the
//! codes); `video_core/amdgpu/liverpool.h:37-39` (`NumComputePipes` 7, `NumQueuesPerPipe` 8); the
//! exports `29oKvKXzEZo`, `A+uGq+3KFtQ`, `ArSg-TGinhk`.

use std::sync::{Arc, Mutex, MutexGuard};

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

/// A mapped ring: its base, its size in dwords and the write offset `sceGnmDingDong` last saw.
#[derive(Clone, Copy)]
pub(crate) struct Ring {
    pub(crate) base: u64,
    pub(crate) size_dw: u32,
    pub(crate) next: u32,
}

/// The compute queues' rings, by vqueue id less one.
#[derive(Clone)]
pub(crate) struct ComputeQueues(Arc<Mutex<Vec<Option<Ring>>>>);

impl ComputeQueues {
    fn slots(&self) -> Result<MutexGuard<'_, Vec<Option<Ring>>>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(LIBRARY, "compute queues", "lock poisoned"))
    }

    /// The ring vqueue `vqid` (from one) names.
    pub(crate) fn ring(&self, vqid: u32) -> Option<Ring> {
        let slot = (vqid as usize).checked_sub(1)?;
        self.slots().ok()?.get(slot).copied().flatten()
    }

    /// Records the offset `sceGnmDingDong` submitted up to.
    pub(crate) fn set_next(&self, vqid: u32, next: u32) -> Result<(), RegistryError> {
        let Some(slot) = (vqid as usize).checked_sub(1).filter(|slot| *slot < SLOTS) else {
            return Ok(());
        };
        let mut slots = self.slots()?;
        if let Some(ring) = slots[slot].as_mut() {
            ring.next = next;
        }
        Ok(())
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<ComputeQueues, RegistryError> {
    let state = ComputeQueues(Arc::new(Mutex::new(vec![None; SLOTS])));
    let mapped = state.clone();
    registry.register_with_arity(
        LIBRARY,
        "29oKvKXzEZo",
        "sceGnmMapComputeQueue",
        5,
        Arc::new(move |args| map(&mapped, args)),
    )?;
    let mapped = state.clone();
    registry.register_with_arity(
        LIBRARY,
        "A+uGq+3KFtQ",
        "sceGnmMapComputeQueueWithPriority",
        6,
        Arc::new(move |args| map(&mapped, args)),
    )?;
    let unmapped = state.clone();
    registry.register_with_arity(
        LIBRARY,
        "ArSg-TGinhk",
        "sceGnmUnmapComputeQueue",
        1,
        Arc::new(move |args| unmap(&unmapped, args)),
    )?;
    Ok(state)
}

fn map(state: &ComputeQueues, args: &dyn Args) -> Result<Value, RegistryError> {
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
    let mut slots = state.slots()?;
    let Some(slot) = slots.iter().position(Option::is_none) else {
        return Ok(Value::Integer(NO_FREE_QUEUE));
    };
    slots[slot] = Some(Ring {
        base: ring_base,
        size_dw: ring_size,
        next: 0,
    });
    drop(slots);
    if read_ptr != 0 {
        args.write_memory(read_ptr, &0u32.to_le_bytes())?;
    }
    Ok(Value::Integer(slot as u64 + 1))
}

fn unmap(state: &ComputeQueues, args: &dyn Args) -> Result<Value, RegistryError> {
    let vqid = args.integer(0).unwrap_or(0) as u32;
    if let Some(slot) = (vqid as usize).checked_sub(1).filter(|slot| *slot < SLOTS) {
        state.slots()?[slot] = None;
    }
    Ok(Value::Integer(0))
}
