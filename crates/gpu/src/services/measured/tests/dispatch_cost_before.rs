use std::time::Duration;

use super::super::{Call, Part, Path, Row, path, program, scope, tests::mode, with};
use super::{Before, Probe, active};
use crate::constants::dispatch_cost::PROGRAM_PATHS;
use crate::constants::opcodes::DISPATCH_DIRECT;
use crate::services::measured::{Span, packet, spent, submit, take_measures};

#[test]
fn child_spans_phases_tracking_and_v1_parts_stay_out_of_both_levels() {
    let _mode = mode(true);
    let _submit = submit();
    let ns = Duration::from_nanos;
    let direct = with(|open| {
        open.totals.dispatch.as_mut().unwrap().active = Some(Call::default());
        let direct = open.enter(Some(Span::Dispatches));
        open.tracked(ns(3));
        direct
    })
    .unwrap();
    let start = active(|_, excluded| excluded).unwrap();
    let phase = with(|open| open.enter(None)).unwrap();
    assert!(Probe::start().0.is_none());
    with(|open| {
        open.tracked(ns(6));
        open.leave(phase, ns(20));
        let settle = open.enter(Some(Span::WaveSettles));
        open.leave(settle, ns(30));
        open.tracked(ns(5));
    });
    active(|call, excluded| {
        call.charge(Part::Record, 10, excluded, excluded);
    });
    active(|call, end| {
        assert_eq!((start, end), (3, 68));
        let row = &mut call.row.before;
        row.none = 1;
        row.sent = 1;
        row.completed = 1;
        row.unsent_ns = 4;
        row.send_ns = 6;
        row.device_ns = row.own(80, start, end);
        assert_eq!(call.classified, 10, "only Record billed to v1 so far");
        call.charge(Part::Before, 100, start, end);
        assert_eq!(call.classified, 45);
    });
    let mut row = with(|open| {
        open.leave(direct, ns(120));
        let group = open.totals.dispatch.as_mut().unwrap();
        group.active.take().unwrap().row
    })
    .unwrap();
    row.finish(&[1; 3], true);
    assert_eq!(row.own, 62);
    assert_eq!(row.settle_ns, 30);
    assert_eq!(row.parts[Part::Before as usize], 35);
    assert_eq!((row.before.device_ns, row.before.residual_ns), (15, 10));
    assert_eq!((row.invalid, row.before.invalid), (0, 0));
}

#[test]
fn invalid_subtraction_or_incomplete_accounting_cannot_hide_in_another_packet() {
    let mut bad = Before::default();
    assert_eq!(bad.own(10, 20, 31), 0);
    assert_eq!(bad.own(20, 10, 9), 0);
    assert_eq!(bad.invalid, 2);
    let mut call = Call::default();
    call.charge(Part::Before, 5, 0, 6);
    assert_eq!((call.row.invalid, call.row.before.invalid), (1, 1));
    let mut row = Row::default();
    row.parts[Part::Before as usize] = 10;
    row.own = 10;
    row.before.unsent_ns = 11;
    row.finish(&[1; 3], true);
    let mut other = Before::default();
    other.finish(20);
    other.merge(&row.before);
    assert_eq!((other.invalid, other.residual_ns), (1, 20));
    let mut missing = Before {
        some: 1,
        sent: 1,
        ..Before::default()
    };
    missing.finish(0);
    assert_eq!(missing.invalid, 1);
}

fn field(line: &str, name: &str) -> u128 {
    line.split_whitespace()
        .filter_map(|word| word.split_once('='))
        .find(|(key, _)| *key == name)
        .unwrap()
        .1
        .parse()
        .unwrap()
}

fn check(lines: &[String], calls: u128, spill: u128) {
    let original: Vec<_> = lines
        .iter()
        .filter(|s| s.starts_with("dispatch-cost ") && s.contains(" before_ns="))
        .collect();
    let rows: Vec<_> = lines
        .iter()
        .filter(|s| s.starts_with("dispatch-before v=1 "))
        .collect();
    assert_eq!(original.len(), rows.len());
    assert_eq!(field(rows[0], "calls"), calls);
    if calls == 0 {
        assert_eq!(rows.len(), 1);
    } else {
        assert_eq!(rows.len(), PROGRAM_PATHS + 2);
        let overflow = rows
            .iter()
            .find(|s| s.contains("program=overflow"))
            .unwrap();
        assert_eq!(field(overflow, "calls"), spill);
    }
    for (parent, child) in original.iter().zip(&rows) {
        let name = parent.split_once(" ok=").unwrap().0;
        assert!(child.contains(name.strip_prefix("dispatch-cost ").unwrap()));
        let total = field(child, "before_ns");
        assert_eq!(total, field(parent, "before_ns"));
        let sum: u128 = ["unsent_ns", "send_ns", "device_ns", "residual_ns"]
            .iter()
            .map(|k| field(child, k))
            .sum();
        assert_eq!(sum, total);
        assert_eq!(field(child, "invalid"), 0);
        assert_eq!(field(child, "stored_none"), field(child, "skipped"));
        assert_eq!(field(child, "stored_some"), field(child, "completed"));
    }
    for word in rows[0].split_whitespace().skip(3) {
        let key = word.split_once('=').unwrap().0;
        let sum: u128 = rows[1..].iter().map(|line| field(line, key)).sum();
        assert_eq!(sum, field(rows[0], key), "{key}");
    }
}

#[test]
fn same_done_keys_and_overflow_across_two_submits_then_reset() {
    let _mode = mode(true);
    assert!(Probe::start().0.is_none());
    let count = PROGRAM_PATHS + 2;
    for start in [0, count] {
        let _submit = submit();
        for hash in start..start + count {
            packet(DISPATCH_DIRECT, &[1; 3], || {
                program(hash as u64);
                path(Path::Lane);
                {
                    let _before = scope(Part::Before);
                    let mut probe = Probe::start();
                    probe.checked(false, false);
                }
                let _before = scope(Part::Before);
                let mut probe = Probe::start();
                probe.checked(true, true);
                probe.sent(true);
                spent(Span::WaveSettles, || assert!(Probe::start().0.is_none()));
                {
                    let _other = scope(Part::Send);
                }
                probe.device(true);
                Ok::<_, ()>(())
            })
            .unwrap();
        }
        if start == 0 {
            check(&take_measures(), 0, 0);
        }
    }
    check(&take_measures(), 4 * count as u128, 2 * (count + 2) as u128);
    check(&take_measures(), 0, 0);
}
