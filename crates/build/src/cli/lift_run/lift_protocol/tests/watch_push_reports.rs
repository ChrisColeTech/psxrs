//! Push queries through the real pages lock, scratch, epoch and stamp paths.
use super::super::super::{Tracker, push::Push};
use super::{BASE, Block, Fake, HOT_HARVESTS, STRIPE_PAGES};
use crate::constants::guest::WATCH_PAGE as PAGE;
use crate::services::platform::ProcessMemory;
use std::sync::Arc;

#[test]
fn unions_record_only_their_own_pages_and_share_history_with_single_looks() {
    let memory = ProcessMemory::this_process().unwrap();
    let last = STRIPE_PAGES + 5;
    let block = Arc::new(Fake::plain([2, 3, last]));
    let tracker = Tracker::with_push(Push::new(Box::new(block.clone())));
    let batch = |stamp| {
        tracker.watch_many(
            &memory,
            BASE,
            &[
                (last * PAGE, 4, stamp),
                (3 * PAGE, 4, stamp),
                (2 * PAGE, 4, stamp),
            ],
        )
    };
    let first = batch(None);
    assert_eq!(first[1].stamp, first[2].stamp);
    assert_eq!(
        first[0].stamp.unwrap().epoch,
        first[1].stamp.unwrap().epoch + 1
    );
    let since = first[0].stamp.unwrap();
    block.guest_write(2);
    let next = batch(Some(since));
    assert!(next[0].unchanged && next[1].unchanged && !next[2].unchanged);
    assert_eq!(next[0].stamp.unwrap().epoch, since.epoch + 2);
    assert_eq!(
        tracker.written_since(2 * PAGE, 2 * PAGE, since),
        Some(vec![(2 * PAGE, PAGE)])
    );
    let one = |stamp| tracker.watch(&memory, BASE, (2 * PAGE, 4), stamp);
    assert!(!one(Some(since)).unchanged);
    assert!(one(next[2].stamp).unchanged);
    tracker.device_wrote(&[(3 * PAGE, 4)]);
    let after = batch(next[0].stamp);
    assert!(after[0].unchanged && !after[1].unchanged && after[2].unchanged);
    tracker.changing_range((2 * PAGE, 4), || {
        assert!(!one(after[2].stamp).unchanged);
    });
    assert!(!one(after[2].stamp).unchanged);
}

#[test]
fn hot_streaks_follow_the_tracker_across_workers_and_report_forms() {
    let memory = ProcessMemory::this_process().unwrap();
    let block = Arc::new(Fake::plain([7]));
    let tracker = Tracker::with_push(Push::new(Box::new(block.clone())));
    let mut since = None;
    for i in 0..HOT_HARVESTS {
        block.guest_write(7);
        let answer = if i % 2 == 0 {
            tracker.watch(&memory, BASE, (7 * PAGE, 4), since)
        } else {
            std::thread::scope(|s| {
                s.spawn(|| tracker.watch_many(&memory, BASE, &[(7 * PAGE, 4, since)])[0])
                    .join()
                    .unwrap()
            })
        };
        assert!(!answer.unchanged);
        assert_eq!(answer.stamp.unwrap().epoch, u64::from(i) + 1);
        since = answer.stamp;
    }
    assert!(!block.armed(7));
    assert!(!tracker.watch(&memory, BASE, (7 * PAGE, 4), since).unchanged);
}
