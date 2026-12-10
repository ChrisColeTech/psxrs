use super::Writes;

#[test]
fn a_read_touches_only_the_ranges_the_runs_may_write() {
    let mut writes = Writes::default();
    writes.add(Some(&[(0x1000, 0x100), (0x4000, 0)]));
    assert!(writes.touch(0x10fc, 4));
    assert!(!writes.touch(0x1100, 4));
    assert!(!writes.touch(0x4000, 4), "an empty buffer writes nothing");
    assert!(!writes.touch(0x800, 0x800));
}

#[test]
fn an_unbounded_dispatch_touches_every_read() {
    let mut writes = Writes::default();
    writes.add(Some(&[(0x1000, 4)]));
    writes.add(None);
    assert!(writes.touch(0xdead_0000, 4));
}

#[test]
fn too_many_ranges_count_as_any_memory() {
    let mut writes = Writes::default();
    let ranges: Vec<_> = (0..=super::MOST_RANGES as u64)
        .map(|at| (at * 0x100, 4))
        .collect();
    writes.add(Some(&ranges));
    assert!(writes.touch(0xffff_0000, 4));
}

#[test]
fn queued_labels_and_copies_are_read_in_order() {
    let mut writes = Writes::default();
    assert_eq!(writes.queued_word(0x2000), None);
    writes.queue(0x2000, 4, Some(7));
    assert_eq!(writes.queued_word(0x2000), Some(Some(7)));
    assert!(writes.touch(0x2000, 4));
    writes.queue(0x1ffc, 8, None);
    assert_eq!(
        writes.queued_word(0x2000),
        Some(None),
        "a later copy covers the label"
    );
    writes.queue(0x2000, 4, Some(9));
    assert_eq!(writes.queued_word(0x2000), Some(Some(9)));
    let ranges: Vec<_> = writes.queued_ranges().collect();
    assert_eq!(ranges, [(0x2000, 4), (0x1ffc, 8), (0x2000, 4)]);
}
