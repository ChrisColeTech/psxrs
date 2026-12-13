use super::{Observer, Stamp, Trace};
use crate::constants::overlap::LANE_STRADDLES;
use ash::vk::{Buffer, Fence, Handle};

#[test]
fn disabled_observer_never_inspects_work() {
    Observer::default().with(|_| panic!("disabled"));
}

#[test]
fn only_recorded_matching_ranges_count_and_fences_belong_to_one_run() {
    let mut t = Trace::default();
    let b = Buffer::from_raw(1);
    let mut now = Stamp {
        run: 7,
        full: 4,
        busy: true,
    };
    t.install(100, 20, b, 1, now);
    t.used(b, 105, 16, now);
    t.used(Buffer::from_raw(2), 100, 20, now);
    assert_eq!(t.counts.used, 0);
    t.used(b, 105, 15, now);
    let fence = (Fence::from_raw(3), 21);
    t.sent(7, fence);
    assert_eq!(t.live[&100].fence, Some(fence));
    now.run += 1;
    t.used(b, 100, 20, now);
    t.sent(7, fence);
    assert!(t.live[&100].fence.is_none());
    t.displaced(100, 1, true, now);
    assert_eq!(t.counts.used, 2);
    assert_eq!(t.counts.replacements, 1);
    assert_eq!(t.counts.sole_since_full, 1);
    assert_eq!(t.counts.retained, 1);
    assert_eq!(t.counts.idle_since_use, 0);
}

#[test]
fn idle_without_full_retirement_is_distinct_from_completed_and_unmapped() {
    let mut t = Trace::default();
    let b = Buffer::from_raw(5);
    let now = Stamp {
        run: 1,
        full: 0,
        busy: true,
    };
    for low in [10, 20, 30] {
        t.install(low, 10, b, 2, now);
        t.used(b, low, 10, now);
    }
    t.displaced(10, 2, true, Stamp { busy: false, ..now });
    let done = Stamp {
        full: 1,
        busy: false,
        ..now
    };
    t.retirement(done, true);
    t.displaced(20, 1, true, done);
    t.unmapped();
    assert_eq!(t.counts.idle_since_use, 1);
    assert_eq!(t.counts.sole_since_full, 0);
    assert_eq!(t.counts.unmapped, 1);
    assert_eq!(t.counts.displaced, 2);
    assert!(t.live.is_empty());
}

#[test]
fn turnover_totals_survive_the_detail_limit_and_failed_wait() {
    let mut t = Trace::default();
    let now = Stamp {
        run: 8,
        full: 3,
        busy: true,
    };
    for _ in 0..2 {
        for low in 1..=LANE_STRADDLES as u64 {
            t.install(low, 1, Buffer::from_raw(low), 1, now);
        }
        t.turnover();
        for low in 1..=LANE_STRADDLES as u64 {
            t.displaced(low, 1, false, now);
        }
    }
    t.retirement(now, false);
    t.host(0x868020000, 0, false, "a run stores there", false, now);
    assert_eq!(t.counts.turnovers, 2);
    assert_eq!(t.counts.displaced, 2 * LANE_STRADDLES as u64);
    assert_eq!(t.counts.gaps, 0);
    assert_eq!((t.counts.waits, t.counts.failed), (1, 1));
    assert_eq!(t.last.full, 3);
}
