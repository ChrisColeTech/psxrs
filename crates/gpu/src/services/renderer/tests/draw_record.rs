use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{Chosen, setting, turn};

fn text(value: &str) -> Option<String> {
    Some(value.to_owned())
}

#[test]
fn a_folder_and_a_hash_record_the_programs_first_draw() {
    let chosen = setting(text("records"), text("dd80372e"), None);
    let expected = Chosen {
        folder: PathBuf::from("records"),
        pixel: 0xdd80_372e,
        every: None,
        draws: 1,
    };
    assert_eq!(chosen, Some(expected));
}

#[test]
fn a_period_in_seconds_and_a_count_of_draws_are_taken() {
    let chosen = setting(text("out"), text(" ab "), text("12.5:2")).expect("chosen");
    assert_eq!(chosen.pixel, 0xab);
    assert_eq!(chosen.every, Some(Duration::from_millis(12_500)));
    assert_eq!(chosen.draws, 2);
    let once = setting(text("out"), text("ab"), text("0:3")).expect("chosen");
    assert_eq!((once.every, once.draws), (None, 3));
}

#[test]
fn nothing_is_recorded_without_both_or_with_a_setting_that_does_not_read() {
    assert_eq!(setting(None, text("ab"), None), None);
    assert_eq!(setting(text("out"), None, None), None);
    assert_eq!(setting(text("out"), text("not hex"), None), None);
    assert_eq!(setting(text("out"), text("ab"), text("312")), None);
    assert_eq!(setting(text("out"), text("ab"), text("-1:2")), None);
}

#[test]
fn a_group_is_consecutive_draws_and_the_next_begins_a_period_later() {
    let chosen = setting(text("out"), text("ab"), text("10:2")).expect("chosen");
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut taken = (None, 0);
    let turns: Vec<Option<u32>> = [0, 0, 1, 9, 10, 10, 11, 25]
        .iter()
        .map(|seconds| turn(&mut taken, &chosen, at(*seconds)))
        .collect();
    let expected = [
        Some(0),
        Some(1),
        None,
        None,
        Some(0),
        Some(1),
        None,
        Some(0),
    ];
    assert_eq!(turns, expected);
}

#[test]
fn without_a_period_one_group_is_recorded() {
    let chosen = setting(text("out"), text("ab"), text("0:2")).expect("chosen");
    let start = Instant::now();
    let mut taken = (None, 0);
    let later = start + Duration::from_secs(3600);
    let turns = [start, start, start, later].map(|now| turn(&mut taken, &chosen, now));
    assert_eq!(turns, [Some(0), Some(1), None, None]);
}
