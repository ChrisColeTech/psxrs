#![allow(clippy::expect_used)]
//! CPU-only checks of the actual probe scheduler and callback protocol.
use super::{Measure, Part, Selection, take};
use std::sync::Arc;
use std::time::Instant;

// The observed 2+14 shape, in actual stage order. Numbers are stable output part tags.
fn walk(probe: &mut impl Measure, mut visit: impl FnMut(u8)) {
    let mut step = |part: Part| probe.measure(part, || visit(part as u8 + 1));
    step(Part::Guest);
    step(Part::Guest);
    step(Part::Update);
    for _ in 0..5 {
        step(Part::Guest);
    }
    for _ in 0..5 {
        step(Part::Image);
        step(Part::View);
        step(Part::TextureOwners);
    }
    for _ in 0..3 {
        step(Part::Sampler);
        step(Part::SamplerOwner);
    }
    step(Part::Update);
}

#[test]
fn every_ticket_matches_one_occurrence_or_empty_control_without_changing_work() {
    let mut reference = Vec::new();
    walk(&mut (), |tag| reference.push(tag));
    let origin = Instant::now();
    let mut plan = Selection::new(17);
    let mut coverage = [0; 8];
    for ticket in 0..=255 {
        plan.choose(origin, ticket);
        let Some(mut probe) = take() else {
            assert!(ticket >= 32 && plan.row().is_none());
            continue;
        };
        let mut actual = Vec::new();
        let mut times = Vec::new();
        walk(&mut probe, |tag| {
            times.push(origin.elapsed().as_nanos() as u64);
            actual.push(tag);
        });
        assert_eq!(actual, reference);
        assert!(take().is_none());
        let row = plan.row().expect("selected");
        assert!(plan.row().is_none());
        assert_eq!(&row[..3], &[0, 17, ticket.into()]);
        assert_eq!(&row[5..7], &[1, 256]);
        assert_eq!(row[9], 1);
        let tag = row[3] as usize;
        let ordinal = row[4] as usize;
        assert!(row[7] <= row[8]);
        if tag == 0 {
            assert!(ticket >= 30);
            let before = if ticket == 30 { 8 } else { 2 };
            assert!(row[8] <= times[before]);
        } else {
            assert_eq!(ordinal, coverage[tag]);
            let index = actual
                .iter()
                .enumerate()
                .filter(|(_, part)| **part as usize == tag)
                .nth(ordinal)
                .expect("operation")
                .0;
            assert!((row[7]..=row[8]).contains(&times[index]));
        }
        coverage[tag] += 1;
    }
    assert_eq!(coverage, [2, 5, 5, 5, 3, 3, 2, 7]);
}

#[test]
fn failure_nested_missing_and_abandoned_jobs_do_not_reuse_a_bracket() {
    let mut plan = Selection::new(92);
    let origin = Instant::now();
    plan.choose(origin, 0);
    let mut probe = take().expect("armed");
    let owner = Arc::new(3);
    let answer: Result<(), u8> = probe.measure(Part::Image, || {
        assert!(take().is_none());
        assert_eq!(Arc::strong_count(&owner), 1);
        assert_eq!(Arc::weak_count(&owner), 0);
        Err(*owner)
    });
    assert_eq!(answer, Err(3));
    plan.clear(); // No D on error.
    assert!(plan.row().is_none() && take().is_none());
    plan.choose(origin, 1);
    take().expect("second image").measure(Part::Image, || ());
    assert_eq!(plan.row().expect("missing")[9], 0);
    plan.choose(origin, 31);
    plan.clear(); // No stage entered.
    assert!(take().is_none());
}

#[test]
fn serial_selection_replays_independently_of_all_previous_outcomes() {
    let origin = Instant::now();
    let trace = |skip: bool| {
        let mut plan = Selection::new(123456);
        let mut selected = Vec::new();
        for _ in 0..4096 {
            plan.arm(origin);
            if let Some(ticket) = plan.ticket {
                selected.push((plan.serial, ticket));
            }
            if !skip && let Some(mut probe) = take() {
                walk(&mut probe, |_| {});
                assert_eq!(plan.row().expect("measurement")[9], 1);
            }
            plan.clear();
        }
        selected
    };
    let observed = trace(false);
    assert_eq!(observed, trace(true));
    assert!((400..630).contains(&observed.len()));
}

// Compare identical stand-in work with static no-op, actual off gate and sparse dispatch.
// The last case includes selection/collection, not diagnostic row copying or the driver.
#[cfg(not(debug_assertions))]
#[test]
fn recorder_sparse_callback_control() {
    use std::hint::black_box;
    let origin = Instant::now();
    let mut selection = Selection::new(713);
    let mut costs = [Vec::new(), Vec::new(), Vec::new()];
    let mut selected = 0;
    for round in 0..21 {
        for index in 0..3 {
            let arm = (round + index) % 3;
            let start = Instant::now();
            for _ in 0..8192 {
                let stages = black_box([None, None]);
                let sample = match arm {
                    0 => None,
                    1 => super::probe(stages),
                    _ => {
                        selection.arm(origin);
                        take()
                    }
                };
                let visit = |tag| {
                    black_box(tag);
                };
                if let Some(mut probe) = sample {
                    walk(&mut probe, visit);
                    let fields = selection.row().expect("selected");
                    assert_eq!(fields[9], 1);
                    black_box(fields);
                    selected += 1;
                } else {
                    walk(&mut (), visit);
                }
            }
            let elapsed = start.elapsed().as_nanos() as f64 / 8192.0;
            if round >= 3 {
                costs[arm].push(elapsed);
            }
        }
    }
    eprintln!("sampled {selected}/{}", 8192 * 21);
    for (name, mut values) in ["static", "off", "sparse"].into_iter().zip(costs) {
        values.sort_by(f64::total_cmp);
        eprintln!(
            "{name} ns/draw min/median/max {}/{}/{}",
            values[0], values[9], values[17]
        );
    }
}
