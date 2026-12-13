//! The pad a title reads: one shared state the host's input writes (buttons, sticks, triggers,
//! touch, connection) and the guest's `libScePad` reads, and the outputs the guest sets (the
//! two motors, the light bar) for the host to deliver. Button bits are the console's
//! (reference-matched: shadPS4Plus `pad/pad.h`, `OrbisPadButtonDataOffset`).

mod button;
mod choice;
mod data;
mod motion;
mod outputs;
mod port;
mod read_trace;

use std::collections::VecDeque;
use std::sync::Mutex;

pub use button::PadButton;
pub use data::{TOUCH_HEIGHT, TOUCH_WIDTH};
use motion::PadMotion;
pub use port::register_pad;
pub(crate) use port::{Function, INVALID_ARG, INVALID_HANDLE, Pad, Port, initialized, opened};

/// Samples `scePadRead` can hand back in one call.
pub(crate) const HISTORY: usize = 64;
/// A stick at rest, and a trigger pulled home.
pub const STICK_CENTRE: u8 = 0x80;
const TRIGGER_FULL: u8 = 0xff;

/// Sticks (0 left or up, 255 right or down) and triggers (0 released), as the guest reads them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PadAxes {
    pub left: (u8, u8),
    pub right: (u8, u8),
    pub l2: u8,
    pub r2: u8,
}

impl Default for PadAxes {
    fn default() -> Self {
        let centre = (STICK_CENTRE, STICK_CENTRE);
        Self {
            left: centre,
            right: centre,
            l2: 0,
            r2: 0,
        }
    }
}

/// One sample of the pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadSample {
    pub buttons: u32,
    pub axes: PadAxes,
    pub motion: PadMotion,
    /// The finger on the touch pad: its id and its place in the pad's own resolution.
    pub touch: Option<(u8, u16, u16)>,
    pub connected: bool,
    /// Microseconds since the process started.
    pub micros: u64,
}

impl PadSample {
    /// The trigger values the guest reads: a pressed L2 or R2 button with no analog value
    /// (a keyboard key, a scripted press) reads as fully pulled.
    pub(crate) fn triggers(&self) -> (u8, u8) {
        let pulled = |button: PadButton, analog: u8| {
            if self.buttons & button as u32 != 0 && analog == 0 {
                TRIGGER_FULL
            } else {
                analog
            }
        };
        (
            pulled(PadButton::L2, self.axes.l2),
            pulled(PadButton::R2, self.axes.r2),
        )
    }
}

/// What the guest last asked of the pad's motors and light bar.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PadOutput {
    pub large_motor: u8,
    pub small_motor: u8,
    /// None: the pad's own colour (never set, or reset).
    pub light_bar: Option<[u8; 3]>,
}

#[derive(Default)]
struct Shared {
    now: PadSample,
    choice: choice::Gate,
    history: VecDeque<PadSample>,
    next_touch: u8,
    output: PadOutput,
    /// When the sensors last gave a reading, in process microseconds.
    motion_at: Option<u64>,
}

/// The pad shared by the host's input (the writer) and `libScePad` (the reader).
#[derive(Default)]
pub struct PadInput {
    shared: Mutex<Shared>,
}

impl PadInput {
    fn change(&self, update: impl FnOnce(&mut Shared)) {
        // A poisoned lock still holds a whole sample: every update writes plain fields.
        let mut shared = match self.shared.lock() {
            Ok(shared) => shared,
            Err(poisoned) => poisoned.into_inner(),
        };
        update(&mut shared);
        shared.now.micros = crate::startup_process_time::process_micros();
        if shared.history.len() == HISTORY {
            shared.history.pop_front();
        }
        let sample = shared.visible();
        shared.history.push_back(sample);
    }

    /// A device the player holds exists (a pad, or the keyboard) or is gone.
    pub fn set_connected(&self, connected: bool) {
        self.change(|shared| shared.now.connected = connected);
    }

    pub fn set_button(&self, button: PadButton, pressed: bool) {
        self.change(|shared| {
            if pressed {
                shared.now.buttons |= button as u32;
            } else {
                shared.now.buttons &= !(button as u32);
            }
        });
    }

    pub fn set_axes(&self, axes: PadAxes) {
        self.change(|shared| shared.now.axes = axes);
    }

    /// A finger lands on, moves on or leaves the touch pad; a landing gets the next id.
    pub fn set_touch(&self, place: Option<(u16, u16)>) {
        self.change(|shared| {
            let id = match shared.now.touch {
                Some((id, _, _)) => id,
                None => {
                    shared.next_touch = shared.next_touch % 127 + 1;
                    shared.next_touch
                }
            };
            shared.now.touch = place.map(|(x, y)| (id, x, y));
        });
    }

    /// The pad as it is now.
    pub fn sample(&self) -> PadSample {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .visible()
    }

    /// The samples since the last call, oldest first and at most `limit`; with none new, the
    /// pad as it is now.
    pub(crate) fn drain(&self, limit: usize) -> Vec<PadSample> {
        let mut shared = match self.shared.lock() {
            Ok(shared) => shared,
            Err(poisoned) => poisoned.into_inner(),
        };
        let skip = shared.history.len().saturating_sub(limit);
        let samples: Vec<PadSample> = shared.history.drain(..).skip(skip).collect();
        if samples.is_empty() {
            return vec![shared.visible()];
        }
        samples
    }

    /// The motors and light bar the guest last set, for the host to deliver.
    pub fn output(&self) -> PadOutput {
        self.shared.lock().map_or_else(
            |poisoned| poisoned.into_inner().output,
            |shared| shared.output,
        )
    }

    pub(crate) fn set_output(&self, update: impl FnOnce(&mut PadOutput)) {
        match self.shared.lock() {
            Ok(mut shared) => update(&mut shared.output),
            Err(poisoned) => update(&mut poisoned.into_inner().output),
        }
    }
}
