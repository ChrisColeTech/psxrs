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
