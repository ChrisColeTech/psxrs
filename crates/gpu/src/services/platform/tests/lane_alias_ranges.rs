use super::{LaneRange, copied_alias};

fn range(address: u64, bytes: u64, stored: bool) -> LaneRange {
    LaneRange {
        binding: 0,
        address,
        bytes,
        stored,
        padded: None,
        before: None,
    }
}

#[test]
fn copied_writable_overlap_is_rejected_in_either_direction() {
    // The same range (100, 100) shares one slot: `the_same_range_twice_is_not_an_alias`.
    for (at, bytes) in [(100, 96), (120, 20), (50, 75), (190, 20)] {
        let read = range(100, 100, false);
        let write = range(at, bytes, true);
        assert!(copied_alias(&read, &write, true));
        assert!(copied_alias(&write, &read, true));
    }
}

#[test]
fn adjacency_empty_read_only_and_direct_aliases_need_no_copy_fallback() {
    let write = range(100, 100, true);
    for other in [
        range(200, 100, true),
        range(0, 100, true),
        range(120, 0, true),
    ] {
        assert!(!copied_alias(&write, &other, true));
    }
    assert!(!copied_alias(
        &range(100, 100, false),
        &range(120, 50, false),
        true
    ));
    assert!(!copied_alias(&write, &range(120, 50, true), false));
}

#[test]
fn an_overflow_cannot_disguise_a_copied_writable_alias() {
    assert!(copied_alias(
        &range(u64::MAX - 8, 16, true),
        &range(0, 16, true),
        true
    ));
}

/// One range bound twice, read and stored, shares one slot when copied: no alias to refuse.
#[test]
fn the_same_range_twice_is_not_an_alias() {
    let (read, stored) = (range(100, 100, false), range(100, 100, true));
    assert!(!copied_alias(&read, &stored, true));
    assert!(!copied_alias(&stored, &stored, true));
    assert!(
        copied_alias(&read, &range(100, 96, true), true),
        "not the same range"
    );
    // Their shared slot is copied once each way: only its first place copies.
    let mut seen = Vec::new();
    let first = [0x100, 0x200, 0x100, 0x300, 0x200]
        .map(|slot| super::super::copies::first_at(&mut seen, slot));
    assert_eq!(first, [true, true, false, true, false]);
}
