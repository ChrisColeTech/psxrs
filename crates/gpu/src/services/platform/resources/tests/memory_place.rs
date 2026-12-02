use ash::vk;

use super::{is_device_local, memory_place};

/// A device with a local heap 0 (types 0 and 2) and a host heap 1 (type 1).
fn device() -> vk::PhysicalDeviceMemoryProperties {
    let mut memory = vk::PhysicalDeviceMemoryProperties {
        memory_type_count: 3,
        memory_heap_count: 2,
        ..Default::default()
    };
    let visible = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
    let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
    for (index, (flags, heap)) in [(local, 0), (visible, 1), (local | visible, 0)]
        .into_iter()
        .enumerate()
    {
        memory.memory_types[index] = vk::MemoryType {
            property_flags: flags,
            heap_index: heap,
        };
    }
    memory.memory_heaps[0] = vk::MemoryHeap {
        size: 32 << 30,
        flags: vk::MemoryHeapFlags::DEVICE_LOCAL,
    };
    memory.memory_heaps[1] = vk::MemoryHeap {
        size: 64 << 30,
        flags: vk::MemoryHeapFlags::empty(),
    };
    memory
}

/// A type is placed by its heap: the host's heap is "host", whatever the type's flags; a
/// host-visible type on the device's heap is device-local.
#[test]
fn a_type_is_named_with_its_heap() {
    let memory = device();
    let host = memory_place(&memory, 1);
    assert!(host.starts_with("type 1 (HOST_VISIBLE | HOST_COHERENT), heap 1 (host, 65536 MiB)"));
    assert!(!is_device_local(&memory, 1));
    assert!(memory_place(&memory, 0).contains("heap 0 (device-local, 32768 MiB)"));
    assert!(is_device_local(&memory, 0));
    assert!(
        is_device_local(&memory, 2),
        "visible to the host, but on the device"
    );
    assert!(memory_place(&memory, 7).contains("not a type of this device"));
    assert!(!is_device_local(&memory, 7));
}
