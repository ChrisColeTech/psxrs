use std::sync::atomic::Ordering;

use os::Protections;

use super::{PAGE, allows, check, protect};
use crate::services::platform::execution_dynamic::DynamicMappings;

const CONSOLE_PAGE: u64 = 0x4000;
/// Above the range the mappings without a hint are given.
const FIRST: u64 = 0x70_0000_0000;
const SECOND: u64 = FIRST + 0x2_0000;

/// The guest's mappings change, across two of them and the hole between, and then the host sees
/// the write refused. Both ends outside the range keep their access.
#[test]
fn a_write_is_refused_after_protection_and_holes_are_skipped() {
    let dynamic = DynamicMappings::new();
    dynamic.map(FIRST, 0x1_0000, 3, 0).expect("first");
    dynamic.map(SECOND, 0x1_0000, 3, 0).expect("second");
    let asked = &dynamic.protected().asked;
    assert_eq!(asked.reported(SECOND).expect("recorded"), Some(3));
    let guest = dynamic.ranges().expect("ranges");
    let start = FIRST + CONSOLE_PAGE;
    let size = SECOND + CONSOLE_PAGE - start;
    assert!(allows(start, 8, true));
    protect(&guest, (start, size), Protections::READ).expect("protect");
    assert!(allows(start, 8, false) && !allows(start, 8, true));
    assert!(allows(SECOND, 8, false) && !allows(SECOND, 8, true));
    assert!(allows(start - 8, 8, true), "before the range");
    assert!(allows(SECOND + CONSOLE_PAGE, 8, true), "after the range");
    assert!(!allows(start - 4, 8, true), "a write into the range");
    assert!(!allows(FIRST + 0x1_0000, 8, false), "the hole");
    // the host looks at pages only once the guest has protected some
    assert!(check(&dynamic, (start, 8), true).is_ok());
    dynamic.protected().any.store(true, Ordering::SeqCst);
    let error = check(&dynamic, (start, 8), true).expect_err("read-only");
    let named = format!("{start:#x}+0x8");
    assert!(error.to_string().contains(&named), "{error}");
    assert!(check(&dynamic, (start, 8), false).is_ok());
    assert!(check(&dynamic, (0, 8), false).is_err(), "null");
    protect(&guest, (start, size), 0).expect("no access");
    assert!(!allows(start, 8, false));
    let write = Protections::READ | Protections::WRITE;
    protect(&guest, (start, size), write).expect("write");
    assert!(allows(start, 8, true) && allows(SECOND, 8, true));
}

/// Memory of the host is never changed: the call fails and leaves the guest's part alone too.
#[test]
fn the_hosts_memory_is_refused() {
    let host = vec![0u8; 4 * PAGE as usize];
    let page = (host.as_ptr() as u64).next_multiple_of(PAGE);
    let error = protect(&[(FIRST, FIRST + PAGE)], (page, PAGE), 0).expect_err("host memory");
    assert!(error.to_string().contains("not the guest's memory"));
    assert!(allows(page, 8, true));
}
