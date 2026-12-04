//! The window's input onto the pad the guest reads: the keyboard, real pads and the control
//! pipe's scripted presses all arrive as `input` events and leave as `os::PadInput` state; the
//! motors and light bar the guest sets come back for the window's pads.

use std::sync::Arc;

use os::{PadAxes, PadButton, PadInput, TOUCH_HEIGHT, TOUCH_WIDTH};

/// The window's touch coordinates (the control pipe's grammar).
const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

pub struct PadRoute {
    pad: Arc<PadInput>,
}

impl Default for PadRoute {
    /// A route to a new pad. The keyboard is always there, so the pad is connected.
    fn default() -> Self {
        let pad = Arc::new(PadInput::default());
        pad.set_connected(true);
        Self { pad }
    }
}

impl PadRoute {
    /// The pad, for `os::register_pad`.
    pub fn pad(&self) -> Arc<PadInput> {
        Arc::clone(&self.pad)
    }

    pub fn button(&self, button: input::Button, pressed: bool) {
        if let Some(button) = guest_button(button) {
            self.pad.set_button(button, pressed);
        }
    }

    pub fn axes(&self, axes: input::Axes) {
        self.pad.set_axes(PadAxes {
            left: axes.left,
            right: axes.right,
            l2: axes.l2,
            r2: axes.r2,
        });
    }

    /// A pad's sensors gave a reading.
    pub fn motion(&self, motion: input::Motion) {
        self.pad
            .set_motion(motion.acceleration, motion.angular_velocity);
    }

    /// A touch in window coordinates lands on the touch pad at the same relative place.
    pub fn touch(&self, x: u32, y: u32, pressed: bool) {
        let scale = |value: u32, from: u32, to: u16| {
            let scaled = u64::from(value.min(from - 1)) * u64::from(to) / u64::from(from);
            scaled as u16
        };
        self.pad.set_touch(pressed.then(|| {
            (
                scale(x, WINDOW_WIDTH, TOUCH_WIDTH),
                scale(y, WINDOW_HEIGHT, TOUCH_HEIGHT),
            )
        }));
    }

    /// What the guest last asked of the motors and the light bar.
    pub fn output(&self) -> input::Output {
        let output = self.pad.output();
        input::Output {
            large_motor: output.large_motor,
            small_motor: output.small_motor,
            light_bar: output.light_bar,
        }
    }
}

/// The guest's bit for a host button. Create (Share) and PS belong to the system and never
/// reach a title's pad data.
fn guest_button(button: input::Button) -> Option<PadButton> {
    use input::Button;
    Some(match button {
        Button::Cross => PadButton::Cross,
        Button::Circle => PadButton::Circle,
        Button::Square => PadButton::Square,
        Button::Triangle => PadButton::Triangle,
        Button::L1 => PadButton::L1,
        Button::R1 => PadButton::R1,
        Button::L2 => PadButton::L2,
        Button::R2 => PadButton::R2,
        Button::Options => PadButton::Options,
        Button::L3 => PadButton::L3,
        Button::R3 => PadButton::R3,
        Button::Up => PadButton::Up,
        Button::Down => PadButton::Down,
        Button::Left => PadButton::Left,
        Button::Right => PadButton::Right,
        Button::Touchpad => PadButton::TouchPad,
        Button::Create | Button::Ps => return None,
    })
}

#[cfg(test)]
#[path = "tests/pad_route.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/pad_reports.rs"]
mod reports;
