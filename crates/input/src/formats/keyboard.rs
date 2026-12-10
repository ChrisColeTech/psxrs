use crate::constants::{AXIS_MAX, CENTRE};
use crate::model::Button;
use crate::model::source_state::Snapshot;
use std::collections::HashSet;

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

/// An AppKit virtual key code mapped to the same canonical key `button` and the WASD/IJKL axes
/// already use (docs/13 §4.3): the physical keys the keyboard grammar names (X/Z/C/V/Q/E, space,
/// backspace, return, the arrows and the two stick clusters) land on the Win32 virtual-key identity
/// the unchanged parser expects. None: a key that drives no pad input (modifiers, function and
/// menu keys). The Apple codes are HIToolbox's `kVK_*` constants, recorded `reference-matched`.
pub fn macos(virtual_key: u16) -> Option<u32> {
    Some(match virtual_key {
        0x00 => b'A' as u32,
        0x01 => b'S' as u32,
        0x02 => b'D' as u32,
        0x06 => 0x5A, // Z -> Circle
        0x07 => 0x58, // X -> Cross
        0x08 => 0x43, // C -> Square
        0x09 => 0x56, // V -> Triangle
        0x0C => 0x51, // Q -> L1
        0x0D => b'W' as u32,
        0x0E => 0x45, // E -> R1
        0x12 => 0x31, // 1 -> L2
        0x14 => 0x33, // 3 -> R2
        0x22 => b'I' as u32,
        0x24 => 0x0D, // Return -> Options
        0x25 => b'L' as u32,
        0x26 => b'J' as u32,
        0x28 => b'K' as u32,
        0x31 => 0x20, // Space -> Cross
        0x33 => 0x08, // Delete -> Create
        0x7B => 0x25, // Left
        0x7C => 0x27, // Right
        0x7D => 0x28, // Down
        0x7E => 0x26, // Up
        _ => return None,
    })
}

/// The Apple key code `macos` maps to a canonical key: the key a Mac keyboard presses for it.
pub fn apple_code(key: u32) -> Option<u16> {
    (0..=0x7F_u16).find(|code| macos(*code) == Some(key))
}

/// Whether a canonical key drives a pad input: a button, or a key of the two stick clusters.
pub fn drives(key: u32) -> bool {
    button(key).is_some() || b"WASDIJKL".iter().any(|axis| u32::from(*axis) == key)
}

/// Track physical keys rather than mapped buttons: X and Space may overlap.
#[derive(Default)]
pub struct Keyboard {
    held: HashSet<u32>,
}

impl Keyboard {
    pub fn key(&mut self, key: u32, down: bool) -> Snapshot {
        if down {
            self.held.insert(key);
        } else {
            self.held.remove(&key);
        }
        let mut state = Snapshot::default();
        state
            .buttons
            .extend(self.held.iter().filter_map(|key| button(*key)));
        let axis = |negative: u8, positive: u8| match (
            self.held.contains(&u32::from(negative)),
            self.held.contains(&u32::from(positive)),
        ) {
            (true, false) => 0,
            (false, true) => AXIS_MAX,
            _ => CENTRE,
        };
        state.axes.left = (axis(b'A', b'D'), axis(b'W', b'S'));
        state.axes.right = (axis(b'J', b'L'), axis(b'I', b'K'));
        state
    }

    pub fn clear(&mut self) {
        self.held.clear();
    }
}
