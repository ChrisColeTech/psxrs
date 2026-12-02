use std::collections::HashMap;

use super::identify::{Slots, guest_ids};
use super::*;

#[test]
fn the_switch_names_guest_thread_ids() {
    assert_eq!(parse("1,104"), Ok(vec![1, 104]));
    assert_eq!(parse(" 1 "), Ok(vec![1]));
    for wrong in ["", "0", "256", "1,x", "1;104"] {
        let error = parse(wrong).expect_err(wrong);
        assert!(error.contains("PSXRS_LIFT_SAMPLE"), "{error}");
    }
}

/// Fake remote memory: a context address to (guest id, `Cpu`).
fn reader(contexts: &[(u64, u64, u64)]) -> impl Fn(u64) -> Option<(u64, u64)> + '_ {
    |at| contexts.iter().find(|c| c.0 == at).map(|c| (c.1, c.2))
}

/// The runner's slot is the one where some thread holds guest id 1 and every set value is a
/// distinct guest context; another library's slot that merely holds pointers doesn't fit.
#[test]
fn the_guest_slot_is_the_one_holding_thread_one() {
    let contexts = [
        (0x100, 1, 0xc0),
        (0x200, 104, 0xc8),
        (0x300, 7, 0),
        (0x400, 1, 0xd0),
    ];
    let threads = [
        Slots {
            os_id: 11,
            values: vec![0x400, 0x100, 0],
        },
        Slots {
            os_id: 12,
            values: vec![0x400, 0x200, 0x300],
        },
        Slots {
            os_id: 13,
            values: vec![0, 0, 0],
        },
    ];
    let ids = guest_ids(&threads, reader(&contexts)).expect("one slot");
    assert_eq!(ids, HashMap::from([(1, 11), (104, 12)]));
}

#[test]
fn no_slot_or_two_slots_is_an_error() {
    let contexts = [(0x100, 1, 0xc0), (0x200, 2, 0xc8)];
    let none = [Slots {
        os_id: 11,
        values: vec![0x200, 0],
    }];
    let error = guest_ids(&none, reader(&contexts)).expect_err("none");
    assert!(
        error.contains("no TLS slot holds guest thread 1"),
        "{error}"
    );
    let two = [Slots {
        os_id: 11,
        values: vec![0x100, 0x100],
    }];
    let error = guest_ids(&two, reader(&contexts)).expect_err("two");
    assert!(error.contains("TLS slots 0, 1"), "{error}");
}

/// The marks are kept only after `enable`, per guest thread, until the import is answered.
#[test]
fn an_import_is_marked_until_it_is_answered() {
    marks::enable();
    marks::enter(201, 3, 0x1_4000_1234);
    let mark = marks::current(201).expect("marked");
    assert_eq!((mark.index, mark.caller), (3, 0x1_4000_1234));
    assert_eq!(marks::current(202), None);
    marks::leave(201);
    assert_eq!(marks::current(201), None);
    marks::enter(400, 1, 1); // past the runner's threads: ignored
    assert_eq!(marks::current(400), None);
}
