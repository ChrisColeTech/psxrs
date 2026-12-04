#![allow(clippy::expect_used)]

//! The words for scripted sticks and triggers, the bytes they become, and how they are held over
//! a real pad's axes.

use input::formats::scripted::{Axis, BadAxis, ScriptedAxes, parse};
use input::formats::xinput;

fn values(word: &str) -> Vec<(Axis, u8)> {
    parse(word).expect("in range").expect("an axis word")
}

#[test]
fn a_direction_pushes_one_axis_all_the_way() {
    for (word, axis, value) in [
        ("LLeft", Axis::LeftX, 0),
        ("LRight", Axis::LeftX, 255),
        ("LUp", Axis::LeftY, 0),
        ("ldown", Axis::LeftY, 255),
        ("RLEFT", Axis::RightX, 0),
        ("RRight", Axis::RightX, 255),
        ("RUp", Axis::RightY, 0),
        ("RDown", Axis::RightY, 255),
    ] {
        assert_eq!(values(word), [(axis, value)], "{word}");
    }
}

#[test]
fn a_stick_part_way_has_the_byte_a_real_pad_gives_there() {
    for (word, x, y) in [
        ("L0/0", 128, 128),
        ("L-0/-0", 128, 128),
        ("L1/1", 255, 0),
        ("L-1/-1", 0, 255),
        ("L0.5/-0.5", 192, 192),
        ("L-0.5/0.5", 64, 64),
        ("L0.01/-0.01", 129, 129),
        ("L-0.01/0.01", 126, 126),
    ] {
        let wanted = [(Axis::LeftX, x), (Axis::LeftY, y)];
        assert_eq!(values(word), wanted, "{word}");
    }
    assert_eq!(values("R1/0"), [(Axis::RightX, 255), (Axis::RightY, 128)]);
    // A real pad's byte there, except that a real stick has nxrs's dead zone and the pipe,
    // which is exact, has none.
    for step in -100..=100i32 {
        let part = step as f32 / 100.0;
        let value = (part * 32_767.0).round() as i16;
        let real = xinput::axes(&xinput::Gamepad {
            left_x: value,
            left_y: value,
            ..Default::default()
        });
        let byte = |value: i32| ((value + 32_768) >> 8) as u8;
        let (x, y) = (byte(value.into()), byte(-i32::from(value)));
        let word = format!("L{part}/{part}");
        assert_eq!(
            values(&word),
            [(Axis::LeftX, x), (Axis::LeftY, y)],
            "{word}"
        );
        let outside = value.unsigned_abs() >= 7_000;
        let read = if outside { (x, y) } else { (128, 128) };
        assert_eq!(real.left, read, "{word}");
    }
}

#[test]
fn a_trigger_is_pulled_part_way_and_never_by_nothing() {
    for (word, axis, value) in [
        ("L2:1", Axis::L2, 255),
        ("r2:0.5", Axis::R2, 128),
        ("ZL:0.25", Axis::L2, 64),
        ("ZR:0.004", Axis::R2, 1),
    ] {
        assert_eq!(values(word), [(axis, value)], "{word}");
    }
}

#[test]
fn bad_numbers_are_refused_and_other_words_are_left_alone() {
    for word in [
        "L2:0", "L2:0.001", "L2:1.01", "R2:-0.5", "L2:", "L2:nan", "R2:inf", "L1.01/0", "L0/-1.01",
        "R/", "R0/", "L/0", "Lx/y", "Rnan/0", "L0/inf", "L0/0/0",
    ] {
        assert_eq!(parse(word), Err(BadAxis), "{word}");
    }
    for word in [
        "L", "R", "L1", "L2", "R2", "L3", "R3", "Left", "Right", "Up", "Down", "Cross", "A:1",
        "L1:1", "", "LStick", "1/1",
    ] {
        assert_eq!(parse(word), Ok(None), "{word}");
    }
}

#[test]
fn held_axes_replace_a_real_pads_until_they_are_released() {
    let real = input::Axes {
        left: (10, 20),
        right: (30, 40),
        l2: 50,
        r2: 60,
    };
    let mut scripted = ScriptedAxes::default();
    assert_eq!(scripted.over(real), real, "nothing held changes nothing");
    scripted.hold(&values("L1/0.5"));
    scripted.hold(&values("R2:0.5"));
    let mut wanted = real;
    (wanted.left, wanted.r2) = ((255, 64), 128);
    assert_eq!(scripted.over(real), wanted);
    scripted.hold(&values("LDown"));
    wanted.left.1 = 255;
    assert_eq!(scripted.over(real), wanted, "the newest value of an axis");
    scripted.release(&values("LUp"));
    wanted.left.1 = 20;
    assert_eq!(scripted.over(real), wanted, "by axis, not by value");
    scripted.release(&values("L0/0"));
    scripted.release(&values("R2:1"));
    assert_eq!(scripted, ScriptedAxes::default());
}
