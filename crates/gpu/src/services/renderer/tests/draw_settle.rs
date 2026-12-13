use super::{Boundary, Error};

#[test]
fn off_and_draw_only_paths_never_ask_for_a_wait() {
    for flag in [None, Some("0"), Some("true"), Some("")] {
        let mut probe = Boundary::configured(flag);
        assert!(probe.is_none());
        Boundary::before(&mut probe, || panic!("probe off")).unwrap();
    }
    let mut probe = Boundary::configured(Some("1"));
    Boundary::before(&mut probe, || panic!("no compute")).unwrap();
}

#[test]
fn one_boundary_per_stretch_and_no_count_for_already_retired_work() {
    let mut probe = Boundary::configured(Some("1"));
    for _ in 0..68 {
        probe.as_mut().unwrap().dispatched();
    }
    let mut calls = 0;
    Boundary::before(&mut probe, || {
        calls += 1;
        Ok(true)
    })
    .unwrap();
    assert_eq!(calls, 1);
    Boundary::before(&mut probe, || panic!("duplicate wait")).unwrap();
    probe.as_mut().unwrap().dispatched();
    Boundary::before(&mut probe, || Ok(false)).unwrap();
    Boundary::before(&mut probe, || panic!("already retired")).unwrap();
    let probe = probe.unwrap();
    assert_eq!((probe.settled, probe.drained), (1, 1));
}

#[test]
fn failed_settlement_does_not_handoff_or_disarm() {
    let mut probe = Boundary::configured(Some("1"));
    probe.as_mut().unwrap().dispatched();
    let mut sent = 0;
    let result =
        Boundary::before(&mut probe, || Err(Error::Driver("lost".into()))).map(|()| sent += 1);
    assert_eq!(sent, 0);
    assert!(matches!(result, Err(Error::Driver(why)) if why == "lost"));
    let probe = probe.unwrap();
    assert!(probe.pending);
    assert_eq!(probe.settled, 0);
}

#[test]
fn matching_requires_repeats_and_both_modules_without_an_intervening_dispatch() {
    use super::{COUNTS, MODULES};
    let mut probe = Boundary::default();
    probe.advance(3, 1, || panic!("noncandidate hashed"));
    for count in [35136, 10092, 6219, 6921, 6990, 5286, 13809] {
        probe.advance(count, 1, || MODULES);
    }
    for count in COUNTS {
        probe.advance(count, 1, || [MODULES[0], 0]);
    }
    for count in COUNTS {
        if count == 6990 {
            probe.dispatched();
        }
        probe.advance(count, 1, || MODULES);
    }
    assert_eq!(probe.matched, 0);
    for count in COUNTS.into_iter().cycle().take(20) {
        probe.advance(count, 1, || MODULES);
    }
    assert_eq!(probe.matched, 2);
}
