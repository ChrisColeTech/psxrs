use super::*;
use std::time::Duration as D;

#[test]
fn notifications_are_not_also_cleanup_and_failed_waits_stay_visible() {
    let start = Instant::now();
    let mut total = Total::default();
    let full = Sample {
        waits: 3,
        wait: D::from_millis(7),
        cleanup: Some(start + D::from_millis(8)),
        notify: D::from_millis(2),
    };
    total.add(full, false, start, start + D::from_millis(12));
    let failed = Sample {
        waits: 1,
        wait: D::from_millis(3),
        ..Sample::default()
    };
    total.add(failed, true, start, start + D::from_millis(3));
    assert_eq!((total.calls, total.failed, total.waits), (2, 1, 4));
    assert_eq!(total.wait, D::from_millis(10));
    assert_eq!(total.cleanup, D::from_millis(2));
    assert_eq!(total.notify, D::from_millis(2));
    assert_eq!(total.other, D::from_millis(1));
    assert_eq!(total.longest, D::from_millis(12));
}

#[test]
fn scope_and_detail_stay_separate_in_half_open_buckets() {
    let mut bucket = Bucket::default();
    let names = ("DispatchDirect", "host read", "a run stores there");
    for scope in [Scope::Oldest, Scope::Fallback, Scope::Direct] {
        bucket.at(500, scope, names).calls += 1;
    }
    bucket.at(749, Scope::Direct, names).calls += 1;
    bucket
        .at(749, Scope::Direct, (names.0, names.1, "other"))
        .calls += 1;
    assert_eq!(bucket.totals.len(), 4);
    assert_eq!(bucket.start, 500);
    assert_eq!(bucket.totals[&(Scope::Direct, names)].calls, 2);
    bucket.totals.clear();
    assert_eq!(bucket.at(750, Scope::Direct, names).calls, 0);
    assert_eq!(bucket.start, 750);
    bucket.totals.clear();
}

#[test]
fn disabled_and_timed_observers_notify_once_and_errors_propagate() {
    let mut calls = 0;
    ().notify(|| calls += 1);
    let result: Result<(), _> = measure(Scope::Fallback, |sample| {
        sample.waited(Instant::now());
        sample.cleanup();
        sample.notify(|| calls += 1);
        Err(Error::Driver("failed status".into()))
    });
    assert!(matches!(result, Err(Error::Driver(text)) if text == "failed status"));
    assert_eq!(calls, 2);
    BUCKET.with_borrow_mut(|bucket| {
        let total = &bucket.totals[&(Scope::Fallback, ("-", "settle", "-"))];
        assert_eq!((total.calls, total.waits, total.failed), (1, 1, 1));
        bucket.totals.clear();
    });
}
