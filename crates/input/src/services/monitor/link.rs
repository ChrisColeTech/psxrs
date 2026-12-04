//! Where a pad source reports: the event channel and the list of present devices, and the one
//! way every source turns a report into events (the parser, then what changed).

use std::sync::{Arc, Mutex, mpsc::Sender};

use crate::formats::xinput::{self, Gamepad};
use crate::model::{Axes, Event};

/// A pad's buttons and sticks as last reported.
pub type Held = (u32, Axes);

/// Where the polling thread reports: the event channel and the list of present devices.
pub struct Link {
    sender: Sender<Event>,
    devices: Arc<Mutex<Vec<String>>>,
}

impl Link {
    /// A link of its own, for driving a source without the polling thread.
    pub fn new(sender: Sender<Event>) -> Self {
        Self {
            sender,
            devices: Arc::default(),
        }
    }

    pub(super) fn with_devices(sender: Sender<Event>, devices: Arc<Mutex<Vec<String>>>) -> Self {
        Self { sender, devices }
    }

    pub fn connected(&self, name: &str) {
        self.update(|list| list.push(name.to_string()));
        let _ = self.sender.send(Event::Connected {
            device: name.to_string(),
        });
    }

    pub fn disconnected(&self, name: &str) {
        self.update(|list| list.retain(|device| device != name));
        let _ = self.sender.send(Event::Disconnected {
            device: name.to_string(),
        });
    }

    pub fn buttons(&self, device: &str, before: u32, after: u32) {
        for (button, pressed) in xinput::changes(before, after) {
            let _ = self.sender.send(Event::Button {
                device: device.to_string(),
                button,
                pressed,
            });
        }
    }

    pub fn axes(&self, device: &str, before: Axes, after: Axes) {
        if before != after {
            let _ = self.sender.send(Event::Axes {
                device: device.to_string(),
                axes: after,
            });
        }
    }

    /// One input report of a DualSense or DualShock 4, through the report parser: what changed
    /// since `held`, which it then becomes. A report of another kind changes nothing.
    pub fn sony_report(&self, device: &str, pad: (u8, u8), report: &[u8], held: &mut Held) {
        if let Some(state) = crate::formats::sony::decode(pad.0, pad.1, report) {
            self.state(device, held, (state.buttons, state.axes));
        }
    }

    /// One XInput state, through the XInput parser: what changed since `held`.
    pub fn xinput_state(&self, device: &str, gamepad: &Gamepad, held: &mut Held) {
        let now = (xinput::buttons(gamepad), xinput::axes(gamepad));
        self.state(device, held, now);
    }

    fn state(&self, device: &str, held: &mut Held, (buttons, axes): (u32, Axes)) {
        self.buttons(device, held.0, buttons);
        self.axes(device, held.1, axes);
        *held = (buttons, axes);
    }

    fn update(&self, update: impl FnOnce(&mut Vec<String>)) {
        match self.devices.lock() {
            Ok(mut list) => update(&mut list),
            Err(poisoned) => update(&mut poisoned.into_inner()),
        }
    }
}
