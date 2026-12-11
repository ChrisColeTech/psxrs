//! GameController pads (docs/13 §4.3): every connected controller's profile buttons and sticks,
//! polled through the adapter's C-ABI table. No rumble exists on this path (Apple's GameController
//! has no force feedback), and a Sony-vendor controller is skipped so the IOHID raw-report source
//! owns it (the M4 "which source wins" rule).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::{Held, Link, PadSource};
use crate::formats::gamecontroller;
use crate::model::Output;
use crate::services::platform::macos;

const SCAN_EVERY: Duration = Duration::from_secs(2);

struct Pad {
    name: String,
    held: Held,
}

#[derive(Default)]
pub struct GamecontrollerPads {
    pads: Vec<Pad>,
    next_scan: Option<Instant>,
    generation: i32,
}

impl PadSource for GamecontrollerPads {
    fn poll(&mut self, link: &Link, _wanted: &Output) {
        let generation = macos::gc_generation();
        let arrival = link.take_rescan() || generation != self.generation;
        if arrival || self.next_scan.is_none_or(|due| Instant::now() >= due) {
            self.scan(link);
            self.generation = generation;
            self.next_scan = Some(Instant::now() + SCAN_EVERY);
        }
        let count = macos::gc_count();
        let mut seen = HashSet::new();
        for index in 0..count {
            let Some(state) = macos::gc_state(index) else {
                continue;
            };
            let name = state.name();
            if name.is_empty() || gamecontroller::is_sony(&name) {
                continue;
            }
            seen.insert(name.clone());
            let Some(pad) = self.pads.iter_mut().find(|pad| pad.name == name) else {
                continue;
            };
            let buttons = gamecontroller::buttons(state.buttons);
            let axes = gamecontroller::axes(
                (state.left_x, state.left_y),
                (state.right_x, state.right_y),
                state.left_trigger,
                state.right_trigger,
            );
            link.gamepad_state(&pad.name, &mut pad.held, buttons, axes);
        }
        // A controller no longer listed (or now skipped) is gone.
        let mut gone = Vec::new();
        self.pads.retain(|pad| {
            let present = seen.contains(&pad.name);
            if !present {
                gone.push(pad.name.clone());
            }
            present
        });
        for name in gone {
            link.disconnected(&name);
        }
    }

    fn deliver(&mut self, _output: &Output) {
        // GameController exposes no motors or light bar; the IOHID source owns them.
    }
}

impl GamecontrollerPads {
    fn scan(&mut self, link: &Link) {
        let count = macos::gc_count();
        for index in 0..count {
            let Some(state) = macos::gc_state(index) else {
                continue;
            };
            let name = state.name();
            if name.is_empty() || gamecontroller::is_sony(&name) {
                continue;
            }
            if !self.pads.iter().any(|pad| pad.name == name) {
                self.pads.push(Pad {
                    name: name.clone(),
                    held: Held::default(),
                });
                link.connected(&name);
            }
        }
    }
}
