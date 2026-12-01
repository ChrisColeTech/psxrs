#![allow(clippy::expect_used)]

// the shared fixture registers the kernel alone; this file adds the GnmDriver events
#[allow(dead_code)]
mod support;

use os::Registry;
use support::{fixture_memory, query, vec_memory};

/// A GraphicsCore event is added with its id as its data, read back by
/// `sceGnmGetEqEventType`, and deleted; an unknown queue is EBADF for both calls.
#[test]
fn graphics_events_are_added_typed_and_deleted() {
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, 0x0001_2000_0000).expect("kernel");
    os::register_gnm_driver(&mut registry, &kernel).expect("gnm");
    let memory = fixture_memory(0x200);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    vec_memory::write(&memory, 0x1080, b"eq\0").expect("name");
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "D0OdFMjp46I",
            vec![0x1000, 0x1080],
            &memory
        ),
        0
    );
    let mut handle = [0u8; 8];
    vec_memory::read(&memory, 0x1000, &mut handle).expect("handle");
    let queue = u64::from_le_bytes(handle);
    assert_eq!(gnm("b0xyllnVY-I", vec![queue + 5, 0x40, 0]), 0x8002_0009);
    assert_eq!(gnm("b0xyllnVY-I", vec![queue, 0x40, 0x99]), 0);
    // a delivered event's data (offset 16) is the id the type call answers
    vec_memory::write(&memory, 0x1110, &0x40u64.to_le_bytes()).expect("event data");
    assert_eq!(gnm("UoYY0DWMC0U", vec![0x1100]), 0x40);
    assert_eq!(gnm("PVT+fuoS9gU", vec![queue + 5, 0x40]), 0x8002_0009);
    assert_eq!(gnm("PVT+fuoS9gU", vec![queue, 0x40]), 0);
    // nothing is pending on the queue: a poll times out
    vec_memory::write(&memory, 0x1010, &0u32.to_le_bytes()).expect("timeout");
    let wait = vec![queue, 0x1040, 1, 0x1008, 0x1010];
    assert_eq!(
        query(&registry, "libkernel", "fzyMKs9kim0", wait, &memory),
        0x8002_003c
    );
}
