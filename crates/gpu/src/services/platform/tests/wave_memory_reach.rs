use std::collections::BTreeMap;

use super::over;

const CELL: u64 = 256 << 20;

/// Two sections: one of three cells from 0x8_0000_0000 (the last one short), one of a cell.
fn cut() -> BTreeMap<u64, (u64, u64)> {
    let base = 0x8_0000_0000;
    BTreeMap::from([
        (base, (CELL, 0x1000_0000)),
        (base + CELL, (CELL, 0x2000_0000)),
        (base + 2 * CELL, (0x10_0000, 0x3000_0000)),
        (0x9_0000_0000, (CELL, 0x5000_0000)),
    ])
}

#[test]
fn a_range_reaches_only_the_pieces_it_touches() {
    let found = over(&cut(), 0x8_0000_1000, 0x100);
    assert_eq!(found, vec![(0x8_0000_0000, CELL, 0x1000_0000)]);
}

#[test]
fn a_range_across_a_cell_boundary_reaches_both_pieces() {
    let found = over(&cut(), 0x8_0000_0000 + CELL - 0x10, 0x20);
    let starts: Vec<u64> = found.iter().map(|it| it.0).collect();
    assert_eq!(starts, vec![0x8_0000_0000, 0x8_0000_0000 + CELL]);
}

#[test]
fn a_range_ending_on_a_piece_start_does_not_reach_it() {
    let found = over(&cut(), 0x8_0000_0000 + CELL - 0x10, 0x10);
    assert_eq!(found.len(), 1);
}

#[test]
fn memory_no_section_holds_and_empty_ranges_reach_nothing() {
    assert!(over(&cut(), 0x8_0000_0000 + 2 * CELL + 0x20_0000, 0x10).is_empty());
    assert!(over(&cut(), 0x7_0000_0000, 0x1000).is_empty());
    assert!(over(&cut(), 0x8_0000_1000, 0).is_empty());
    assert!(over(&cut(), u64::MAX - 4, 0x10).is_empty());
}

#[test]
fn a_range_before_the_first_piece_reaches_from_its_start() {
    let found = over(&cut(), 0x7_ffff_f000, 0x2000);
    assert_eq!(found, vec![(0x8_0000_0000, CELL, 0x1000_0000)]);
}
