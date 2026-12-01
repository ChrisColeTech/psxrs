//! AudioOut's sample formats and their conversion to the host's 16-bit stereo: mono is played
//! on both sides, stereo as it is, and the eight-channel formats are mixed down (front pair,
//! plus the centre and each side's surround and rear at -3 dB; the LFE channel is left out, as a
//! stereo downmix does). Each channel is scaled by its port volume (32768 = 0 dB) first.
//! reference-matched: shadPS4Plus `audio/audioout.cpp:27-49` (per format: integer or float,
//! bytes per sample, channels, and the channel order: formats 2 and 5 are FL FR FC LFE BL BR SL
//! SR, the `Std` formats 6 and 7 FL FR FC LFE SL SR BL BR), `audioout.h:33-42` (format numbers).
//! The downmix weights are the ITU-R BS.775 ones.

use crate::audio_out::VOLUME_0DB;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Format {
    float: bool,
    channels: usize,
}

impl Format {
    pub(crate) fn from_word(word: u32) -> Option<Self> {
        let (float, channels) = match word {
            0 => (false, 1),
            1 => (false, 2),
            2 | 6 => (false, 8),
            3 => (true, 1),
            4 => (true, 2),
            5 | 7 => (true, 8),
            _ => return None,
        };
        Some(Self { float, channels })
    }

    pub(crate) fn channels(self) -> usize {
        self.channels
    }

    pub(crate) fn frame_bytes(self) -> usize {
        self.channels * if self.float { 4 } else { 2 }
    }

    /// One sample as a float in -1..1.
    fn sample(self, bytes: &[u8]) -> f32 {
        if self.float {
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        } else {
            f32::from(i16::from_le_bytes([bytes[0], bytes[1]])) / 32_768.0
        }
    }
}

const MINUS_3_DB: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Interleaved 16-bit stereo frames from a port buffer of whole frames.
pub(crate) fn to_stereo(format: Format, bytes: &[u8], volume: &[i32; 8]) -> Vec<i16> {
    let width = format.frame_bytes() / format.channels;
    let mut out = Vec::with_capacity(bytes.len() / format.frame_bytes() * 2);
    for frame in bytes.chunks_exact(format.frame_bytes()) {
        let channel = |index: usize| {
            let gain = volume[index] as f32 / VOLUME_0DB as f32;
            format.sample(&frame[index * width..]) * gain
        };
        let (left, right) = match format.channels {
            1 => (channel(0), channel(0)),
            2 => (channel(0), channel(1)),
            // the two surround pairs are weighted alike, so both channel orders mix the same
            _ => (
                channel(0) + MINUS_3_DB * (channel(2) + channel(4) + channel(6)),
                channel(1) + MINUS_3_DB * (channel(2) + channel(5) + channel(7)),
            ),
        };
        for side in [left, right] {
            out.push((side * 32_767.0).clamp(-32_768.0, 32_767.0) as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Format, to_stereo};

    #[test]
    fn formats_convert_to_stereo_with_volume() {
        let full = [32_768; 8];
        let mono = Format::from_word(0).expect("mono");
        assert_eq!(
            to_stereo(mono, &1000i16.to_le_bytes(), &full),
            [999, 999],
            "mono plays on both sides (scaled by 32767/32768)"
        );
        let stereo = Format::from_word(4).expect("float stereo");
        let frame = [0.5f32.to_le_bytes(), (-2.0f32).to_le_bytes()].concat();
        let mut half = full;
        half[0] = 16_384;
        assert_eq!(to_stereo(stereo, &frame, &half), [8191, -32_768]);
        let eight = Format::from_word(6).expect("eight");
        assert_eq!((eight.channels(), eight.frame_bytes()), (8, 16));
        let mut frame = [0u8; 16];
        frame[4..6].copy_from_slice(&10_000i16.to_le_bytes());
        assert_eq!(
            to_stereo(eight, &frame, &full),
            [7070, 7070],
            "centre at -3 dB"
        );
        assert!(Format::from_word(8).is_none());
    }
}
