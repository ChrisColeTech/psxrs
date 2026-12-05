//! What an AudioOut2 port carries: its data format (sample type, channels), its type (a bed
//! of the main mix, the pad's speaker or its haptics, or an object), and how its channels
//! fold to the host's stereo.
//!
//! reference-matched: rps5e `ps5hle/audio/audio_out2.rs:121-180` (the data format's bits, the
//! MAIN check, the port types); AnyPS5 `AudioOut2Port.cpp:53-68` (the stereo folds) and
//! `AudioOut2PadMix.cpp:51-55` (types 3 and 6 are the pad's speaker and haptics).

use super::{INVALID_PARAM, UNSUPPORTED_FORMAT};

/// The sample rate every grain is mixed at.
pub(crate) const RATE: u32 = 48_000;
/// The most channels a port carries (7.1.4).
pub(crate) const CHANNELS_MAX: usize = 12;
/// An object port's type.
pub(crate) const OBJECT: u16 = 0x100;
const MAIN: u16 = 0;
const PAD_SPEAKER: u16 = 3;
const PAD_HAPTICS: u16 = 6;
const BED_TYPE_LAST: u16 = 6;
/// Half power: the fold's gain for a centre or surround channel.
const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Where a port's audio goes on the host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Route {
    /// Folded into the context's stereo mix (beds, and the pad's speaker, which the host pad
    /// does not have, as AnyPS5 does when no DualSense audio device is there).
    Mix,
    /// An object, panned into the mix.
    Object,
    /// The pad's haptics: a drive signal for its actuators, not sound. The host pad has no
    /// haptic actuators, so it is not played (said once in the log).
    Haptics,
}

/// A port's layout: channels and sample type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Layout {
    pub channels: usize,
    pub float: bool,
}

impl Layout {
    /// Bytes in a grain of `frames` frames.
    pub fn grain_bytes(self, frames: usize) -> usize {
        frames * self.channels * if self.float { 4 } else { 2 }
    }

    /// Sample `index` of `pcm` as a float in [-1, 1].
    pub fn sample(self, pcm: &[u8], index: usize) -> f32 {
        if self.float {
            let at = index * 4;
            pcm.get(at..at + 4)
                .and_then(|bytes| bytes.try_into().ok())
                .map_or(0.0, f32::from_le_bytes)
        } else {
            let at = index * 2;
            pcm.get(at..at + 2)
                .and_then(|bytes| bytes.try_into().ok())
                .map_or(0.0, |bytes| f32::from(i16::from_le_bytes(bytes)) / 32_768.0)
        }
    }
}

/// The port type's route, or INVALID_PARAM for a type that is neither a bed nor an object.
pub(crate) fn route(port_type: u16) -> Result<Route, u64> {
    match port_type {
        OBJECT => Ok(Route::Object),
        PAD_HAPTICS => Ok(Route::Haptics),
        MAIN..=BED_TYPE_LAST => Ok(Route::Mix),
        _ => Err(INVALID_PARAM),
    }
}

/// Whether the type is the pad's speaker (for the port state's volume).
pub(crate) fn is_pad_speaker(port_type: u16) -> bool {
    port_type == PAD_SPEAKER
}

/// The layout a port's data format asks for, or the console's error. Channels are bits 8-15
/// (0 is stereo), the sample type bits 0-6 (0 float, 1 16-bit), bit 7 the standard 7.1
/// order (only with 8 channels). A MAIN port takes 1, 2, 8 or 12 channels (rps5e's
/// hardware-measured check); other ports also 6, which the fold table has.
pub(crate) fn layout(port_type: u16, data_format: u32) -> Result<Layout, u64> {
    let channels = match (data_format >> 8) & 0xff {
        0 => 2,
        count => count as usize,
    };
    if data_format & 0x80 != 0 && channels != 8 {
        return Err(INVALID_PARAM);
    }
    let kind = data_format & 0x7f;
    let allowed = if port_type == MAIN {
        matches!(channels, 1 | 2 | 8 | 12)
    } else {
        fold(channels).is_some()
    };
    if !allowed || kind > 1 {
        return Err(UNSUPPORTED_FORMAT);
    }
    Ok(Layout {
        channels,
        float: kind == 0,
    })
}

/// Each channel's (left, right) gain in the stereo fold, for the channel counts the console's
/// layouts have: L R C LFE Ls Rs (Lb Rb (Ltf Rtf Ltb Rtb)). The LFE is dropped; the top
/// rear pair takes half power twice.
pub(crate) fn fold(channels: usize) -> Option<&'static [(f32, f32)]> {
    const H2: f32 = HALF * HALF;
    const L: (f32, f32) = (1.0, 0.0);
    const R: (f32, f32) = (0.0, 1.0);
    const C: (f32, f32) = (HALF, HALF);
    const LFE: (f32, f32) = (0.0, 0.0);
    const SL: (f32, f32) = (HALF, 0.0);
    const SR: (f32, f32) = (0.0, HALF);
    const MONO: [(f32, f32); 1] = [(1.0, 1.0)];
    const STEREO: [(f32, f32); 2] = [L, R];
    const SIX: [(f32, f32); 6] = [L, R, C, LFE, SL, SR];
    const EIGHT: [(f32, f32); 8] = [L, R, C, LFE, SL, SR, SL, SR];
    const TWELVE: [(f32, f32); 12] = [L, R, C, LFE, SL, SR, SL, SR, SL, SR, (H2, 0.0), (0.0, H2)];
    match channels {
        1 => Some(&MONO),
        2 => Some(&STEREO),
        6 => Some(&SIX),
        8 => Some(&EIGHT),
        12 => Some(&TWELVE),
        _ => None,
    }
}
