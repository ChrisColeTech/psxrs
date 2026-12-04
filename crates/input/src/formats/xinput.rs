use crate::constants::STICK_DEAD_ZONE;
use crate::formats::sony::{BUTTONS, bit};
use crate::model::Button;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Gamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
}

pub fn buttons(gamepad: &Gamepad) -> u32 {
    let mut out = 0u32;
    for (mask, button) in [
        (0x1000, Button::Cross),
        (0x2000, Button::Circle),
        (0x4000, Button::Square),
        (0x8000, Button::Triangle),
        (0x0100, Button::L1),
        (0x0200, Button::R1),
        (0x0020, Button::Create),
        (0x0010, Button::Options),
        (0x0040, Button::L3),
        (0x0080, Button::R3),
        (0x0001, Button::Up),
        (0x0002, Button::Down),
        (0x0004, Button::Left),
        (0x0008, Button::Right),
    ] {
        if gamepad.buttons & mask != 0 {
            out |= 1 << bit(button);
        }
    }
    if gamepad.left_trigger > 60 {
        out |= 1 << bit(Button::L2);
    }
    if gamepad.right_trigger > 60 {
        out |= 1 << bit(Button::R2);
    }
    out
}

/// A real pad's sticks and triggers in the pad grammar: as `exact_axes`, but a stick deflection
/// inside nxrs's dead zone (`STICK_DEAD_ZONE`) reads as the centre, as nxrs reads its pads.
pub fn axes(gamepad: &Gamepad) -> crate::model::Axes {
    let dead = |value: i16| {
        if value.unsigned_abs() < STICK_DEAD_ZONE.unsigned_abs() {
            0
        } else {
            value
        }
    };
    exact_axes(&Gamepad {
        left_x: dead(gamepad.left_x),
        left_y: dead(gamepad.left_y),
        right_x: dead(gamepad.right_x),
        right_y: dead(gamepad.right_y),
        ..*gamepad
    })
}

/// The sticks and triggers in the pad grammar: XInput's sticks are signed with up positive. No
/// dead zone: the control pipe's scripted sticks (nxrs applies none to them either).
pub fn exact_axes(gamepad: &Gamepad) -> crate::model::Axes {
    let across = |value: i16| ((i32::from(value) + 32_768) >> 8) as u8;
    let down = |value: i16| across(value.saturating_neg());
    crate::model::Axes {
        left: (across(gamepad.left_x), down(gamepad.left_y)),
        right: (across(gamepad.right_x), down(gamepad.right_y)),
        l2: gamepad.left_trigger,
        r2: gamepad.right_trigger,
    }
}

pub fn changes(before: u32, after: u32) -> impl Iterator<Item = (Button, bool)> {
    BUTTONS.into_iter().filter_map(move |button| {
        let mask = 1 << bit(button);
        ((before ^ after) & mask != 0).then_some((button, after & mask != 0))
    })
}
