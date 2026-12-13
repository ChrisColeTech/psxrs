use super::*;
use crate::constants::opcodes::{DISPATCH_DIRECT, RELEASE_MEMORY, WAIT_REGISTER_OR_MEMORY};
use crate::model::Error;
use crate::services::executor::DeviceWrites;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn raw_unused_bits_and_wait_class_survive_aggregation() {
    let body = [0x62f, 0x2300_0000, 4, 8, 99, 0xdead_beef];
    for waits in [0, 1] {
        begin(body[1], 4, 4, "empty");
        coverage(0xc005_4982, &body, "readonly");
        measured(504, ("ReleaseMem", "write", "any"), waits, Duration::ZERO);
        TRACE.with_borrow_mut(|trace| {
            let r = trace.current.take().unwrap();
            assert_eq!(
                r.class.controls,
                "c0054982/0000062f/23000000/00000008/deadbeef"
            );
            assert_eq!(r.class.rights, "readonly");
            trace.buckets.add(r);
        });
    }
    TRACE.with_borrow_mut(|trace| {
        let line = trace.buckets.line();
        assert!(line.contains("readonly 0 "));
        assert!(line.contains("readonly 1 "));
    });
}

#[test]
fn exact_width_import_and_queue_overlap_belong_to_the_initiating_release() {
    let at = 0x1_0000_0004;
    begin(2 << 29 | 3 << 24, at, 8, "apart");
    locate(|address, bytes| {
        assert_eq!((address, bytes), (at, 8));
        Some(4)
    });
    let mut writes = Writes::default();
    writes.queue(at + 4, 4, Some(9));
    hazard(at, 8, true, &writes);
    cleared(writes);
    measured(
        744,
        ("ReleaseMem", "host write", "queued"),
        5,
        Duration::from_millis(3),
    );
    packet(None);
    packet(Some(DISPATCH_DIRECT));
    packet(None);
    packet(Some(RELEASE_MEMORY));
    begin(1 << 29, at + 4, 4, "empty");
    locate(|_, _| None);
    TRACE.with_borrow_mut(|trace| {
        let prior = trace.previous.take().unwrap();
        let c = prior.class;
        assert_eq!((c.select, c.interrupt, c.residue, c.bytes), (2, 3, 4, 8));
        assert!(c.queued && c.follows);
        assert_eq!((c.import, c.deferred), ("mapped", "apart"));
        assert_eq!((prior.ms, prior.calls, prior.waits), (744, 1, 5));
        assert_eq!(prior.waited, Duration::from_millis(3));
        assert_eq!(prior.next.work, 1);
        let current = trace.current.take().unwrap();
        assert_eq!(current.class.import, "missing");
        assert_eq!(current.waits, 0);
    });
}

#[test]
fn zero_length_and_overflow_do_not_probe_and_misaligned_offsets_are_distinct() {
    for (address, length) in [(0, 0), (u64::MAX, 4)] {
        begin(0, address, length, "empty");
        locate(|_, _| panic!("not a valid range"));
    }
    begin(1 << 29, 4, 4, "empty");
    locate(|_, _| Some(2));
    TRACE.with_borrow_mut(|trace| {
        assert_eq!(trace.current.take().unwrap().class.import, "unaligned");
    });
}

#[test]
fn met_target_wait_is_not_a_flush_and_later_overlap_still_counts() {
    let mut r = Release::new(2 << 29, 0x1_0000_1000, 8, "empty");
    r.next.packet(WAIT_REGISTER_OR_MEMORY);
    r.waited(&[16, 0x1007, 1, 0, 0], true);
    r.next.packet(DISPATCH_DIRECT);
    r.host(0x1_0000_1008, 4, false);
    assert_eq!(r.next.path.fields()[4], "");
    r.host(0x1_0000_1007, 1, false);
    let fields = r.next.path.fields();
    assert_eq!(
        &fields[2..6],
        ["target-met", "target-met", "DispatchDirect", "target"]
    );
    let mut other = Release::new(1 << 29, 0x1000, 4, "apart");
    other.next.packet(WAIT_REGISTER_OR_MEMORY);
    other.waited(&[0, 0x1000, 0, 0, 0], false);
    assert_eq!(other.next.path.fields()[5], "other-flush");
}

#[derive(Default)]
struct Refuse(AtomicUsize);

impl DeviceWrites for Refuse {
    fn before_host(&self, _: u64, _: u64, _: bool) -> Result<(), Error> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Err(Error::Driver("original".into()))
    }
}

#[test]
fn shadow_hazards_only_observe_and_first_block_wins() {
    let mut writes = Writes::default();
    writes.read(None);
    begin(1 << 29, 4, 4, "empty");
    cleared(writes);
    packet(None);
    packet(Some(DISPATCH_DIRECT));
    let probe = Arc::new(Refuse::default());
    let device = observed(probe.clone());
    for write in [false, true] {
        let result = device.before_host(32, 4, write);
        assert!(matches!(result, Err(Error::Driver(text)) if text == "original"));
    }
    assert_eq!(probe.0.load(Ordering::Relaxed), 2);
    full("later");
    TRACE.with_borrow_mut(|trace| {
        let r = trace.previous.take().unwrap();
        assert_eq!(r.next.path.fields()[5], "a run may read any memory");
        assert_eq!(r.next.path.fields()[2], "");
    });
}
