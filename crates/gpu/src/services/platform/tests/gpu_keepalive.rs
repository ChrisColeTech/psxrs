use super::{Controller, activity};

#[test]
fn activity_is_the_powered_share_and_the_mean_powered_state() {
    let (active, state) = activity(&[25, 0, 0, 75]).expect("a reading");
    assert_eq!(active, 75.0);
    assert_eq!(state, 3.0);
    assert_eq!(activity(&[0, 0]), None);
}

#[test]
fn a_gpu_short_of_full_for_two_seconds_is_filled() {
    let mut control = Controller::default();
    for _ in 0..3 {
        assert_eq!(control.tick(90.0, 12.0, false), None);
    }
    assert_eq!(control.tick(90.0, 12.0, false), Some(true));
    assert_eq!(control.tick(100.0, 13.0, false), None, "filling stays on");
}

#[test]
fn a_full_gpu_at_speed_or_an_idle_one_is_left_alone() {
    let mut control = Controller::default();
    for _ in 0..10 {
        assert_eq!(control.tick(100.0, 13.0, false), None, "full and fast");
        assert_eq!(control.tick(20.0, 2.0, false), None, "mostly off");
    }
}

#[test]
fn a_full_but_slow_gpu_is_filled_unless_a_cap_slows_it() {
    let mut uncapped = Controller::default();
    let mut capped = Controller::default();
    let (mut started, mut capped_started) = (false, false);
    for _ in 0..4 {
        started |= uncapped.tick(100.0, 7.4, false) == Some(true);
        capped_started |= capped.tick(100.0, 7.4, true) == Some(true);
    }
    assert!(started, "the pier: full at state 7.4 of 15");
    assert!(!capped_started, "a frame cap slows it on purpose");
}

#[test]
fn every_ten_seconds_it_stops_for_two_samples_and_looks_again() {
    let mut control = Controller::default();
    let ticks: Vec<_> = (0..30).map(|_| control.tick(90.0, 12.0, false)).collect();
    let starts = ticks.iter().filter(|it| **it == Some(true)).count();
    let stops = ticks.iter().filter(|it| **it == Some(false)).count();
    assert_eq!((starts, stops), (2, 1), "{ticks:?}");
    let mut alone = Controller::default();
    for _ in 0..4 {
        alone.tick(90.0, 12.0, false);
    }
    for _ in 0..20 {
        alone.tick(90.0, 12.0, false);
    }
    // The title alone keeps the GPU full and fast: no new start after the look.
    let after: Vec<_> = (0..4).map(|_| alone.tick(100.0, 13.0, false)).collect();
    assert!(!after.contains(&Some(true)), "{after:?}");
}
