#![allow(clippy::expect_used)]

use super::super::sources::Kind;
use super::*;
use os::{GuestAccess, RegistryError};
use std::cell::{Cell, RefCell};

thread_local! {
    static DROPS: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

pub(super) fn fallback(trace: &Trace) {
    DROPS.with_borrow_mut(|capture| {
        if let Some(out) = capture {
            trace.write_to(out, Trace::finish_time()).expect("drop log");
        }
    });
}

fn dropped() -> String {
    let bytes = DROPS.take().expect("capture enabled");
    String::from_utf8(bytes).expect("drop text")
}

struct Zero;

impl GuestAccess for Zero {
    fn read(&self, _: u64, into: &mut [u8]) -> Result<(), RegistryError> {
        into.fill(0);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("reading a shader")
    }
}

type Owner = (Modules, Codes);

fn maps_of(pair: &mut Owner) -> [Slot<'_>; 3] {
    slots(&mut pair.0, &mut pair.1)
}

fn fixture(setting: Option<&str>) -> (SourceClose, Mutex<Owner>) {
    let mut pair = (Modules::new(true), Codes::default());
    let kinds = [Kind::Draw, Kind::Fetch, Kind::Compute];
    for (slot, kind) in maps_of(&mut pair).into_iter().zip(kinds) {
        *slot = Trace::selected(kind, setting);
    }
    DROPS.set(Some(Vec::new()));
    (SourceClose::attach(maps_of(&mut pair)), Mutex::new(pair))
}

fn close(gate: &SourceClose, owner: &Mutex<Owner>) -> String {
    let mut out = Vec::new();
    if let Some(report) = gate.collect(owner, maps_of, |_| {}) {
        report.emit(&mut out);
    }
    String::from_utf8(out).expect("report text")
}

#[test]
fn retained_renderer_reports_real_maps_before_drop_and_only_once() {
    let (gate, owner) = fixture(Some("1"));
    {
        let mut held = owner.lock().expect("owner");
        assert!(held.0.program(1, &Zero).is_err());
        assert!(held.1.program(2, &Zero).is_err());
    }
    let calls = Cell::new(0);
    let kept = |_: &Owner| calls.set(calls.get() + 1);
    let report = gate.collect(&owner, maps_of, kept).expect("close");
    let mut held = owner.try_lock().expect("unlocked before output");
    assert!(maps_of(&mut held).iter().all(|slot| slot.is_none()));
    let mut out = Vec::new();
    report.emit(&mut out);
    let text = String::from_utf8(out).expect("text");
    assert_eq!(text.matches("source-miss begin").count(), 3);
    assert_eq!(text.matches("source-miss end").count(), 3);
    assert_eq!(text.matches("make_failed=1 bytes=8").count(), 2);
    assert_eq!(text.matches("rows=0 dropped=0").count(), 1);
    for kind in ["Draw", "Fetch", "Compute"] {
        assert_eq!(text.matches(&format!("kind={kind} ")).count(), 1);
    }
    drop(held);
    assert!(gate.collect(&owner, maps_of, kept).is_none());
    assert_eq!(calls.get(), 2, "ordinary stats still run on each close");
    drop(owner);
    assert!(dropped().is_empty());
}

#[test]
fn empty_maps_have_coverage_with_close_or_drop_alone() {
    for explicit in [false, true] {
        let (gate, owner) = fixture(Some("1"));
        let mut text = String::new();
        if explicit {
            text = close(&gate, &owner);
            assert_eq!(text.matches("source-miss begin").count(), 3);
        }
        drop(gate);
        drop(owner);
        text.push_str(&dropped());
        assert_eq!(text.matches("rows=0 dropped=0").count(), 3);
        assert_eq!(text.lines().count(), 6);
    }
}

#[test]
fn busy_or_poisoned_is_terminal_and_only_reported_when_enabled() {
    for setting in [None, Some("1")] {
        for reason in ["busy", "poisoned"] {
            let (gate, owner) = fixture(setting);
            let text = if reason == "busy" {
                let _held = owner.lock().expect("hold through close");
                close(&gate, &owner)
            } else {
                std::thread::scope(|scope| {
                    let poison = scope.spawn(|| {
                        let _held = owner.lock().expect("owner");
                        panic!("poison fixture");
                    });
                    assert!(poison.join().is_err());
                });
                close(&gate, &owner)
            };
            if setting.is_some() {
                assert_eq!(text, format!("source-miss incomplete reason={reason}\n"));
            } else {
                assert!(text.is_empty());
            }
            assert!(close(&gate, &owner).is_empty());
            drop(owner);
            assert!(dropped().is_empty());
        }
    }
}

#[test]
fn busy_then_drop_cannot_publish_a_late_success() {
    let (gate, owner) = fixture(Some("1"));
    let held = owner.lock().expect("busy");
    assert_eq!(close(&gate, &owner), "source-miss incomplete reason=busy\n");
    drop(held);
    drop(gate);
    drop(owner);
    assert!(dropped().is_empty());
}

#[test]
fn partial_configuration_never_publishes_partial_coverage() {
    let (gate, owner) = fixture(Some("1"));
    let missing = owner.lock().expect("owner").1.source_trace().take();
    assert_eq!(
        close(&gate, &owner),
        "source-miss incomplete reason=missing-map\n"
    );
    drop(missing);
    drop(owner);
    assert!(dropped().is_empty());
}

#[test]
fn disabled_normal_close_only_reports_kept_statistics() {
    let (gate, owner) = fixture(None);
    let called = Cell::new(false);
    let report = gate.collect(&owner, maps_of, |_| called.set(true));
    assert!(called.get());
    assert!(report.is_none());
    drop(owner);
    assert!(dropped().is_empty());
}

#[test]
fn failed_output_is_not_retried_at_close_or_drop() {
    let (gate, owner) = fixture(Some("1"));
    let report = gate.collect(&owner, maps_of, |_| {}).expect("close");
    let mut short = [0; 10];
    report.emit(&mut short.as_mut_slice());
    assert_eq!(&short, b"source-mis");
    assert!(close(&gate, &owner).is_empty());
    drop(owner);
    assert!(dropped().is_empty());
}
