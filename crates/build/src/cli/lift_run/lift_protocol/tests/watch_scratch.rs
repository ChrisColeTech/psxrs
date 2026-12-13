use super::{PAGE, Pages, ProcessMemory, Tracker};
use crate::constants::guest::WATCH_SCRATCH_BYTES;

#[test]
fn prepare_watch_real_queries_reuse_capacity_and_keep_edge_writes() {
    let memory = ProcessMemory::this_process().expect("handle");
    let base = crate::services::platform::watched_pages(16);
    assert_ne!(base, 0);
    let tracker = Tracker::default();
    let first = tracker.watch(&memory, base, (0, 16 * PAGE), None);
    assert!(first.stamp.is_some());
    let storage = {
        let p = tracker.pages.lock().expect("tracker");
        (p.written.as_ptr(), p.written.capacity())
    };
    for _ in 0..1000 {
        assert!(
            tracker
                .watch(&memory, base, (0, 16 * PAGE), first.stamp)
                .unchanged
        );
    }
    {
        let p = tracker.pages.lock().expect("tracker");
        assert_eq!(storage, (p.written.as_ptr(), p.written.capacity()));
        assert!(p.written.is_empty());
    }
    memory.write(base, &[1]).expect("first byte");
    memory.write(base + 16 * PAGE - 1, &[2]).expect("last byte");
    let next = tracker.watch(&memory, base, (0, 16 * PAGE), first.stamp);
    assert!(!next.unchanged);
    assert!(
        tracker
            .watch(&memory, base, (0, 16 * PAGE), next.stamp)
            .unchanged
    );
    tracker.changing(|| ());
    assert!(
        !tracker
            .watch(&memory, base, (0, 16 * PAGE), next.stamp)
            .unchanged
    );
}

#[test]
fn prepare_watch_oversized_report_is_complete_and_does_not_replace_warm_storage() {
    let mut pages = Pages::default();
    let first = pages
        .report(0, PAGE as usize, |_, written| {
            written.push(0);
            Ok(())
        })
        .expect("first");
    let storage = (pages.written.as_ptr(), pages.written.capacity());
    let count = WATCH_SCRATCH_BYTES / size_of::<u64>() + 1;
    let report = pages
        .report(0, count * PAGE as usize, |_, written| {
            written.extend((0..count).map(|i| i as u64 * PAGE));
            Ok(())
        })
        .expect("full large report");
    assert_eq!(pages.last.len(), count);
    assert!(!pages.unchanged((count - 1) as u64..=(count - 1) as u64, first));
    assert!(pages.unchanged(0..=(count - 1) as u64, report));
    assert_eq!(storage, (pages.written.as_ptr(), pages.written.capacity()));
    let epoch = pages.epoch;
    assert!(
        pages
            .report(0, PAGE as usize, |_, written| {
                written.push(0);
                Err("query failed".into())
            })
            .is_err()
    );
    assert_eq!(pages.epoch, epoch);
    assert!(pages.written.is_empty());
    assert!(pages.written.capacity() * size_of::<u64>() <= WATCH_SCRATCH_BYTES);
}
