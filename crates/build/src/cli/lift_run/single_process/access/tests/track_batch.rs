//! Compare the sampled and ordinary paths against independent sequential lookups.

use super::super::tests::tracker;
use super::{Look, MAX_REPORTS, STATE, draw};
use crate::constants::track::GUARD_PAGE_SHIFT;

const PAGE: u64 = 1 << GUARD_PAGE_SHIFT;

// Select a cohort for just this thread's next call. Never mutate the environment.
fn select(cohort: u64) {
    STATE.with(|state| {
        for seed in 1..100_000 {
            state.set(seed);
            if draw() == cohort {
                state.set(seed);
                return;
            }
        }
        panic!("no seed for {cohort}");
    });
}

#[test]
fn sampling_preserves_order_stamps_and_counters_across_changes() {
    let (mut reference, cpu) = tracker();
    let (mut observed, other) = tracker();
    reference.diagnostic = None;
    observed.diagnostic = Some(Box::default());
    let compare = |looks: &[Look], cohort| {
        let expected: Vec<_> = looks
            .iter()
            .map(|&(a, l, s)| reference.watch(a, l, s))
            .collect();
        select(cohort);
        let actual = observed.watch_many(looks);
        assert_eq!(actual, expected);
        assert_eq!(observed.counts(), reference.counts());
        actual
    };
    assert!(compare(&[], 0).is_empty());
    let initial = compare(&[(PAGE, PAGE * 3, None)], 1);
    let stamp = initial[0].stamp;
    let ranges = [
        (PAGE, PAGE * 3, stamp),
        (2 * PAGE, PAGE, stamp),
        (u64::MAX, 2, stamp),
        (PAGE, PAGE * 3, None),
        (80 * PAGE, PAGE, stamp),
        (0, 0, None),
    ];
    let before = compare(&ranges, 0);
    assert!(before[0].unchanged);
    assert!(!before[3].unchanged);
    assert_eq!(before[2].stamp, None);
    assert_eq!(before[5].stamp, None);
    cpu.write(2);
    other.write(2);
    let dirty = compare(&ranges, 1);
    assert!(!dirty[0].unchanged && !dirty[1].unchanged);
    for tracker in [&reference, &observed] {
        tracker.device_wrote(&[(PAGE + 4, 4)]);
    }
    let device = [(PAGE, PAGE, dirty[0].stamp)];
    assert!(!compare(&device, 2)[0].unchanged);
    for tracker in [&reference, &observed] {
        tracker.changing((9 * PAGE, PAGE), || ());
    }
    let stale = [(PAGE, PAGE, dirty[1].stamp)];
    assert!(!compare(&stale, 1)[0].unchanged);
}

#[test]
fn cohorts_separate_totals_from_lock_probes_and_invalid_ranges() {
    let (mut tracker, _) = tracker();
    tracker.diagnostic = Some(Box::default());
    let one = (PAGE, PAGE, None);
    select(0);
    let first = tracker.watch(PAGE, PAGE, None);
    select(1);
    tracker.watch_many(&[one]); // armed page, cache miss, now kept clean
    let mixed = [one, (PAGE, PAGE, first.stamp), (0, 0, None)];
    select(0);
    tracker.watch_many(&mixed);
    select(1);
    tracker.watch_many(&mixed);
    select(1);
    tracker.watch_many(&mixed[..2]);
    select(2);
    tracker.watch_many(&mixed);
    let report = tracker.diagnostic.as_ref().expect("opted in");
    let window = report.0.lock().expect("window");
    let [direct, single, multi] = &window.counts;
    assert_eq!((direct.calls, direct.ranges, direct.probes), (1, 1, 0));
    assert_eq!((single.calls, single.probes, single.detail.hits), (0, 1, 0));
    assert_eq!(single.detail.locks, 1);
    assert_eq!((multi.calls, multi.ranges), (1, 3));
    assert_eq!((multi.probes, multi.probed_ranges), (2, 5));
    assert_eq!((multi.detail.locks, multi.detail.hits), (4, 4));
    assert_eq!(multi.all_clean, 1);
    assert_eq!(tracker.counts()[0], 10);
}

#[test]
fn a_full_report_budget_still_serves_the_guest() {
    let (mut tracker, _) = tracker();
    tracker.diagnostic = Some(Box::default());
    let report = tracker.diagnostic.as_ref().expect("opted in");
    report.0.lock().expect("window").reports = MAX_REPORTS;
    select(1);
    let first = tracker.watch(PAGE, PAGE, None);
    select(0);
    assert!(tracker.watch(PAGE, PAGE, first.stamp).unchanged);
    assert_eq!(tracker.counts()[0], 2);
    let window = report.0.lock().expect("window");
    assert_eq!((window.counts[0].calls, window.counts[0].probes), (0, 0));
}
