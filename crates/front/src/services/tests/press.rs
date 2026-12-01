use std::time::Duration;

use input::Button;
use input::formats::scripted::Axis;

use crate::model::control::{Command, Pressed};
use crate::services::control::{followup, parse};

fn pressed(line: &str) -> (Pressed, Option<Duration>) {
    match parse(line).expect(line) {
        Command::Press { pressed, duration } => (pressed, duration),
        other => panic!("{other:?}"),
    }
}

#[test]
fn sticks_triggers_and_buttons_are_pressed_together_and_released_by_the_same_words() {
    let (held, duration) = pressed("press Cross+LUp+R0.5/-1+L2:0.5~0.25");
    assert_eq!(held.buttons, [Button::Cross]);
    let axes = [
        (Axis::LeftY, 0),
        (Axis::RightX, 192),
        (Axis::RightY, 255),
        (Axis::L2, 128),
    ];
    assert_eq!(held.axes, axes);
    assert_eq!(duration, Some(Duration::from_millis(250)));
    assert_eq!(
        held.text(true),
        "Cross+left stick y 0+right stick x 192+right stick y 255+L2 pull 128"
    );
    assert_eq!(
        held.text(false),
        "Cross+left stick y+right stick x+right stick y+L2 pull"
    );
    let command = parse("press Cross+LUp~40").expect("press");
    let (delay, release) = followup(&command).expect("a release");
    assert_eq!(delay, Duration::from_secs(30), "at most");
    let Command::Release(released) = release else {
        panic!("a release")
    };
    assert_eq!(released, pressed("press Cross+LUp").0);
    let held = parse("press LUp").expect("press");
    assert!(followup(&held).is_none(), "held until it is released");
    let Ok(Command::Release(released)) = parse("release lup + cross") else {
        panic!("a release")
    };
    assert_eq!(released, pressed("press Cross+LUp").0);
}

#[test]
fn bad_words_are_refused_by_name() {
    for (line, wanted) in [
        ("press Cross+L2:1.5", "bad stick or trigger value"),
        ("press L2/0", "bad stick or trigger value"),
        ("release R1/nan", "bad stick or trigger value"),
        ("press LUp+LDown", "given twice: left stick y"),
        ("press L1/0+LLeft", "given twice: left stick x"),
        ("press L2:0.5+ZL:1", "given twice: L2 pull"),
        ("press LStick", "unknown button: LStick"),
        ("press LUp~soon", "usage: press"),
        ("press LUp~nan", "usage: press"),
        ("press ", "usage: press"),
        ("press LUp+", "unknown button"),
        ("release", "usage: release"),
    ] {
        let error = parse(line).expect_err(line);
        assert!(error.contains(wanted), "{line}: {error}");
    }
}
