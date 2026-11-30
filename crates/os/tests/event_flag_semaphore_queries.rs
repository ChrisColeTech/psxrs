#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use os::Registry;
use support::{fixture_memory, fixture_registry, query};

const KERNEL: &str = "libkernel";

fn call(registry: &Registry, memory: &Arc<Mutex<Vec<u8>>>, nid: &str, args: Vec<u64>) -> u64 {
    query(registry, KERNEL, nid, args, memory)
}

fn word(memory: &Arc<Mutex<Vec<u8>>>, offset: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("m")[offset..offset + 8]
            .try_into()
            .expect("w"),
    )
}

fn set_word(memory: &Arc<Mutex<Vec<u8>>>, offset: usize, value: u64) {
    memory.lock().expect("m")[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// A flag's waits follow AND/OR and their clear modes; a poll that is not satisfied is EBUSY, a
/// timed wait ETIMEDOUT with no time left; a wait blocked in another thread wakes on Set; a
/// second waiter on a single-waiter flag is EPERM; a deleted handle is ESRCH.
#[test]
fn event_flags_wait_poll_set_clear_and_delete() {
    let registry = Arc::new(fixture_registry());
    let memory = fixture_memory(0x100);
    memory.lock().expect("m")[0x80..0x84].copy_from_slice(b"evf\0");
    // Multi-waiter flag (0x20), pattern 0b0101.
    assert_eq!(
        call(
            &registry,
            &memory,
            "BpFoboUJoZU",
            vec![0x1000, 0x1080, 0x20, 5, 0]
        ),
        0
    );
    let flag = word(&memory, 0);
    assert_eq!(
        call(
            &registry,
            &memory,
            "9lvj5DjHZiA",
            vec![flag, 0b11, 0x01, 0x1010]
        ),
        0x8002_0010
    );
    assert_eq!(
        call(
            &registry,
            &memory,
            "9lvj5DjHZiA",
            vec![flag, 0b11, 0x22, 0x1010]
        ),
        0
    );
    assert_eq!(word(&memory, 0x10), 5);
    assert_eq!(
        call(
            &registry,
            &memory,
            "9lvj5DjHZiA",
            vec![flag, 0b11, 0x02, 0x1010]
        ),
        0x8002_0010
    );
    assert_eq!(word(&memory, 0x10), 4);
    set_word(&memory, 0x20, 2_000);
    assert_eq!(
        call(
            &registry,
            &memory,
            "JTvBflhYazQ",
            vec![flag, 1, 0x01, 0, 0x1020]
        ),
        0x8002_003c
    );
    assert_eq!(word(&memory, 0x20) & 0xffff_ffff, 0);
    let (waiter_registry, waiter_memory) = (Arc::clone(&registry), Arc::clone(&memory));
    let waiter = std::thread::spawn(move || {
        call(
            &waiter_registry,
            &waiter_memory,
            "JTvBflhYazQ",
            vec![flag, 0b1001, 0x11, 0x1030, 0],
        )
    });
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        call(&registry, &memory, "IOnSvHzqu6A", vec![flag, 0b1001]),
        0
    );
    assert_eq!(waiter.join().expect("waiter"), 0);
    assert_eq!(word(&memory, 0x30), 0b1101);
    assert_eq!(
        call(
            &registry,
            &memory,
            "9lvj5DjHZiA",
            vec![flag, !0, 0x02, 0x1010]
        ),
        0x8002_0010
    );
    assert_eq!(
        call(&registry, &memory, "IOnSvHzqu6A", vec![flag, 0b111]),
        0
    );
    assert_eq!(
        call(&registry, &memory, "7uhBFWRAS60", vec![flag, 0b010]),
        0
    );
    assert_eq!(
        call(
            &registry,
            &memory,
            "9lvj5DjHZiA",
            vec![flag, 0b010, 0x01, 0x1010]
        ),
        0
    );
    assert_eq!(
        call(&registry, &memory, "9lvj5DjHZiA", vec![flag, 1, 0x03, 0]),
        0x8002_0016
    );
    assert_eq!(call(&registry, &memory, "8mql9OcQnd4", vec![flag]), 0);
    assert_eq!(
        call(&registry, &memory, "IOnSvHzqu6A", vec![flag, 1]),
        0x8002_0003
    );
    assert_eq!(
        call(
            &registry,
            &memory,
            "BpFoboUJoZU",
            vec![0x1000, 0x1080, 0x40, 0, 0]
        ),
        0x8002_0016
    );
}

/// A semaphore's poll takes tokens or is EBUSY, a signal past the maximum is EINVAL, a wait
/// blocked in another thread wakes on Signal, a zero timeout answers at once, and a delete wakes a
/// waiter with EACCES.
#[test]
fn semaphores_count_block_signal_and_delete() {
    let registry = Arc::new(fixture_registry());
    let memory = fixture_memory(0x100);
    memory.lock().expect("m")[0x80..0x84].copy_from_slice(b"sem\0");
    assert_eq!(
        call(
            &registry,
            &memory,
            "188x57JYp0g",
            vec![0x1000, 0x1080, 1, 1, 3, 0]
        ),
        0
    );
    let sema = word(&memory, 0);
    assert_eq!(call(&registry, &memory, "12wOHk8ywb0", vec![sema, 1]), 0);
    assert_eq!(
        call(&registry, &memory, "12wOHk8ywb0", vec![sema, 1]),
        0x8002_0010
    );
    assert_eq!(
        call(&registry, &memory, "12wOHk8ywb0", vec![sema, 4]),
        0x8002_0016
    );
    assert_eq!(
        call(&registry, &memory, "4czppHBiriw", vec![sema, 4]),
        0x8002_0016
    );
    set_word(&memory, 0x20, 0);
    assert_eq!(
        call(&registry, &memory, "Zxa0VhQVTsk", vec![sema, 1, 0x1020]),
        0x8002_003c
    );
    let (waiter_registry, waiter_memory) = (Arc::clone(&registry), Arc::clone(&memory));
    let waiter = std::thread::spawn(move || {
        call(
            &waiter_registry,
            &waiter_memory,
            "Zxa0VhQVTsk",
            vec![sema, 2, 0],
        )
    });
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(call(&registry, &memory, "4czppHBiriw", vec![sema, 2]), 0);
    assert_eq!(waiter.join().expect("waiter"), 0);
    let (waiter_registry, waiter_memory) = (Arc::clone(&registry), Arc::clone(&memory));
    let start = Instant::now();
    let waiter = std::thread::spawn(move || {
        call(
            &waiter_registry,
            &waiter_memory,
            "Zxa0VhQVTsk",
            vec![sema, 3, 0],
        )
    });
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(call(&registry, &memory, "R1Jvn8bSCW8", vec![sema]), 0);
    assert_eq!(waiter.join().expect("waiter"), 0x8002_000d);
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(
        call(&registry, &memory, "4czppHBiriw", vec![sema, 1]),
        0x8002_0003
    );
    assert_eq!(
        call(
            &registry,
            &memory,
            "188x57JYp0g",
            vec![0x1000, 0x1080, 0, 4, 3, 0]
        ),
        0x8002_0016
    );
}
