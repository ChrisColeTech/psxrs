use super::{Drain, Fields, Trace};
use std::time::{Duration, Instant};

#[test]
fn overlap_clips_at_entry_and_does_not_turn_unseen_gaps_into_service() {
    let origin = Instant::now();
    let at = |ns| origin + Duration::from_nanos(ns);
    let sample = Drain {
        target_end: Some(at(60)),
        snapshot_end: Some(at(90)),
        later_ns: 18,
        later_jobs: 2,
        ..Drain::default()
    };
    for (start, publication, expected) in [
        (35, 45, [15, 10, 15, 18, 10, 12]),
        (10, 45, [0, 25, 15, 18, 10, 12]),
        (5, 10, [0, 0, 40, 18, 10, 12]),
    ] {
        let trace = Trace::default();
        trace.start.set(at(start)).unwrap();
        trace.published.set(at(publication)).unwrap();
        let mut fields = Fields {
            drain_ns: 80,
            ..Fields::default()
        };
        fields.split(&trace, &sample, at(20), at(100));
        fields.finish((1, 83));
        assert_eq!(fields.invalid, 0);
        assert_eq!(fields.residual_ns, 3);
        assert_eq!(
            [
                fields.prefix_ns,
                fields.service_ns,
                fields.publication_to_end_ns,
                fields.later_ns,
                fields.return_ns,
                fields.unknown_ns
            ],
            expected
        );
    }
}

#[test]
fn incomplete_or_inverted_milestones_and_parent_overcharge_stay_visible() {
    let start = Instant::now();
    let end = start + Duration::from_nanos(20);
    let trace = Trace::default();
    trace.start.set(start).unwrap();
    let sample = Drain {
        target_end: Some(start),
        ..Drain::default()
    };
    let mut fields = Fields {
        drain_ns: 40,
        ..Fields::default()
    };
    fields.split(&trace, &sample, start, end);
    trace.published.set(end).unwrap();
    fields.split(&trace, &sample, start, end);
    fields.finish((2, 39));
    assert_eq!(fields.joined, 0);
    assert_eq!(fields.unmatched_ns, 40);
    let mut total = Fields::default();
    total.finish((1, 99));
    total.merge(&fields);
    assert_eq!(total.invalid, 2);
    assert_eq!(total.residual_ns, 99);
}
