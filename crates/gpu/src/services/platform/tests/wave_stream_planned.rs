//! The runs' writes kept per run (`wave_stream_planned.rs`): a host access names the newest
//! run that reaches it, so it waits for that run's place in the queue and no later one.

use super::{Newest, Planned};

/// Three runs sent, each storing its own range, and an open run storing a fourth.
fn three_sent_and_one_open() -> Planned {
    let mut planned = Planned::default();
    for at in [0x1000, 0x2000, 0x3000] {
        planned.add(Some(&[(at, 0x100)]));
        planned.sent_open();
    }
    planned.add(Some(&[(0x4000, 0x100)]));
    planned
}

#[test]
fn a_read_waits_for_the_newest_run_that_stores_there_and_no_later_one() {
    let planned = three_sent_and_one_open();
    let newest = |at| planned.newest(at, 4, false).map(|(newest, _)| newest);
    assert_eq!(newest(0x1000), Some(Newest::Sent(0)));
    assert_eq!(newest(0x2010), Some(Newest::Sent(1)));
    assert_eq!(newest(0x4000), Some(Newest::Open));
    assert_eq!(newest(0x9000), None);
    // Together, as before: every run's writes.
    assert!(planned.reaches(0x1000, 4, false).is_some());
}

#[test]
fn two_runs_storing_the_same_bytes_name_the_newer_one() {
    let mut planned = three_sent_and_one_open();
    planned.sent_open();
    planned.add(Some(&[(0x1000, 4)]));
    planned.sent_open();
    assert_eq!(
        planned.newest(0x1000, 4, false).map(|(newest, _)| newest),
        Some(Newest::Sent(4))
    );
}

#[test]
fn a_write_waits_for_the_newest_run_that_reads_there_too() {
    let mut planned = Planned::default();
    planned.read(Some((0x8000, 0x40)));
    planned.sent_open();
    planned.add(Some(&[(0x1000, 4)]));
    planned.sent_open();
    assert_eq!(
        planned.newest(0x8000, 4, false),
        None,
        "a read: no run writes there"
    );
    let write = planned.newest(0x8000, 4, true).map(|(newest, _)| newest);
    assert_eq!(write, Some(Newest::Sent(0)));
}

#[test]
fn an_ended_run_no_longer_waits_unless_what_it_wrote_went_untold() {
    let mut planned = three_sent_and_one_open();
    assert!(planned.ended_oldest().is_some());
    assert_eq!(planned.newest(0x1000, 4, false), None);
    assert_eq!(
        planned.newest(0x2000, 4, false).map(|(newest, _)| newest),
        Some(Newest::Sent(0))
    );
    planned.untold();
    let whole = planned.newest(0x1000, 4, false).map(|(newest, _)| newest);
    assert_eq!(
        whole,
        Some(Newest::Open),
        "the whole stream, which tells it"
    );
}

#[test]
fn labels_and_lane_stores_belong_to_the_run_they_were_recorded_in() {
    let mut planned = Planned::default();
    planned.queue(0x5000, 4, Some(7));
    planned.sent_open();
    planned.stored(0x6000, 0x20);
    let newest = |at| planned.newest(at, 4, false).map(|(newest, _)| newest);
    assert_eq!(newest(0x5000), Some(Newest::Sent(0)));
    assert_eq!(newest(0x6000), Some(Newest::Open));
}
