#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const SET_CONTENT_RESTRICTION: &str = "A2CQ3kgSopQ";
const INVALID_ARGUMENT: u64 = 0x8055_0003;
const INVALID_SIZE: u64 = 0x8055_0011;

/// The 24-byte restriction: size, default age, count and table are checked in that order.
#[test]
fn a_content_restriction_is_checked_field_by_field() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x20);
    let set = |size: u64, age: i8, count: i32, table: u64| {
        let mut fields = [0u8; 24];
        fields[..8].copy_from_slice(&size.to_le_bytes());
        fields[8] = age as u8;
        fields[12..16].copy_from_slice(&count.to_le_bytes());
        fields[16..].copy_from_slice(&table.to_le_bytes());
        memory.lock().expect("memory")[..24].copy_from_slice(&fields);
        let arguments = vec![0x1000];
        query(
            &registry,
            "libSceNpManager",
            SET_CONTENT_RESTRICTION,
            arguments,
            &memory,
        )
    };
    assert_eq!(set(24, 12, 0, 0), 0);
    assert_eq!(set(24, 0, 2, 0x1018), 0);
    assert_eq!(set(24, 0, 0x100, 0x1018), 0);
    assert_eq!(set(16, 12, 0, 0), INVALID_SIZE);
    assert_eq!(set(24, -1, 0, 0), INVALID_ARGUMENT);
    assert_eq!(set(24, 0, 0x101, 0x1018), INVALID_ARGUMENT);
    assert_eq!(set(24, 0, 1, 0), INVALID_ARGUMENT);
    let null = query(
        &registry,
        "libSceNpManager",
        SET_CONTENT_RESTRICTION,
        vec![0],
        &memory,
    );
    assert_eq!(null, INVALID_ARGUMENT);
}
