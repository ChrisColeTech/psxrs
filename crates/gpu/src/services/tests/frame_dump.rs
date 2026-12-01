#![allow(clippy::expect_used)]

//! Which flips a frame dump writes.

use super::Flips;

fn written(setting: Option<&str>) -> Vec<u64> {
    let flips = Flips::new(setting).expect("a setting");
    (0..10_000).filter(|flip| flips.has(*flip)).collect()
}

#[test]
fn without_a_setting_the_first_eight_flips_are_written() {
    assert_eq!(written(None), (0..8).collect::<Vec<_>>());
}

#[test]
fn a_setting_names_the_first_flip_and_how_far_apart_they_are() {
    let spaced: Vec<u64> = (0..60).map(|number| 33 + number * 30).collect();
    assert_eq!(written(Some("33:30")), spaced);
    assert_eq!(written(Some("5:1")), (5..65).collect::<Vec<_>>());
    assert_eq!(written(Some("0:1")), (0..60).collect::<Vec<_>>());
}

#[test]
fn a_setting_that_cannot_be_read_is_an_error_with_its_text() {
    for setting in ["", "33", "33:0", ":30", "33:", "-1:30", "33:30:1", "a:b"] {
        let error = Flips::new(Some(setting)).expect_err(setting);
        let error = error.to_string();
        for part in ["PSXRS_X6_FRAME_DUMP_FLIPS", &format!("{setting:?}")] {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
}
