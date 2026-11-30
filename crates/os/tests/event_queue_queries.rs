#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::Registry;
use support::{fixture_memory, fixture_registry, query};

fn call(registry: &Registry, memory: &Arc<Mutex<Vec<u8>>>, nid: &str, args: Vec<u64>) -> u64 {
    query(registry, "libkernel", nid, args, memory)
}

fn word(memory: &Arc<Mutex<Vec<u8>>>, offset: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("m")[offset..offset + 8]
            .try_into()
            .expect("w"),
    )
}

/// A triggered user event is delivered once with its ident, the user filter and the trigger's
/// udata; a zero timeout polls (ETIMEDOUT with nothing delivered); a wait blocked in another
/// thread wakes on a trigger; unknown events are ENOENT and unknown queues EBADF.
#[test]
fn user_events_trigger_and_deliver_once() {
    let registry = Arc::new(fixture_registry());
    let memory = fixture_memory(0x200);
    memory.lock().expect("m")[0x180..0x183].copy_from_slice(b"eq\0");
    assert_eq!(
        call(&registry, &memory, "D0OdFMjp46I", vec![0x1000, 0x1180]),
        0
    );
    let queue = word(&memory, 0);
    assert_eq!(call(&registry, &memory, "4R6-OvI2cEA", vec![queue, 7]), 0);
    assert_eq!(
        call(&registry, &memory, "F6e0kwo4cnk", vec![queue, 7, 0xdead]),
        0
    );
    assert_eq!(
        call(&registry, &memory, "F6e0kwo4cnk", vec![queue, 8, 0]),
        0x8002_0002
    );
    memory.lock().expect("m")[0x10..0x14].fill(0);
    let wait = vec![queue, 0x1040, 4, 0x1008, 0x1010];
    assert_eq!(call(&registry, &memory, "fzyMKs9kim0", wait.clone()), 0);
    assert_eq!(word(&memory, 0x8) & 0xffff_ffff, 1);
    assert_eq!(call(&registry, &memory, "mJ7aghmgvfc", vec![0x1040]), 7);
    assert_eq!(
        call(&registry, &memory, "23CPPI1tyBY", vec![0x1040]),
        0xffff_fff5
    );
    assert_eq!(
        call(&registry, &memory, "vz+pg2zdopI", vec![0x1040]),
        0xdead
    );
    assert_eq!(
        call(&registry, &memory, "fzyMKs9kim0", wait.clone()),
        0x8002_003c
    );
    assert_eq!(word(&memory, 0x8) & 0xffff_ffff, 0);
    let (waiter_registry, waiter_memory) = (Arc::clone(&registry), Arc::clone(&memory));
    let waiter = std::thread::spawn(move || {
        call(
            &waiter_registry,
            &waiter_memory,
            "fzyMKs9kim0",
            vec![queue, 0x1080, 1, 0x1020, 0],
        )
    });
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        call(&registry, &memory, "F6e0kwo4cnk", vec![queue, 7, 0xbeef]),
        0
    );
    assert_eq!(waiter.join().expect("waiter"), 0);
    assert_eq!(word(&memory, 0x98), 0xbeef);
    assert_eq!(
        call(
            &registry,
            &memory,
            "fzyMKs9kim0",
            vec![queue, 0x1040, 0, 0x1008, 0]
        ),
        0x8002_0016
    );
    assert_eq!(call(&registry, &memory, "LJDwdSNTnDg", vec![queue, 7]), 0);
    assert_eq!(
        call(&registry, &memory, "LJDwdSNTnDg", vec![queue, 7]),
        0x8002_0002
    );
    assert_eq!(call(&registry, &memory, "jpFjmgAC5AE", vec![queue]), 0);
    assert_eq!(
        call(&registry, &memory, "4R6-OvI2cEA", vec![queue, 7]),
        0x8002_0009
    );
}
