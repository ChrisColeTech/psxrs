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

#[test]
fn ranges_that_meet_or_overlap_are_kept_as_one() {
    let mut writes = Writes::default();
    writes.add(Some(&[
        (0x3000, 0x100),
        (0x1000, 0x100),
        (0x1100, 0x80),
        (0x10f0, 0x20),
    ]));
    writes.add(Some(&[(0x2ff0, 0x20), (0x0f00, 0x2200)]));
    // 0x0f00 to 0x3100: the last range's end, which the second add's first one reaches.
    assert_eq!(writes.planned(), [(0x0f00, 0x2200)]);
    assert!(writes.touch(0x30fc, 4));
    assert!(!writes.touch(0x3100, 4));
    assert!(!writes.touch(0x0e00, 0x100));
}

#[test]
fn a_host_write_waits_for_the_runs_that_read_or_write_its_bytes() {
    let mut writes = Writes::default();
    writes.read(Some((0x1000, 0x100)));
    writes.stored(0x8000, 0x10);
    assert_eq!(writes.reaches(0x10fc, 4, true), Some("a run reads there"));
    assert_eq!(writes.reaches(0x8008, 4, true), Some("a run stores there"));
    assert_eq!(writes.reaches(0x1100, 0x100, true), None);
    assert!(
        !writes.touch(0x1000, 4),
        "a host read of what runs only read waits for nothing"
    );
    assert_eq!(writes.reaches(0x1000, 4, false), None);
    assert_eq!(writes.reaches(0x8000, 4, false), Some("a run stores there"));
    writes.read(None);
    assert_eq!(
        writes.reaches(0xdead_0000, 4, true),
        Some("a run may read any memory")
    );
    writes.queue(0x2000, 4, Some(1));
    let why = writes.reaches(0x2000, 4, true);
    assert_eq!(why, Some("a queued label or copy writes there"));
    writes.add(None);
    assert_eq!(
        writes.reaches(0x10, 4, false),
        Some("a run may write any memory")
    );
}

#[test]
fn a_lane_dispatchs_stores_are_planned_and_kept_to_be_told() {
    let mut writes = Writes::default();
    writes.stored(0x5000, 0x40);
    writes.stored(0x5040, 0x40);
    writes.add(Some(&[(0x9000, 4)]));
    assert!(writes.touch(0x507c, 4));
    assert_eq!(
        writes.queued_word(0x5000),
        Some(None),
        "a dispatch may write it: not readable in order"
    );
    assert_eq!(writes.queued_word(0x6000), None);
    assert_eq!(writes.lane_ranges().collect::<Vec<_>>(), [(0x5000, 0x80)]);
}

#[test]
fn a_proven_label_waits_only_for_a_later_fence_or_an_unbounded_writer() {
    let mut writes = Writes::default();
    writes.stored(0x1000, 0x1_0000);
    writes.read(Some((0x2000, 0x100)));
    writes.read(None);
    assert_eq!(
        writes.reaches_label(0x1010, 8),
        None,
        "a stored V# and reads don't"
    );
    assert_eq!(writes.stored_span(0x1010), Some((0x1000, 0x1_0000)));
    writes.queue(0x1010, 4, Some(3));
    let why = writes.reaches_label(0x1010, 8);
    assert_eq!(why, Some("a queued label or copy writes there"));
    assert_eq!(writes.reaches_label(0x1018, 8), None);
    writes.add(None);
    assert_eq!(
        writes.reaches_label(0x9000, 4),
        Some("a run may write any memory")
    );
}
