//! One draw's looks with a shared report (`write_watch_many.rs`): which looks share, and that no
//! write a single look would see is lost, in the gap between ranges or at their edges.

use super::{PAGE, ProcessMemory, Tracker};
use crate::constants::guest::WATCH_MERGE_GAP_PAGES as GAP;
use os::watch::{Stamp, Watched};

use super::super::many::{Look, groups, members};
use std::ops::RangeInclusive;

#[path = "watch_batches.rs"]
mod batches;

#[test]
fn looks_share_a_report_only_when_their_pages_are_close() {
    // Page 2 + GAP + 1 leaves exactly GAP pages after page 2: shared. The next range leaves
    // GAP + 1 pages: a report of its own, and the last one the same.
    let joined = 2 + GAP + 1;
    let apart = joined + GAP + 2;
    let last = apart + 1 + GAP + 2;
    let pages = [
        Some(apart..=apart + 1),
        None,
        Some(0..=2),
        Some(joined..=joined),
        Some(1..=1),
        Some(last..=last + 9),
    ];
    let found = grouped(&pages);
    let wanted = [
        (0..=joined, vec![2, 4, 3]),
        (apart..=apart + 1, vec![0]),
        (last..=last + 9, vec![5]),
    ];
    assert_eq!(found, wanted);
}

fn grouped(pages: &[Option<RangeInclusive<u64>>]) -> Vec<(RangeInclusive<u64>, Vec<usize>)> {
    let looks: Vec<_> = pages
        .iter()
        .map(|p| match p {
            Some(r) => (r.start() * PAGE, (r.end() - r.start() + 1) * PAGE, None),
            None => (0, 0, None),
        })
        .collect();
    let batch = groups(members(&looks), GAP);
    batch
        .unions
        .into_iter()
        .map(|(union, span)| {
            let members = batch.members[span].iter().map(|m| m.index).collect();
            (union, members)
        })
        .collect()
}

#[test]
fn flat_spans_match_stable_grouping_with_holes_ties_and_nested_ranges() {
    for count in 0..=80 {
        let pages: Vec<_> = (0..count)
            .map(|i| {
                let start = (i * 31 + count) % 17 * (GAP + 1);
                (!i.is_multiple_of(7)).then_some(start..=start + i % 11)
            })
            .collect();
        let mut order: Vec<_> = pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, p.clone()?)))
            .collect();
        order.sort_by_key(|(_, p)| *p.start());
        let mut expected: Vec<(RangeInclusive<u64>, Vec<usize>)> = Vec::new();
        for (index, range) in order {
            match expected.last_mut() {
                Some((union, members)) if *range.start() <= union.end() + GAP + 1 => {
                    *union = *union.start()..=(*union.end()).max(*range.end());
                    members.push(index);
                }
                _ => expected.push((range, vec![index])),
            }
        }
        assert_eq!(grouped(&pages), expected);
    }
}

#[test]
fn overflowing_base_skips_the_union_but_a_failed_report_disables_tracking() {
    let memory = ProcessMemory::this_process().unwrap();
    let tracker = Tracker::default();
    let looks = [(0x1_0000, 8, Some(Stamp::default())), (0x1_0010, 8, None)];
    let unknown = [Watched::unknown(); 2];
    assert_eq!(tracker.watch_many(&memory, u64::MAX, &looks), unknown);
    assert!(!tracker.off.load(super::Ordering::Relaxed));
    // The process has no write-watch reservation at 64 KiB.
    assert_eq!(tracker.watch_many(&memory, 0, &looks), unknown);
    assert!(tracker.off.load(super::Ordering::Relaxed));
    let valid = crate::services::platform::watched_pages(32);
    assert_ne!(valid, 0);
    assert_eq!(tracker.watch_many(&memory, valid, &looks), unknown);
}

#[test]
fn duplicate_ranges_compare_their_own_epochs_in_original_order() {
    let memory = ProcessMemory::this_process().unwrap();
    let base = crate::services::platform::watched_pages(4);
    assert_ne!(base, 0);
    let tracker = Tracker::default();
    let old = tracker.watch(&memory, base, (PAGE, 8), None).stamp.unwrap();
    memory.write(base + PAGE, &[42]).unwrap();
    let new = tracker
        .watch(&memory, base, (PAGE, 8), Some(old))
        .stamp
        .unwrap();
    let looks = [
        (PAGE, 8, Some(new)),
        (0, PAGE, Some(old)),
        (PAGE, 8, Some(old)),
    ];
    let answers = tracker.watch_many(&memory, base, &looks);
    assert_eq!(answers[0].stamp, answers[2].stamp);
    assert_eq!(
        answers.iter().map(|w| w.unchanged).collect::<Vec<_>>(),
        [true, true, false]
    );
}

/// A shared report reports the gap's pages too, and records them: a later look that covers the
/// gap still sees the write. Writes at a range's first and last byte are seen by that range only.
/// A page well past the second range's merge distance.
const FAR: u64 = 14 + GAP + 8;

#[test]
fn no_write_is_lost_in_a_gap_or_at_an_edge() {
    let memory = ProcessMemory::this_process().expect("handle");
    let base = crate::services::platform::watched_pages(FAR as usize + 1);
    assert_ne!(base, 0);
    let tracker = Tracker::default();
    let gap_look: Look = (6 * PAGE, 8, None);
    let gap = tracker.watch(&memory, base, (gap_look.0, gap_look.1), None);
    // The third range is more than GAP pages past the second: a report of its own.
    let looks = |since: [Option<Stamp>; 3]| -> Vec<Look> {
        vec![
            (0, PAGE, since[0]),
            (12 * PAGE, 2 * PAGE, since[1]),
            (FAR * PAGE, PAGE, since[2]),
        ]
    };
    let first = tracker.watch_many(&memory, base, &looks([None; 3]));
    assert!(first.iter().all(|w| w.stamp.is_some() && !w.unchanged));
    let stamps = |answers: &[Watched]| [answers[0].stamp, answers[1].stamp, answers[2].stamp];
    // A write between the first two ranges, which share a report.
    memory.write(base + 6 * PAGE + 4, &[7]).expect("write");
    let shared = tracker.watch_many(&memory, base, &looks(stamps(&first)));
    assert!(
        shared.iter().all(|w| w.unchanged),
        "none of their pages was written"
    );
    let seen = tracker.watch(&memory, base, (gap_look.0, gap_look.1), gap.stamp);
    assert!(
        !seen.unchanged,
        "the shared report recorded the gap's write"
    );
    // The edges: the first range's last byte, the second's first; the third is apart.
    memory.write(base + PAGE - 1, &[1]).expect("write");
    memory.write(base + 12 * PAGE, &[2]).expect("write");
    let edges = tracker.watch_many(&memory, base, &looks(stamps(&shared)));
    assert_eq!(
        edges.iter().map(|w| w.unchanged).collect::<Vec<_>>(),
        [false, false, true]
    );
    memory
        .write(base + (FAR + 1) * PAGE - 1, &[3])
        .expect("write");
    let apart = tracker.watch_many(&memory, base, &looks(stamps(&edges)));
    assert_eq!(
        apart.iter().map(|w| w.unchanged).collect::<Vec<_>>(),
        [true, true, false]
    );
    // Each report clears what it listed, and was recorded: nothing since, for every range.
    let quiet = tracker.watch_many(&memory, base, &looks(stamps(&apart)));
    assert!(quiet.iter().all(|w| w.unchanged));
    // A mapping change since makes every look changed, shared or not.
    tracker.changing(|| ());
    let moved = tracker.watch_many(&memory, base, &looks(stamps(&quiet)));
    assert!(moved.iter().all(|w| !w.unchanged));
}

/// Looks nothing can answer stay unknown one by one, and the rest are still answered.
#[test]
fn an_impossible_look_is_unknown_on_its_own() {
    let memory = ProcessMemory::this_process().expect("handle");
    let base = crate::services::platform::watched_pages(4);
    let tracker = Tracker::default();
    let looks: Vec<Look> = vec![(0, 0, None), (0, 8, None), (u64::MAX, 2, None)];
    let answers = tracker.watch_many(&memory, base, &looks);
    assert_eq!(answers[0], Watched::unknown());
    assert!(answers[1].stamp.is_some());
    assert_eq!(answers[2], Watched::unknown());
}
