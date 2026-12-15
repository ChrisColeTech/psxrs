use super::rows::Program;
use super::*;
use crate::constants::dispatch_cost::PROGRAM_PATHS;
use crate::services::measured::{self, done, spent, submit, take_measures};

/// Keep the test switch within the same lock as the legacy measurement fixtures.
pub(crate) fn mode(value: bool) -> impl Drop {
    struct Mode {
        _alone: std::sync::MutexGuard<'static, ()>,
    }
    impl Drop for Mode {
        fn drop(&mut self) {
            configure();
        }
    }
    let mode = Mode {
        _alone: measured::measuring_alone(),
    };
    ENABLED.store(value, Ordering::Relaxed);
    mode
}

fn dispatch(
    body: &[u32],
    work: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    measured::packet(DISPATCH_DIRECT, body, work)
}

fn line<'a>(lines: &'a [String], prefix: &str) -> &'a str {
    lines.iter().find(|s| s.starts_with(prefix)).unwrap()
}

#[test]
fn unfinished_submits_are_not_split_by_a_take() {
    let _mode = mode(true);
    let _submit = submit();
    dispatch(&[0, 1, 2], || {
        program(0);
        path(Path::Lane);
        again();
        lane_record(2, 3);
        lane_record(4, 5);
        let lines = take_measures();
        assert!(line(&lines, "dispatch-cost v=").contains("submits=0"));
        assert!(!lines.iter().any(|s| s.contains("path=Lane")));
        Ok(())
    })
    .unwrap();
    assert_eq!(dispatch(&[], || Err("short")), Err("short"));
    drop(_submit);
    let lines = take_measures();
    let header = line(&lines, "dispatch-cost v=");
    assert!(header.contains("submits=1 legacy_draws=0 legacy_dispatches=2"));
    let lane = line(&lines, "dispatch-cost path=Lane program=0000000000000000");
    assert!(lane.contains("ok=1 error=0 zero_dims=1 short=0 again=1 lane_records=2"));
    assert!(lane.contains("direct_bindings=6 copied_or_kept=8"));
    let unknown = line(&lines, "dispatch-cost path=Unknown program=missing");
    assert!(unknown.contains("ok=0 error=1 zero_dims=0 short=1"));
    let next = take_measures();
    assert!(line(&next, "dispatch-cost total").contains("ok=0 error=0"));
    assert!(!next.iter().any(|s| s.starts_with("dispatch-cost path=")));
}

#[test]
fn outside_open_does_not_become_a_finished_submit() {
    let _mode = mode(true);
    take_measures();
    dispatch(&[1; 3], || {
        let _setup = scope(Part::Setup);
        program(42);
        Ok(())
    })
    .unwrap();
    let lines = take_measures();
    let direct = line(&lines, "dispatch-cost opcode=DISPATCH_DIRECT");
    assert!(direct.contains("ok_including_skip=0 zero_skip=0 error=0"));
    // Other executor fixtures may also return packets without a measured submit.
    assert!(!direct.ends_with("outside_open_unclassified_swap=0"));
    assert!(line(&lines, "dispatch-cost v=").contains("submits=0"));
}

#[test]
fn nested_packets_restore_parent_and_bill_only_legacy_own_time() {
    let _mode = mode(true);
    measured::start_measuring(false);
    ENABLED.store(true, Ordering::Relaxed);
    let submission = submit();
    let result = dispatch(&[1; 3], || {
        program(1);
        path(Path::Lane);
        let _setup = scope(Part::Setup);
        let _resolve = scope(Part::Resolve);
        spent(Span::WaveSettles, || {
            let _ignored = scope(Part::Record);
        });
        let phase = measured::enter_phase();
        measured::leave_phase(phase, Duration::ZERO);
        dispatch(&[2; 3], || {
            program(2);
            path(Path::Checked);
            let _checked = scope(Part::CheckedRun);
            Ok(())
        })?;
        path(Path::Wave);
        Err("device")
    });
    assert_eq!(result, Err("device"));
    spent(Span::WaveSettles, || ());
    drop(submission);
    measured::start_measuring(true);
    let totals = std::mem::take(&mut done().0);
    let group = totals.dispatch.as_ref().unwrap();
    assert_eq!(group.rows.len(), 2);
    let find = |path, hash| {
        &group.rows[&Key {
            path,
            program: Program::Hash(hash),
        }]
    };
    let a = find(Path::Wave, 1);
    let b = find(Path::Checked, 2);
    assert_eq!((a.error, b.ok, a.settles, b.settles), (1, 1, 1, 0));
    assert_eq!(a.parts[Part::Record as usize], 0);
    let (count, ns) = totals.spans[Span::Dispatches as usize];
    assert_eq!((count, ns.as_nanos()), (2, a.own + b.own));
    assert_eq!(totals.spans[Span::WaveSettles as usize].0, 2);
    for row in [a, b] {
        assert_eq!(row.invalid, 0);
        assert!(row.parts.iter().sum::<u128>() <= row.own);
    }
}

#[test]
fn exclusive_scopes_remove_nested_timers_tracking_and_inner_parts() {
    let _mode = mode(true);
    let mut open = measured::Open::new(Default::default(), 0);
    open.totals.dispatch.as_mut().unwrap().active = Some(Call::default());
    let direct = open.enter(Some(Span::Dispatches));
    let ns = Duration::from_nanos;
    let phase = open.enter(None);
    open.tracked(ns(5));
    open.leave(phase, ns(25));
    let settle = open.enter(Some(Span::WaveSettles));
    open.leave(settle, ns(40));
    open.tracked(ns(10));
    let excluded = open.inside.as_nanos();
    let group = open.totals.dispatch.as_mut().unwrap();
    let call = group.active.as_mut().unwrap();
    call.charge(Part::Resolve, 100, 0, excluded);
    call.charge(Part::Setup, 120, 0, excluded + call.classified);
    open.leave(direct, ns(150));
    let (totals, _) = open.close(ns(150));
    let call = totals.dispatch.unwrap().active.unwrap();
    assert_eq!(call.row.parts[Part::Resolve as usize], 25);
    assert_eq!(call.row.parts[Part::Setup as usize], 20);
    assert_eq!(call.row.own - call.classified, 30);
    assert_eq!((call.row.settles, call.row.settle_ns), (1, 40));
    assert_eq!((totals.phases, totals.cost), (ns(20), ns(15)));
    assert_eq!(call.row.own + 20 + 15 + 40, 150);
    let mut bad = Call::default();
    bad.charge(Part::Setup, 9, 0, 10);
    assert_eq!((bad.classified, bad.row.invalid), (0, 1));
}

#[test]
fn bounded_keys_preserve_costs_on_both_sides_of_merge() {
    let row = Row {
        ok: 1,
        own: 77,
        ..Row::default()
    };
    let mut all = Group::default();
    for start in [0, PROGRAM_PATHS] {
        let mut group = Group::default();
        for hash in start..start + PROGRAM_PATHS + 3 {
            let key = Key {
                program: Program::Hash(hash as u64),
                path: Path::Lane,
            };
            group.add(key, &row);
        }
        assert_eq!(group.rows.len(), PROGRAM_PATHS + 1);
        all.merge(&group);
    }
    assert_eq!(all.rows.len(), PROGRAM_PATHS + 1);
    let spill = &all.rows[&Key {
        program: Program::Overflow,
        path: Path::Lane,
    }];
    assert_eq!(spill.ok, PROGRAM_PATHS as u64 + 6);
    assert_eq!(spill.own, u128::from(spill.ok) * 77);
}
