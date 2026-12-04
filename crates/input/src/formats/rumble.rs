//! `rumble`, `rumble_gain` and `rumble_min` on the motors a title asks for, as nxrs applies them
//! (`input/mod.rs` `RumbleSettings::level`, after nxnative's `controller_level(x * gain)`):
//! off is silent; otherwise the level is scaled by the gain and capped at full, and a level at
//! or under the cutoff is silent while the rest is stretched over the full range.

use crate::model::Output;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    pub on: bool,
    pub gain: f32,
    pub min: f32,
}

impl Default for Rumble {
    fn default() -> Self {
        Self {
            on: true,
            gain: 1.0,
            min: 0.0,
        }
    }
}

impl Rumble {
    /// One amplitude (0 to 1) as the pad gets it.
    pub fn level(&self, amplitude: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        let scaled = if amplitude.is_finite() {
            (amplitude * self.gain).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if scaled <= self.min {
            0.0
        } else {
            (scaled - self.min) / (1.0 - self.min)
        }
    }

    /// The title's motors (0 to 255) through `level`; the light bar is left alone.
    pub fn apply(&self, output: Output) -> Output {
        let motor = |value: u8| {
            let level = self.level(f32::from(value) / f32::from(u8::MAX));
            (level * f32::from(u8::MAX)).round() as u8
        };
        Output {
            large_motor: motor(output.large_motor),
            small_motor: motor(output.small_motor),
            ..output
        }
    }
}
