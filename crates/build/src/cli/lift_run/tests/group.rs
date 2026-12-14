use std::time::Duration;

use super::super::{INTERVAL, Rate};
use super::*;

fn add(rate: &mut Rate, kind: Kind, now: Instant) -> Option<Group> {
    let (_, group) = rate.add(kind, Duration::ZERO, now, || (0, Duration::ZERO))?;
    Some(group.unwrap())
}

#[test]
fn submit_and_flip_boundaries_count_the_closing_event_once() {
    let start = Instant::now();
    let mut rate = Rate::new(start);
    rate.clock = Some(Clock::new(start));
    let end = start + INTERVAL;
    assert!(add(&mut rate, Kind::Flip, end - Duration::from_nanos(1)).is_none());
    let first = add(&mut rate, Kind::Submit, end).unwrap();
    assert_eq!((first.id, first.lo, first.hi), (1, 0, 1));
    assert_eq!((first.since, first.end), (start, end));
    assert!(matches!(first.trigger, Kind::Submit));

    let late = end + INTERVAL + Duration::from_millis(123);
    let empty = add(&mut rate, Kind::Submit, late).unwrap();
    assert_eq!((empty.id, empty.lo, empty.hi), (2, 1, 1));
    assert_eq!((empty.since, empty.end), (end, late));
    assert!(add(&mut rate, Kind::Flip, end + INTERVAL * 2).is_none());
    let flip = add(&mut rate, Kind::Flip, late + INTERVAL).unwrap();
    assert_eq!((flip.id, flip.lo, flip.hi), (3, 1, 3));
    assert_eq!((flip.since, flip.end), (late, late + INTERVAL));
    assert!(matches!(flip.trigger, Kind::Flip));
}

fn snapshot(clock: &mut Clock, since: Instant, delay: u64) -> Snapshot {
    let end = since + INTERVAL;
    let group = clock.close(since, end, 2, Kind::Flip);
    let at = |n| end + Duration::from_nanos(delay + n);
    let bounds = (at(60), at(80));
    let unix = Some(1_000 + (at(70) - clock.origin).as_nanos());
    Snapshot {
        group,
        phases: (at(10), at(20)),
        packets: (at(30), at(50)),
        wall: Anchor { bounds, unix },
        measured: true,
    }
}

#[test]
fn first_group_wraps_existing_lines_but_has_no_previous_swaps() {
    let start = Instant::now() - INTERVAL - INTERVAL;
    let first = snapshot(&mut Clock::new(start), start, 0);
    let mut line = String::from("graphics\nrenderer\n");
    finish(&mut line, Some(first.group), Some(first.phases), || {
        vec!["timers: 9 draw packets, 4 dispatches".to_owned()]
    });
    assert!(line.starts_with(
        "lift progress group begin: id=1\ngraphics\nrenderer\n\
         lift progress measured timers: 9 draw packets, 4 dispatches\n\
         lift progress group end: id=1 since_ns=0 end_ns=10000000000 trigger=flip"
    ));
    assert!(line.ends_with("measured=true adjacent=false\n"));
}

#[test]
fn delayed_snapshots_use_the_reset_ticket_and_keep_both_brackets() {
    let start = Instant::now();
    let mut clock = Clock::new(start);
    let first = snapshot(&mut clock, start, 500);
    let second = snapshot(&mut clock, first.group.end, 800);
    assert!(second.adjacent(&first));
    assert_eq!(second.offset(), Some((990, 1010)));
    let mut line = String::from("graphics\nrenderer\nmeasured\n");
    second.mark(&mut line, true);
    assert_eq!(
        line,
        "lift progress group begin: id=2\ngraphics\nrenderer\nmeasured\n\
         lift progress group end: id=2 since_ns=10000000000 end_ns=20000000000 \
         trigger=flip flips_lo=2 flips_hi=4 phases_before_ns=20000000810 \
         phases_after_ns=20000000820 measures_before_ns=20000000830 \
         measures_after_ns=20000000850 wall_before_ns=20000000860 unix_ns=20000001870 \
         wall_after_ns=20000000880 measured=true adjacent=true\n"
    );
}

#[test]
fn missing_overlapping_reordered_empty_or_drifting_pairs_are_not_adjacent() {
    let start = Instant::now();
    let mut clock = Clock::new(start);
    let mut a = snapshot(&mut clock, start, 0);
    let mut b = snapshot(&mut clock, a.group.end, 0);
    let c = snapshot(&mut clock, b.group.end, 0);
    assert!(!a.adjacent(&b));
    assert!(!c.adjacent(&a));
    assert!(b.adjacent(&a));
    b.group.hi = b.group.lo;
    assert!(!b.adjacent(&a));
    b.group.hi += 2;
    b.measured = false;
    assert!(!b.adjacent(&a));
    b.measured = true;
    let unix = b.wall.unix.take();
    assert!(!b.adjacent(&a));
    b.wall.unix = unix.map(|n| n + 21);
    assert!(!b.adjacent(&a));
    b.wall.unix = unix;
    assert!(b.adjacent(&a));
    a.wall.bounds.1 = b.group.end;
    assert!(!b.adjacent(&a));
    a.packets.1 = b.phases.1;
    assert!(!b.adjacent(&a));
}

#[test]
fn only_enabled_reads_the_clock_and_each_take_happens_once() {
    let start = Instant::now();
    let mut ticks = [start, start + Duration::from_nanos(45)].into_iter();
    let mut calls = 0;
    let (n, bounds) = bracket(
        true,
        || ticks.next().unwrap(),
        || {
            calls += 1;
            calls
        },
    );
    assert_eq!((n, calls), (1, 1));
    assert_eq!(bounds, Some((start, start + Duration::from_nanos(45))));
    assert!(ticks.next().is_none());
    let (n, bounds) = bracket(
        false,
        || panic!("unexpected clock"),
        || {
            calls += 1;
            calls
        },
    );
    assert_eq!((n, calls, bounds), (2, 2, None));
    let mut rate = Rate::new(start);
    let (mut line, group) = rate
        .add(Kind::Submit, Duration::ZERO, start + INTERVAL, || {
            (0, Duration::ZERO)
        })
        .unwrap();
    assert!(group.is_none());
    finish(&mut line, group, bounds, || vec!["sample".to_owned()]);
    assert_eq!(
        line,
        "lift progress graphics: 1 submits took 0 ms and 0 flips 0 ms in 10000 ms; \
         no frame times\nlift progress measured sample\n"
    );
}
