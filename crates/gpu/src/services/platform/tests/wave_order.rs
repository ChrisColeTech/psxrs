use super::{Order, Touches};

fn touches<'a>(reads: &'a [(u64, u64)], writes: &'a [(u64, u64)]) -> Touches<'a> {
    Touches {
        reads,
        writes,
        whole: false,
    }
}

#[test]
fn without_ranges_every_lane_dispatch_is_followed_by_a_barrier() {
    let mut order = Order::default();
    let all = [(0x1000, 0x100)];
    for _ in 0..3 {
        assert!(!order.before_lane(false, 1, &touches(&all, &all)));
        assert!(Order::after_lane(false));
    }
    assert!(!order.before_whole(false, 1));
}

#[test]
fn by_range_dispatches_that_do_not_meet_run_together() {
    let mut order = Order::default();
    let first = touches(&[(0x1000, 0x100)], &[(0x2000, 0x100)]);
    assert!(!order.before_lane(true, 1, &first));
    assert!(!Order::after_lane(true));
    // Reads what the first read, stores elsewhere: no barrier.
    let second = touches(&[(0x1000, 0x80)], &[(0x3000, 0x100)]);
    assert!(!order.before_lane(true, 1, &second));
    assert!(!order.before_lane(true, 1, &touches(&[(0x5000, 0x10)], &[])));
}

#[test]
fn by_range_a_read_of_what_was_stored_waits_for_it() {
    let mut order = Order::default();
    assert!(!order.before_lane(true, 1, &touches(&[], &[(0x1000, 0x100)])));
    assert!(order.before_lane(true, 1, &touches(&[(0x10ff, 4)], &[])));
    // The barrier cleared what came before: the same read again runs with it.
    assert!(!order.before_lane(true, 1, &touches(&[(0x10ff, 4)], &[])));
}

#[test]
fn by_range_a_store_waits_for_earlier_reads_and_stores_there() {
    let mut order = Order::default();
    assert!(!order.before_lane(true, 1, &touches(&[(0x2000, 0x10)], &[])));
    assert!(order.before_lane(true, 1, &touches(&[], &[(0x200f, 1)])));
    assert!(order.before_lane(true, 1, &touches(&[], &[(0x200f, 1)])));
    // Ranges end to end do not meet.
    assert!(!order.before_lane(true, 1, &touches(&[], &[(0x2010, 0x10)])));
}

#[test]
fn by_range_memory_no_range_names_orders_both_ways() {
    let mut order = Order::default();
    assert!(!order.before_lane(true, 1, &touches(&[(0x1000, 4)], &[])));
    let whole = Touches {
        reads: &[],
        writes: &[],
        whole: true,
    };
    assert!(order.before_lane(true, 1, &whole));
    assert!(order.before_lane(true, 1, &touches(&[(0x9000, 4)], &[])));
}

#[test]
fn by_range_a_new_run_or_a_wave_dispatch_starts_over() {
    let mut order = Order::default();
    assert!(!order.before_lane(true, 1, &touches(&[], &[(0x1000, 4)])));
    // A new run begins with its own barrier.
    assert!(!order.before_lane(true, 2, &touches(&[(0x1000, 4)], &[])));
    assert!(order.before_whole(true, 2), "a lane dispatch is pending");
    assert!(
        !order.before_whole(true, 2),
        "the wave dispatch's own barrier follows it"
    );
    let both = touches(&[(0x1000, 4)], &[(0x1000, 4)]);
    assert!(!order.before_lane(true, 2, &both));
}
