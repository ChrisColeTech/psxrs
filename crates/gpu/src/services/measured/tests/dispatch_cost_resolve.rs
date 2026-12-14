use super::super::{Call, Part, Path, path, program, scope, tests::mode};
use super::{Lane, NAMES, Resolve, Step, sent};
use crate::constants::dispatch_cost::PROGRAM_PATHS;
use crate::constants::opcodes::DISPATCH_DIRECT;
use crate::services::measured::{Span, packet, spent, submit, take_measures};

#[test]
fn sent_is_exclusive_within_each_land_and_parent_includes_neither_child_twice() {
    let mut row = Resolve::default();
    row.charge(Step::Buffers, 40, 10, 20);
    row.sent_base = Some(0);
    row.charge(Step::Sent, 30, 20, 32);
    row.charge(Step::Land, 80, 20, 40);
    row.sent_base = Some(18);
    row.charge(Step::Sent, 7, 40, 40);
    row.charge(Step::Land, 8, 40, 40);
    row.finish(100);
    assert_eq!(row.steps[Step::Land as usize], (2, 43));
    assert_eq!(row.steps[Step::Sent as usize], (2, 25));
    assert_eq!((row.residual, row.invalid), (2, 0));
    let mut bad = Resolve {
        sent_base: Some(0),
        ..Resolve::default()
    };
    bad.charge(Step::Sent, 10, 0, 0);
    bad.charge(Step::Land, 9, 0, 0);
    bad.charge(Step::Inputs, 10, 0, 11);
    bad.finish(9);
    row.merge(&bad);
    assert_eq!((row.invalid, row.residual), (3, 2));
    let mut parent = Call::default();
    parent.charge(Part::Resolve, 5, 1, 7);
    assert_eq!((parent.row.invalid, parent.row.resolve.invalid), (1, 1));
}

fn field(line: &str, key: &str) -> u128 {
    line.split_whitespace()
        .filter_map(|word| word.split_once('='))
        .find(|(name, _)| *name == key)
        .unwrap()
        .1
        .parse()
        .unwrap()
}

fn lane(hash: u64, early: bool) -> Result<(), ()> {
    packet(DISPATCH_DIRECT, &[1; 3], || {
        program(hash);
        path(Path::Lane);
        let _resolve = scope(Part::Resolve);
        let mut lane = Lane::start();
        lane.next(Step::Stores);
        lane.next(Step::Buffers);
        lane.next(Step::Lengths);
        if early {
            return Err(());
        }
        lane.next(Step::Inputs);
        lane.next(Step::Ranges);
        lane.next(Step::Land);
        sent(|| {
            spent(Span::WaveSettles, || {
                assert!(Lane::start().0.is_none());
                sent(|| Ok::<_, ()>(())).unwrap();
            });
            let _send = scope(Part::Send);
            Ok(())
        })
    })
}

#[test]
fn nested_timer_and_part_exclusion_early_exit_overflow_and_reset() {
    let _mode = mode(true);
    assert!(Lane::start().0.is_none());
    for start in [0, PROGRAM_PATHS] {
        let _submit = submit();
        for index in start..start + PROGRAM_PATHS + 1 {
            let early = index == 0;
            assert_eq!(lane(index as u64, early).is_err(), early);
        }
    }
    let lines = take_measures();
    let rows: Vec<_> = lines
        .iter()
        .filter(|s| s.starts_with("dispatch-resolve v=1 "))
        .collect();
    let parents: Vec<_> = lines
        .iter()
        .filter(|s| s.starts_with("dispatch-cost ") && s.contains(" resolve_ns="))
        .collect();
    assert_eq!(rows.len(), PROGRAM_PATHS + 2);
    assert_eq!(rows.len(), parents.len());
    for (child, parent) in rows.iter().zip(parents) {
        let key = parent.split_once(" ok=").unwrap().0;
        assert!(child.contains(key.strip_prefix("dispatch-cost ").unwrap()));
        let timed: u128 = NAMES
            .iter()
            .map(|name| field(child, &format!("{name}_ns")))
            .sum();
        assert_eq!(
            timed + field(child, "residual_ns"),
            field(parent, "resolve_ns")
        );
        assert_eq!(field(child, "resolve_ns"), field(parent, "resolve_ns"));
        assert_eq!(field(child, "invalid"), 0);
        assert_eq!(
            field(child, "sent_calls"),
            field(child, "lane_inputs_calls")
        );
    }
    for word in rows[0].split_whitespace().skip(3) {
        let name = word.split_once('=').unwrap().0;
        let sum: u128 = rows[1..].iter().map(|s| field(s, name)).sum();
        assert_eq!(field(rows[0], name), sum, "{name}");
    }
    let n = PROGRAM_PATHS as u128;
    assert_eq!(field(rows[0], "known_dwords_calls"), 2 * n + 2);
    assert_eq!(field(rows[0], "sent_calls"), 2 * n + 1);
    assert_eq!(field(rows[1], "lane_inputs_calls"), 0);
    assert!(rows.last().unwrap().contains("program=overflow"));
    assert_eq!(field(rows.last().unwrap(), "sent_calls"), n + 2);
    let reset = take_measures();
    let mut rows = reset.iter().filter(|s| s.starts_with("dispatch-resolve "));
    assert_eq!(field(rows.next().unwrap(), "formats_calls"), 0);
    assert!(rows.next().is_none());
}
