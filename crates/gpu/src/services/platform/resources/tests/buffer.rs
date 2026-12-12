#![allow(clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use ash::vk;

use super::{HostBuffer, READ, WRITTEN, for_reading, near};
use crate::services::platform::context::Context;

/// Cached memory is asked for when a type the buffer may use has it, and only then.
#[test]
fn a_read_back_asks_for_cached_memory_it_can_have() {
    let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
    let mut memory = vk::PhysicalDeviceMemoryProperties {
        memory_type_count: 4,
        ..Default::default()
    };
    for (index, flags) in [local, WRITTEN, READ, local | WRITTEN].iter().enumerate() {
        memory.memory_types[index].property_flags = *flags;
    }
    assert_eq!(for_reading(&memory, 0b1111), READ);
    assert_eq!(for_reading(&memory, 0b0100), READ);
    assert_eq!(
        for_reading(&memory, 0b1011),
        WRITTEN,
        "the cached type is not allowed"
    );
    memory.memory_type_count = 2;
    assert_eq!(
        for_reading(&memory, 0b1111),
        WRITTEN,
        "only the first two exist"
    );
}

/// The GDS's buffer (`device_near`) asks for the card's own memory where a type the buffer may
/// use is both device-local and written (an RTX 5090's resizable window, type 4), and for the
/// host's written memory otherwise; a device whose written type is already device-local (the
/// host's memory is the device's) gets that same type either way.
#[test]
fn a_heavily_used_buffer_asks_for_the_cards_memory_it_can_have() {
    let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
    let mut memory = vk::PhysicalDeviceMemoryProperties {
        memory_type_count: 5,
        ..Default::default()
    };
    let flags = [
        vk::MemoryPropertyFlags::empty(),
        local,
        WRITTEN,
        READ,
        local | WRITTEN,
    ];
    for (index, flags) in flags.iter().enumerate() {
        memory.memory_types[index].property_flags = *flags;
    }
    assert_eq!(near(&memory, 0b1_1111), local | WRITTEN);
    assert_eq!(
        near(&memory, 0b0_1111),
        WRITTEN,
        "the window is not allowed"
    );
    memory.memory_type_count = 4;
    assert_eq!(
        near(&memory, 0b1_1111),
        WRITTEN,
        "only the first four exist"
    );
    let unified = [local, local | WRITTEN];
    memory.memory_type_count = 2;
    for (index, flags) in unified.iter().enumerate() {
        memory.memory_types[index].property_flags = *flags;
    }
    assert_eq!(near(&memory, 0b11), local | WRITTEN);
}

/// Opt-in (`PSXRS_VULKAN=1`, `--nocapture` in release): what one small buffer costs.
#[test]
fn what_a_small_buffer_costs() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    const COUNT: u32 = 500;
    let context = Arc::new(Context::create_selected().expect("device"));
    let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    let start = Instant::now();
    let buffers: Vec<_> = (0..COUNT)
        .map(|_| HostBuffer::create(&context, 256, usage).expect("buffer"))
        .collect();
    let made = start.elapsed() / COUNT;
    let start = Instant::now();
    drop(buffers);
    let released = start.elapsed() / COUNT;
    println!("a small buffer: {made:?} to make, {released:?} to release");
}

/// Opt-in (`PSXRS_VULKAN=1`, `--nocapture` in release): how long the CPU takes to read one
/// 1920 x 1080 picture from each kind of buffer. The one for reading is the faster.
#[test]
fn a_read_back_buffer_is_quick_to_read() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    const SIZE: u64 = 1920 * 1080 * 4;
    let context = Arc::new(Context::create_selected().expect("device"));
    let destination = vk::BufferUsageFlags::TRANSFER_DST;
    let written = HostBuffer::create(&context, SIZE, destination).expect("written");
    let read = HostBuffer::read_back(&context, SIZE).expect("read");
    let time = |buffer: &HostBuffer| -> Duration {
        let start = Instant::now();
        assert_eq!(buffer.bytes().to_vec().len() as u64, SIZE);
        start.elapsed()
    };
    // The first read of each also maps its pages.
    let _ = (time(&written), time(&read));
    let (slow, quick) = (time(&written), time(&read));
    println!("a picture read from a written buffer: {slow:?}, from a read-back one: {quick:?}");
    assert!(quick * 2 < slow, "{quick:?} is not well under {slow:?}");
}
