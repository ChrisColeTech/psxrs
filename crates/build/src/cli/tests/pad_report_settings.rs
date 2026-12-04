//! `button_layout` and `button_map` (nxrs's keys) on the way from a pad's report to
//! `scePadRead`: the same path as `pad_report_cases.rs`, with the player's table set.

use input::formats::xinput::Gamepad;
use input::services::monitor::recorded::Report;
use os::PadButton;

use super::bytes::{Form, HAT_RELEASED, Held, report, xinput_mask as mask};
use super::{Path, REST, Read, play_through};

fn sony(form: Form, face: u8, shoulder: u8) -> Report {
    let held = Held {
        buttons: [HAT_RELEASED | face, shoulder, 0],
        ..Held::default()
    };
    let (model, transport, bytes) = report(form, &held);
    Report::Sony {
        model,
        transport,
        bytes,
    }
}

fn only(button: PadButton) -> Read {
    (button as u32, [128; 4], [0; 2])
}

/// `button_layout=xbox` reads the face buttons by their Xbox labels: the bottom one is nxrs's
/// guest `a`, Circle on this guest, and the right one Cross; top and left swap too.
#[test]
fn the_xbox_layout_swaps_the_face_buttons_at_sce_pad_read() {
    let path = Path::new();
    path.map("xbox", "");
    let steps = vec![
        (sony(Form::Ds5Usb, 0x20, 0), only(PadButton::Circle)),
        (sony(Form::Ds5Usb, 0x40, 0), only(PadButton::Cross)),
        (sony(Form::Ds5Usb, 0x80, 0), only(PadButton::Square)),
        (sony(Form::Ds5Usb, 0x10, 0), only(PadButton::Triangle)),
        (sony(Form::Ds5Usb, 0, 0x01), only(PadButton::L1)),
        (sony(Form::Ds5Usb, 0, 0), REST),
    ];
    play_through(path, "DualSense", steps);
    let path = Path::new();
    path.map("labels", "");
    let pad = |buttons| {
        Report::Xinput(Gamepad {
            buttons,
            ..Gamepad::default()
        })
    };
    let steps = vec![
        (pad(mask::A), only(PadButton::Circle)),
        (pad(mask::B), only(PadButton::Cross)),
        (pad(0), REST),
    ];
    play_through(path, "XInput pad 1", steps);
}

/// `button_map` on top of the layout: a swap, a button dropped (`none`), and the shoulders
/// exchanged; what it does not name stays.
#[test]
fn the_button_map_changes_single_buttons_at_sce_pad_read() {
    let path = Path::new();
    path.map("switch", "south:a, east:b; l:none r:l");
    let steps = vec![
        (sony(Form::Ds4Bluetooth, 0x20, 0), only(PadButton::Circle)),
        (sony(Form::Ds4Bluetooth, 0x40, 0), only(PadButton::Cross)),
        (sony(Form::Ds4Bluetooth, 0, 0x01), REST),
        (sony(Form::Ds4Bluetooth, 0, 0x02), only(PadButton::L1)),
        (sony(Form::Ds4Bluetooth, 0x80, 0), only(PadButton::Triangle)),
        (sony(Form::Ds4Bluetooth, 0, 0), REST),
    ];
    play_through(path, "DualShock 4", steps);
}
