//! Where a pad source reports: the event channel and the list of present devices, and the one
//! way every source turns a report into events (the parser, then what changed).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc::Sender};

use crate::formats::layout::{self, PadMap};
use crate::formats::xinput::{self, Gamepad};
use crate::model::{Axes, Event, Motion};

/// A pad's buttons (through the button table), sticks and sensors as last reported.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub buttons: u32,
    pub axes: Axes,
    pub motion: Option<Motion>,
}

/// Where the polling thread reports: the event channel, the list of present devices, and the
/// button table (`button_layout` / `button_map`) every pad's buttons go through.
pub struct Link {
    sender: Sender<Event>,
    devices: Arc<Mutex<Vec<String>>>,
    map: Arc<Mutex<PadMap>>,
    /// A device arrived or left (`Monitor::rescan`): the sources that scan do it now.
    rescan: Arc<AtomicBool>,
}

impl Link {
    /// A link of its own, for driving a source without the polling thread.
    pub fn new(sender: Sender<Event>) -> Self {
        Self::with_shared(sender, Arc::default(), Arc::default())
    }

    pub(super) fn with_shared(
        sender: Sender<Event>,
        devices: Arc<Mutex<Vec<String>>>,
        map: Arc<Mutex<PadMap>>,
    ) -> Self {
        Self {
            sender,
            devices,
            map,
            rescan: Arc::default(),
        }
    }

    pub(super) fn rescan_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.rescan)
    }

    /// Asks for a scan now, as `Monitor::rescan` does.
    pub fn ask_rescan(&self) {
        self.rescan.store(true, Ordering::Release);
    }

    /// Whether a scan was asked for since the last call (and clears the request).
    pub fn take_rescan(&self) -> bool {
        self.rescan.swap(false, Ordering::AcqRel)
    }

    /// The button table from now on.
    pub fn set_map(&self, map: PadMap) {
        *self.map.lock().unwrap_or_else(PoisonError::into_inner) = map;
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
            let map = *self.map.lock().unwrap_or_else(PoisonError::into_inner);
            let now = Held {
                buttons: layout::apply(&map, state.buttons),
                axes: state.axes,
                motion: state.motion,
            };
            self.state(device, held, now);
        }
    }

    /// One XInput state, through the XInput parser: what changed since `held`.
    pub fn xinput_state(&self, device: &str, gamepad: &Gamepad, held: &mut Held) {
        let map = *self.map.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Held {
            buttons: layout::apply(&map, xinput::buttons(gamepad)),
            axes: xinput::axes(gamepad),
            motion: None,
        };
        self.state(device, held, now);
    }

    /// A GameController pad's buttons (PlayStation order), sticks and triggers as one reading,
    /// through the button table and the change reporter (the macOS GameController path).
    pub fn gamepad_state(&self, device: &str, held: &mut Held, buttons: u32, axes: Axes) {
        let map = *self.map.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Held {
            buttons: layout::apply(&map, buttons),
            axes,
            motion: None,
        };
        self.state(device, held, now);
    }

    fn state(&self, device: &str, held: &mut Held, now: Held) {
        self.buttons(device, held.buttons, now.buttons);
        self.axes(device, held.axes, now.axes);
        // Every reading is sent, an unchanged one too: a pad turning steadily reads the same,
        // and the guest's orientation is integrated over each one.
        if let Some(motion) = now.motion {
            let device = device.to_owned();
            let _ = self.sender.send(Event::Motion { device, motion });
        }
        *held = Held {
            motion: now.motion.or(held.motion),
            ..now
        };
    }

    fn update(&self, update: impl FnOnce(&mut Vec<String>)) {
        match self.devices.lock() {
            Ok(mut list) => update(&mut list),
            Err(poisoned) => update(&mut poisoned.into_inner()),
        }
    }
}
