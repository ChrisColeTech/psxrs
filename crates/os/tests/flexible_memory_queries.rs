#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const MAP_NAMED: &str = "mL8NDH86iQI";
const MAP: &str = "IWIBBdTHit4";
const AVAILABLE: &str = "aNz11fnnzi4";
const PAGE: u64 = 0x4000;

/// 64 MiB reserved plus four pages of budget.
fn registry() -> os::Registry {
    let mut registry = fixture_registry();
    os::register_flexible_memory(&mut registry, (64 << 20) + 4 * PAGE).expect("flexible");
    registry
}

fn u64_at(memory: &std::sync::Mutex<Vec<u8>>, at: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[at..at + 8]
            .try_into()
            .expect("u64"),
    )
}

/// A mapping without a hint writes the backend's address to `*addr_in_out` and spends budget;
/// a request past the budget is EINVAL.
#[test]
fn mappings_report_their_address_and_spend_the_budget() {
    let registry = registry();
    let memory = fixture_memory(0x40);
    memory.lock().expect("memory")[0x20..0x24].copy_from_slice(b"heap");
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(MAP_NAMED, vec![0x1000, 2 * PAGE, 3, 0, 0x1020]), 0);
    let mapped = u64_at(&memory, 0);
    assert_eq!(mapped % PAGE, 0);
    assert!(mapped >= 0x1040);
    assert_eq!(call(AVAILABLE, vec![0x1010]), 0);
    assert_eq!(u64_at(&memory, 0x10), 2 * PAGE);
    memory.lock().expect("memory")[0..8].copy_from_slice(&[0; 8]);
    assert_eq!(call(MAP, vec![0x1000, 2 * PAGE, 3, 0]), 0);
    assert_eq!(call(MAP, vec![0x1000, PAGE, 3, 0]), INVALID);
    assert_eq!(call(AVAILABLE, vec![0x1010]), 0);
    assert_eq!(u64_at(&memory, 0x10), 0);
}

/// Zero or unaligned lengths are EINVAL, a null name or output EFAULT, and a name with no
/// terminator in 32 bytes ENAMETOOLONG; none of them spends budget.
#[test]
fn malformed_requests_are_refused() {
    let registry = registry();
    let memory = fixture_memory(0x60);
    memory.lock().expect("memory")[0x20..0x40].fill(b'x');
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(MAP, vec![0x1000, 0, 3, 0]), INVALID);
    assert_eq!(call(MAP, vec![0x1000, 0x1000, 3, 0]), INVALID);
    assert_eq!(call(MAP, vec![0, PAGE, 3, 0]), FAULT);
    assert_eq!(call(MAP_NAMED, vec![0x1000, PAGE, 3, 0, 0]), FAULT);
    assert_eq!(
        call(MAP_NAMED, vec![0x1000, PAGE, 3, 0, 0x1020]),
        NAME_TOO_LONG
    );
    assert_eq!(call(AVAILABLE, vec![0]), INVALID);
    assert_eq!(call(AVAILABLE, vec![0x1010]), 0);
    assert_eq!(u64_at(&memory, 0x10), 4 * PAGE);
}
