use input::Button;
use input::formats::xinput::Gamepad;
use input::services::monitor::recorded::Report;
use os::PadButton;

use super::bytes::{FORMS, Form, HAT_RELEASED, Held, report, xinput_mask as mask};
use super::{Path, source};

/// What `scePadRead` should give: buttons, sticks, triggers.
type Read = (u32, [u8; 4], [u8; 2]);
const REST: Read = (0, [128; 4], [0; 2]);

/// The Sony button bytes (SDL's), the host button, and the guest bit (none for Create and PS,
/// which are the system's). L2 and R2 also pull their trigger to 200.
const SONY_BUTTONS: [(usize, u8, Button, u32); 14] = [
    (0, 0x10, Button::Square, PadButton::Square as u32),
    (0, 0x20, Button::Cross, PadButton::Cross as u32),
    (0, 0x40, Button::Circle, PadButton::Circle as u32),
    (0, 0x80, Button::Triangle, PadButton::Triangle as u32),
    (1, 0x01, Button::L1, PadButton::L1 as u32),
    (1, 0x02, Button::R1, PadButton::R1 as u32),
    (1, 0x04, Button::L2, PadButton::L2 as u32),
    (1, 0x08, Button::R2, PadButton::R2 as u32),
    (1, 0x10, Button::Create, 0),
    (1, 0x20, Button::Options, PadButton::Options as u32),
    (1, 0x40, Button::L3, PadButton::L3 as u32),
    (1, 0x80, Button::R3, PadButton::R3 as u32),
    (2, 0x01, Button::Ps, 0),
    (2, 0x02, Button::Touchpad, PadButton::TouchPad as u32),
];

/// The eight hat directions and what each holds.
const HAT: [(u8, u32); 8] = {
    let (up, right) = (PadButton::Up as u32, PadButton::Right as u32);
    let (down, left) = (PadButton::Down as u32, PadButton::Left as u32);
    [
        (0, up),
        (1, up | right),
        (2, right),
        (3, right | down),
        (4, down),
        (5, down | left),
        (6, left),
        (7, left | up),
    ]
};

/// Stick bytes and what the guest reads: the ends, two places part way, and nxrs's dead zone
/// (within 27 of the centre is the centre).
const STICK: [(u8, u8); 7] = [
    (0, 0),
    (255, 255),
    (60, 60),
    (200, 200),
    (110, 128),
    (101, 128),
    (100, 100),
];

fn sony_steps() -> Vec<(Held, Read)> {
    let mut steps = Vec::new();
    for (byte, bit, button, guest) in SONY_BUTTONS {
        let mut held = Held::default();
        held.buttons[byte] |= bit;
        let mut triggers = [0; 2];
        match button {
            Button::L2 => (held.triggers[0], triggers[0]) = (200, 200),
            Button::R2 => (held.triggers[1], triggers[1]) = (200, 200),
            _ => {}
        }
        steps.push((held, (guest, [128; 4], triggers)));
        steps.push((Held::default(), REST));
    }
    for (hat, guest) in HAT {
        let mut held = Held::default();
        held.buttons[0] = hat;
        steps.push((held, (guest, [128; 4], [0; 2])));
    }
    steps.push((Held::default(), REST));
    for axis in 0..4 {
        for (value, read) in STICK {
            let mut held = Held::default();
            held.sticks[axis] = value;
            let mut sticks = [128; 4];
            sticks[axis] = read;
            steps.push((held, (0, sticks, [0; 2])));
        }
    }
    for side in 0..2 {
        for value in [77, 255, 1] {
            let mut held = Held::default();
            held.triggers[side] = value;
            let mut triggers = [0; 2];
            triggers[side] = value;
            steps.push((held, (0, [128; 4], triggers)));
        }
    }
    steps.push((Held::default(), REST));
    steps
}

/// Plays `steps` through a fresh path and checks the guest after each one.
fn play(name: &str, steps: Vec<(Report, Read)>) -> Path {
    let mut path = Path::new();
    let (reports, reads): (Vec<_>, Vec<_>) = steps.into_iter().unzip();
    let mut pad = source(name, reports);
    for (index, wanted) in reads.into_iter().enumerate() {
        path.poll(&mut pad);
        assert_eq!(path.read(), wanted, "{name}, step {index}");
    }
    path
}

fn pressed(path: &Path, wanted: Button) -> bool {
    path.seen.iter().any(|event| {
        matches!(event, input::Event::Button { button, pressed: true, .. } if *button == wanted)
    })
}

#[test]
fn every_button_and_stick_of_every_sony_report_form_reaches_sce_pad_read() {
    for form in FORMS {
        let steps = sony_steps().into_iter().map(|(held, read)| {
            let (model, transport, bytes) = report(form, &held);
            let report = Report::Sony {
                model,
                transport,
                bytes,
            };
            (report, read)
        });
        let path = play(&format!("{form:?}"), steps.collect());
        assert!(
            pressed(&path, Button::Create) && pressed(&path, Button::Ps),
            "{form:?}"
        );
    }
}

/// A Bluetooth report whose CRC is wrong changes nothing; a pad that goes away lets go of what
/// it held.
#[test]
fn a_corrupt_report_is_dropped_and_a_gone_pad_lets_go() {
    let mut cross = Held::default();
    cross.buttons[0] = HAT_RELEASED | 0x20;
    cross.sticks[0] = 0;
    let (model, transport, mut bad) = report(Form::Ds5Bluetooth, &Held::default());
    bad[74] ^= 1;
    let sony = |bytes| Report::Sony {
        model,
        transport,
        bytes,
    };
    let held = (PadButton::Cross as u32, [0, 128, 128, 128], [0; 2]);
    let steps = vec![
        (sony(report(Form::Ds5Bluetooth, &cross).2), held),
        (sony(bad), held),
        (Report::Gone, REST),
    ];
    let path = play("DualSense", steps);
    let gone = |event: &input::Event| matches!(event, input::Event::Disconnected { .. });
    assert!(path.seen.iter().any(gone));
}

#[test]
fn every_xinput_button_stick_and_trigger_reaches_sce_pad_read() {
    let pad = |gamepad: Gamepad| Report::Xinput(gamepad);
    let buttons = |buttons| Gamepad {
        buttons,
        ..Default::default()
    };
    let mut steps = Vec::new();
    for (bits, guest) in [
        (mask::A, PadButton::Cross as u32),
        (mask::B, PadButton::Circle as u32),
        (mask::X, PadButton::Square as u32),
        (mask::Y, PadButton::Triangle as u32),
        (mask::LEFT_SHOULDER, PadButton::L1 as u32),
        (mask::RIGHT_SHOULDER, PadButton::R1 as u32),
        (mask::BACK, 0),
        (mask::START, PadButton::Options as u32),
        (mask::LEFT_THUMB, PadButton::L3 as u32),
        (mask::RIGHT_THUMB, PadButton::R3 as u32),
        (mask::DPAD_UP, PadButton::Up as u32),
        (mask::DPAD_DOWN, PadButton::Down as u32),
        (mask::DPAD_LEFT, PadButton::Left as u32),
        (mask::DPAD_RIGHT, PadButton::Right as u32),
    ] {
        steps.push((pad(buttons(bits)), (guest, [128; 4], [0; 2])));
        steps.push((pad(Gamepad::default()), REST));
    }
    // The triggers: past 60 also presses L2 / R2.
    let (l2, r2) = (PadButton::L2 as u32, PadButton::R2 as u32);
    for (left, right, read) in [
        (200, 0, (l2, [128; 4], [200, 0])),
        (50, 0, (0, [128; 4], [50, 0])),
        (0, 255, (r2, [128; 4], [0, 255])),
        (0, 0, REST),
    ] {
        let triggers = Gamepad {
            left_trigger: left,
            right_trigger: right,
            ..Default::default()
        };
        steps.push((pad(triggers), read));
    }
    // Each stick axis: the ends (up is 0), part way, and nxrs's dead zone (under 7000).
    // Y is up-positive on XInput and down-positive on the guest: (value, as x, as y).
    const AXIS: [(i16, u8, u8); 5] = [
        (i16::MIN, 0, 255),
        (i16::MAX, 255, 0),
        (-16_384, 64, 192),
        (6_999, 128, 128),
        (7_000, 155, 100),
    ];
    for axis in 0..4 {
        for (value, across, down) in AXIS {
            let mut gamepad = Gamepad::default();
            let field = match axis {
                0 => &mut gamepad.left_x,
                1 => &mut gamepad.left_y,
                2 => &mut gamepad.right_x,
                _ => &mut gamepad.right_y,
            };
            *field = value;
            let mut sticks = [128; 4];
            sticks[axis] = if axis % 2 == 1 { down } else { across };
            steps.push((pad(gamepad), (0, sticks, [0; 2])));
        }
    }
    steps.push((pad(Gamepad::default()), REST));
    let path = play("XInput pad 1", steps);
    assert!(pressed(&path, Button::Create));
}
