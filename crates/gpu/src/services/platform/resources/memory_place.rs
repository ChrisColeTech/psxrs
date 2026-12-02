//! Where a memory type puts an allocation (BATCH.md, W-BATCH, "where draw memory is"): the
//! type's flags, and its heap's flags and size. A heap with `DEVICE_LOCAL` is the device's own
//! memory; one without is the host's, which the device reaches over the bus.

use ash::vk;

/// The memory type `index` and its heap, in words: `type 3 (HOST_VISIBLE | HOST_COHERENT),
/// heap 1 (host, 65,437 MiB)`.
pub(in crate::services::platform) fn memory_place(
    memory: &vk::PhysicalDeviceMemoryProperties,
    index: u32,
) -> String {
    let Some(kind) = memory.memory_types_as_slice().get(index as usize) else {
        return format!("type {index} (not a type of this device)");
    };
    let heap = memory.memory_heaps_as_slice().get(kind.heap_index as usize);
    let (local, size) = heap.map_or((false, 0), |heap| {
        let local = heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL);
        (local, heap.size >> 20)
    });
    let place = if local { "device-local" } else { "host" };
    format!(
        "type {index} ({:?}), heap {} ({place}, {size} MiB)",
        kind.property_flags, kind.heap_index
    )
}

/// Whether type `index`'s heap is the device's own memory.
pub(in crate::services::platform) fn is_device_local(
    memory: &vk::PhysicalDeviceMemoryProperties,
    index: u32,
) -> bool {
    let kind = memory.memory_types_as_slice().get(index as usize);
    let heap = kind.and_then(|kind| memory.memory_heaps_as_slice().get(kind.heap_index as usize));
    heap.is_some_and(|heap| heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
}

#[cfg(test)]
#[path = "tests/memory_place.rs"]
mod tests;
