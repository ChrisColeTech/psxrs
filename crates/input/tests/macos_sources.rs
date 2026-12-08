//! One test per macOS source: a scripted DualShock report through the sony parsers (the IOHID
//! raw-report path reuses those parsers unchanged), a GameController state mapping, and the
//! Apple-keyboard -> pad mapping.

use input::Button;
use input::formats::{gamecontroller, keyboard, sony, xinput};

#[test]
fn scripted_dualshock_report_decodes_through_the_sony_parsers() {
    // A DualShock 4 USB report (64 bytes, report id 1), laid out as `sony::decode` reads it:
    // sticks at 1..5, the face/hat byte at 5, the second button byte at 6, PS/touch click at 7,
    // triggers at 8..10, and the gyro/accelerometer from 13 and 19.
    let mut report = [0u8; 64];
    report[0] = 1;
    report[1..5].copy_from_slice(&[16, 32, 48, 64]);
    report[5] = 0x24; // cross (0x20) and a dpad hat of 4 (down)
    report[6] = 0xA0; // options (0x20) and R3 (0x80)
    report[7] = 0x02; // the touch pad click
    report[8..10].copy_from_slice(&[50, 60]);
    report[13..15].copy_from_slice(&1024i16.to_le_bytes()); // gyro x = 1 degree/s
    report[19..21].copy_from_slice(&8192i16.to_le_bytes()); // accel x = 1 G

    let state = sony::decode(sony::DS4, sony::USB, &report).expect("a DualShock 4 report");
    let buttons: Vec<_> = xinput::changes(0, state.buttons).collect();
    for wanted in [
        (Button::Cross, true),
        (Button::Down, true),
        (Button::Options, true),
        (Button::R3, true),
        (Button::Touchpad, true),
    ] {
        assert!(
            buttons.contains(&wanted),
            "missing {wanted:?} in {buttons:?}"
        );
    }
    let axes = state.axes;
    assert_eq!((axes.left, axes.right), ((16, 32), (48, 64)));
    assert_eq!((axes.l2, axes.r2), (50, 60));
    let motion = state.motion.expect("the full report carries the sensors");
    assert_eq!(motion.angular_velocity[0], std::f32::consts::PI / 180.0);
    assert_eq!(motion.acceleration[0], 1.0);
    assert_eq!(motion.acceleration[1], 0.0);
}

#[test]
fn gamecontroller_state_maps_to_playstation_buttons_and_axes() {
    let bits = gamecontroller::A
        | gamecontroller::B
        | gamecontroller::L2
        | gamecontroller::DPAD_UP
        | gamecontroller::TOUCHPAD;
    let buttons: Vec<_> = xinput::changes(0, gamecontroller::buttons(bits)).collect();
    for wanted in [
        (Button::Cross, true),
        (Button::Circle, true),
        (Button::L2, true),
        (Button::Up, true),
        (Button::Touchpad, true),
    ] {
        assert!(
            buttons.contains(&wanted),
            "missing {wanted:?} in {buttons:?}"
        );
    }
    // Sticks -1..1 (up positive) -> the model's 0..255; triggers 0..1 -> 0..255.
    let axes = gamecontroller::axes((0.0, 1.0), (-1.0, 0.0), 0.5, 1.0);
    assert_eq!(axes.left, (128, 0), "left stick centred, pushed up");
    assert_eq!(axes.right, (0, 128), "right stick pushed left");
    assert_eq!((axes.l2, axes.r2), (128, 255));
    // The "who wins" rule: Sony-vendor controllers belong to the IOHID source.
    assert!(gamecontroller::is_sony("DualSense Wireless Controller"));
    assert!(!gamecontroller::is_sony("Xbox Wireless Controller"));
}

#[test]
fn apple_keyboard_maps_to_the_pad_grammar() {
    assert_eq!(keyboard::macos(0x07), Some(0x58)); // X -> Cross
    assert_eq!(
        keyboard::button(keyboard::macos(0x07).expect("x")),
        Some(Button::Cross)
    );
    assert_eq!(
        keyboard::button(keyboard::macos(0x06).expect("z")),
        Some(Button::Circle)
    );
    assert_eq!(
        keyboard::button(keyboard::macos(0x08).expect("c")),
        Some(Button::Square)
    );
    assert_eq!(
        keyboard::button(keyboard::macos(0x09).expect("v")),
        Some(Button::Triangle)
    );
    assert_eq!(
        keyboard::button(keyboard::macos(0x24).expect("return")),
        Some(Button::Options)
    );
    // A function key is an action, not a pad key.
    assert_eq!(keyboard::macos(0x35), None);
    // The WASD cluster drives the left stick through the unchanged `Keyboard`.
    let mut keys = keyboard::Keyboard::default();
    let mut snapshot = keys.key(keyboard::macos(0x0D).expect("w"), true);
    assert_eq!(snapshot.axes.left.1, 0, "W is up");
    assert!(!snapshot.buttons.contains(&Button::Cross));
    snapshot = keys.key(keyboard::macos(0x0D).expect("w"), false);
    assert_eq!(
        snapshot.axes.left.1,
        input::constants::CENTRE,
        "released W rests"
    );
}
