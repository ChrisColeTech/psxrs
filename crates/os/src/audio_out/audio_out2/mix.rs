//! One grain of a context's stereo mix: every bed folded to stereo with its channel gains,
//! every object panned or decoded, summed, then clamped to 16-bit for the host's stream.
//!
//! Objects: a plain object is centred at half power (rps5e `mix_object`). An ambisonic
//! component is decoded for a speaker pair at +/-90 degrees, L = W + Y and R = W - Y at half
//! power: ACN 0 (W) and 1 (Y), SN3D; FuMa components are 64 plus their FuMa index (W, X, Y,
//! Z, ...) with W at 1/sqrt(2) (AnyPS5 `AudioOut2SpeakerArray.cpp` `FumaChannels`). The
//! other components (front-back, height, higher orders) have no left-right part in a
//! two-speaker decode, so they add nothing.

use super::format::{Layout, fold};

/// No ambisonics: a plain object.
pub(crate) const PLAIN: u32 = u32::MAX;
const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
const ACN_W: u32 = 0;
const ACN_Y: u32 = 1;
const FUMA_W: u32 = 64;
const FUMA_Y: u32 = 66;

/// Whether an ambisonics attribute names a component: ACN 0-15, FuMa 64-99 (rps5e's range).
pub(crate) fn valid_ambisonics(value: u32) -> bool {
    value == PLAIN || value <= 15 || (64..=99).contains(&value)
}

/// An object's (left, right) gains before its own gain.
pub(crate) fn object_pan(ambisonics: u32) -> (f32, f32) {
    match ambisonics {
        PLAIN | ACN_W => (HALF, HALF),
        ACN_Y | FUMA_Y => (HALF, -HALF),
        FUMA_W => (1.0, 1.0),
        _ => (0.0, 0.0),
    }
}

/// A grain's stereo sum, as floats.
pub(crate) struct Mix {
    frames: usize,
    samples: Vec<f32>,
}

impl Mix {
    pub fn new(frames: usize) -> Self {
        Self {
            frames,
            samples: vec![0.0; frames * 2],
        }
    }

    /// Adds a bed: each channel times its gain, folded to stereo. A layout with no fold adds
    /// nothing (`layout` refuses those at port creation).
    pub fn add_bed(&mut self, layout: Layout, pcm: &[u8], gains: &[f32]) {
        let Some(fold) = fold(layout.channels) else {
            return;
        };
        for frame in 0..self.frames {
            let (mut left, mut right) = (0.0, 0.0);
            for (channel, (to_left, to_right)) in fold.iter().enumerate() {
                let gain = gains.get(channel).copied().unwrap_or(1.0);
                let sample = layout.sample(pcm, frame * layout.channels + channel) * gain;
                left += sample * to_left;
                right += sample * to_right;
            }
            self.samples[frame * 2] += left;
            self.samples[frame * 2 + 1] += right;
        }
    }

    /// Adds a mono object with its gain and its ambisonics component.
    pub fn add_object(&mut self, layout: Layout, pcm: &[u8], gain: f32, ambisonics: u32) {
        let (to_left, to_right) = object_pan(ambisonics);
        for frame in 0..self.frames {
            let sample = layout.sample(pcm, frame) * gain;
            self.samples[frame * 2] += sample * to_left;
            self.samples[frame * 2 + 1] += sample * to_right;
        }
    }

    /// The grain as interleaved 16-bit stereo, clamped (a NaN is silence).
    pub fn to_pcm(&self) -> Vec<i16> {
        self.samples
            .iter()
            .map(|sample| {
                let value = if sample.is_nan() { 0.0 } else { *sample };
                (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/mix.rs"]
mod tests;
