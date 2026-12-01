//! The four XInput pads: polled for buttons, sticks and triggers; driven with the motors.

use super::Link;
use crate::formats::xinput;
use crate::model::{Axes, Output};
use crate::services::platform::xinput as platform;

const USERS: u32 = 4;
/// XInput's motor range over the pad grammar's 0..255.
const MOTOR_SCALE: u16 = 257;

#[derive(Clone, Copy)]
struct Pad {
    buttons: u32,
    axes: Axes,
    /// The motors this pad was last given.
    motors: (u8, u8),
}

#[derive(Default)]
pub(crate) struct XinputPads {
    pads: [Option<Pad>; USERS as usize],
}

impl XinputPads {
    pub fn poll(&mut self, link: &Link, wanted: &Output) {
        for user in 0..USERS {
            let name = format!("XInput pad {}", user + 1);
            let slot = &mut self.pads[user as usize];
            let Some(state) = platform::state(user) else {
                if slot.take().is_some() {
                    link.disconnected(&name);
                }
                continue;
            };
            let (buttons, axes) = (xinput::buttons(&state), xinput::axes(&state));
            let before = slot.unwrap_or_else(|| {
                link.connected(&name);
                Pad {
                    buttons: 0,
                    axes: Axes::default(),
                    motors: (0, 0),
                }
            });
            link.buttons(&name, before.buttons, buttons);
            link.axes(&name, before.axes, axes);
            let mut motors = before.motors;
            let asked = (wanted.large_motor, wanted.small_motor);
            if asked != motors && vibrate(user, asked) {
                motors = asked;
            }
            *slot = Some(Pad {
                buttons,
                axes,
                motors,
            });
        }
    }

    /// Gives every present pad `output` now.
    pub fn deliver(&mut self, output: &Output) {
        let asked = (output.large_motor, output.small_motor);
        for (user, slot) in self.pads.iter_mut().enumerate() {
            if let Some(pad) = slot
                && pad.motors != asked
                && vibrate(user as u32, asked)
            {
                pad.motors = asked;
            }
        }
    }
}

fn vibrate(user: u32, (large, small): (u8, u8)) -> bool {
    platform::vibrate(
        user,
        u16::from(large) * MOTOR_SCALE,
        u16::from(small) * MOTOR_SCALE,
    )
}
