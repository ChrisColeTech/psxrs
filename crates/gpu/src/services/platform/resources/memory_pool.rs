//! Device memory of images that are gone, kept to be bound to the next image that needs as
//! much of the same type. A title that draws to targets it replaces every frame, and whose
//! dispatches read parts of them into images of their own, makes and frees the same few
//! allocations many times a frame; on Windows each is a call into the kernel
//! (`D3DKMTCreateAllocation`, `DestroyAllocation2`), and they were most of the command
//! thread's own time in First Light's frame (docs/waves/FLWIN.md C2). Only allocations an
//! image had to itself come here: pieces of blocks go back to their block
//! (`image_blocks.rs`).

use std::sync::{Mutex, PoisonError};

use ash::vk;

/// The most memory kept, in bytes and in allocations; one more is freed instead.
const KEPT_BYTES: u64 = 1 << 30;
const KEPT_ALLOCATIONS: usize = 256;

#[derive(Default)]
pub(crate) struct MemoryPool {
    /// Each kept allocation's memory type, bytes and memory.
    kept: Mutex<Vec<(u32, u64, vk::DeviceMemory)>>,
}

impl MemoryPool {
    /// A kept allocation of exactly `bytes` in `memory_type`, bound to nothing.
    pub fn take(&self, memory_type: u32, bytes: u64) -> Option<vk::DeviceMemory> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept
            .iter()
            .rposition(|it| (it.0, it.1) == (memory_type, bytes))?;
        Some(kept.swap_remove(at).2)
    }

    /// Keeps an allocation whose image was destroyed. Answers the memory when there is no
    /// room for it, for the caller to free.
    pub fn give(
        &self,
        memory_type: u32,
        bytes: u64,
        memory: vk::DeviceMemory,
    ) -> Option<vk::DeviceMemory> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let held: u64 = kept.iter().map(|it| it.1).sum();
        if kept.len() >= KEPT_ALLOCATIONS || held + bytes > KEPT_BYTES {
            return Some(memory);
        }
        kept.push((memory_type, bytes, memory));
        None
    }

    /// Every kept allocation, for the device's owner to free before the device goes.
    pub fn drain(&self) -> Vec<vk::DeviceMemory> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.drain(..).map(|it| it.2).collect()
    }
}

#[cfg(test)]
#[path = "tests/memory_pool.rs"]
mod tests;
