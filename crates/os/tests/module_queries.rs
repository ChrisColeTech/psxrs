#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const FROM_ADDR: &str = "f7KBOafysXo";

fn registry() -> os::Registry {
    let mut registry = fixture_registry();
    let libc = os::ModuleRecord {
        name: "libc.sprx".to_owned(),
        segments: vec![(0x1_4200_0000, 0xb0000, 5), (0x1_420b_0000, 0x20000, 6)],
        tls: Some((2, 0x1_420c_0000, 0x10, 0x40, 0x80, 0x10)),
        init: 0x1_4200_1000,
        fini: 0x1_4200_2000,
        eh_frame: Some((0x1_420a_0000, 0x400, 0x1_420a_0400, 0x8000)),
        ..Default::default()
    };
    os::register_modules(&mut registry, vec![libc]).expect("modules");
    registry
}

fn u64_at(memory: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(memory[at..at + 8].try_into().expect("u64"))
}

fn u32_at(memory: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(memory[at..at + 4].try_into().expect("u32"))
}

#[test]
fn an_address_inside_a_module_reports_its_layout() {
    let registry = registry();
    let memory = fixture_memory(0x200);
    let result = query(
        &registry,
        "libkernel",
        FROM_ADDR,
        vec![0x1_420b_1234, 0, 0x1000],
        &memory,
    );
    assert_eq!(result, 0);
    let memory = memory.lock().expect("memory");
    assert_eq!(u64_at(&memory, 0), 424);
    assert_eq!(&memory[8..17], b"libc.sprx");
    assert_eq!(memory[17], 0);
    assert_eq!(u32_at(&memory, 268), 2);
    assert_eq!(u64_at(&memory, 272), 0x1_420c_0000);
    assert_eq!(u32_at(&memory, 284), 0x40);
    assert_eq!(u64_at(&memory, 296), 0x1_4200_1000);
    assert_eq!(u64_at(&memory, 304), 0x1_4200_2000);
    assert_eq!(u64_at(&memory, 328), 0x1_420a_0000);
    assert_eq!(u64_at(&memory, 336), 0x1_420a_0400);
    assert_eq!(u32_at(&memory, 344), 0x400);
    assert_eq!(u32_at(&memory, 348), 0x8000);
    assert_eq!(u64_at(&memory, 352 + 16), 0x1_420b_0000);
    assert_eq!(u32_at(&memory, 352 + 16 + 8), 0x20000);
    assert_eq!(u32_at(&memory, 352 + 16 + 12), 6);
    assert_eq!(u32_at(&memory, 416), 2);
}

#[test]
fn unknown_addresses_bad_flags_and_null_output_fail_by_code() {
    let registry = registry();
    let memory = fixture_memory(0x200);
    let at = |args: Vec<u64>| query(&registry, "libkernel", FROM_ADDR, args, &memory);
    assert_eq!(at(vec![0x1_4300_0000, 0, 0x1000]), 0x8002_0003);
    assert_eq!(at(vec![0x1_4200_0000, 3, 0x1000]), 0x8002_0016);
    assert_eq!(at(vec![0x1_4200_0000, 0, 0]), 0x8002_000e);
}
