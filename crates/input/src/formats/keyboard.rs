use crate::model::Button;

/// The nxrs keyboard grammar, with PlayStation names at the host boundary.
pub fn button(virtual_key: u32) -> Option<Button> {
    match virtual_key {
        0x58 | 0x20 => Some(Button::Cross),
        0x5A => Some(Button::Circle),
        0x43 => Some(Button::Square),
        0x56 => Some(Button::Triangle),
        0x51 => Some(Button::L1),
        0x45 => Some(Button::R1),
        0x31 => Some(Button::L2),
        0x33 => Some(Button::R2),
        0x08 => Some(Button::Create),
        0x0D => Some(Button::Options),
        0x25 => Some(Button::Left),
        0x26 => Some(Button::Up),
        0x27 => Some(Button::Right),
        0x28 => Some(Button::Down),
        _ => None,
    }
}
