#![allow(clippy::expect_used)]

mod support;

use std::sync::Mutex;

use support::{fixture_memory, fixture_registry, query};

#[test]
fn startup_queries_validate_inputs_and_write_sourced_values() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);

    assert_eq!(
        query(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![4, 0x1000],
            &memory
        ),
        0
    );
    let first = timespec(&memory, 0);
    assert!(first.1 < 1_000_000_000);
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![4, 0x1010],
            &memory
        ),
        0
    );
    assert!(timespec(&memory, 16) >= first);
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![u64::MAX, 0x1000],
            &memory
        ),
        0x8002_0016
    );
    assert_eq!(
        query(&registry, "libkernel", "QBi7HCK03hw", vec![4, 0], &memory),
        0x8002_000e
    );
    assert_eq!(
        query(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0, 0x1050],
            &memory
        ),
        0x8055_0003
    );
    assert_eq!(
        query(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0x1040, 0x1050],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![1, 0x1000],
            &memory
        ),
        0
    );
    assert_eq!(
        &memory.lock().expect("language memory")[..4],
        &1u32.to_le_bytes()
    );
    assert_eq!(
        query(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![999, 0x1000],
            &memory
        ),
        0x80a1_0003
    );
}

fn timespec(memory: &Mutex<Vec<u8>>, offset: usize) -> (u64, u64) {
    let bytes = memory.lock().expect("timespec memory");
    let seconds = u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("seconds"));
    let nanos = u64::from_le_bytes(bytes[offset + 8..offset + 16].try_into().expect("nanos"));
    (seconds, nanos)
}
