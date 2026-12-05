//! What every codec instance shares: the job result flags, a decode's outcome, the PCM
//! encodings an instance asks for, and the decoder interface the job runner drives.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/decoder.rs` (result flags, instance flag bits
//! 0-6 channels and 7-9 encoding).

use crate::RegistryError;

pub(super) const NOT_INITIALIZED: u32 = 0x1;
pub(super) const INVALID_DATA: u32 = 0x2;
pub(super) const INVALID_PARAMETER: u32 = 0x4;
pub(super) const PARTIAL_INPUT: u32 = 0x8;
pub(super) const NOT_ENOUGH_ROOM: u32 = 0x10;
pub(super) const TOO_MANY_CHANNELS: u32 = 0x40;
pub(super) const CODEC_ERROR: u32 = 0x4000_0000;
pub(super) const FATAL: u32 = 0x8000_0000;

/// What one job did: the result word, the codec's own code, and the stream counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Outcome {
    pub result: u32,
    pub internal: u32,
    pub consumed: usize,
    pub written: usize,
    pub frames: u32,
    /// Samples a channel decoded since the instance's last reset.
    pub total: u64,
}

impl Outcome {
    pub fn failed(result: u32) -> Self {
        Self {
            result,
            ..Self::default()
        }
    }
}

/// The sample encoding of an instance's PCM (instance flags bits 7-9).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Encoding {
    S16,
    S32,
    Float,
}

impl Encoding {
    pub fn of_flags(flags: u64) -> Option<Self> {
        match (flags >> 7) & 7 {
            0 => Some(Self::S16),
            1 => Some(Self::S32),
            2 => Some(Self::Float),
            _ => None,
        }
    }

    pub fn bytes(self) -> usize {
        match self {
            Self::S16 => 2,
            Self::S32 | Self::Float => 4,
        }
    }

    /// Writes `samples` into `out` (exactly `samples.len() * bytes()` long).
    pub fn write(self, samples: &[f32], out: &mut [u8]) {
        match self {
            Self::S16 => {
                for (bytes, sample) in out.as_chunks_mut::<2>().0.iter_mut().zip(samples) {
                    let value = (sample * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
                    *bytes = value.to_le_bytes();
                }
            }
            Self::S32 => {
                for (bytes, sample) in out.as_chunks_mut::<4>().0.iter_mut().zip(samples) {
                    let scaled = (f64::from(*sample) * 2_147_483_648.0).round();
                    let value = scaled.clamp(-2_147_483_648.0, 2_147_483_647.0) as i32;
                    *bytes = value.to_le_bytes();
                }
            }
            Self::Float => {
                for (bytes, sample) in out.as_chunks_mut::<4>().0.iter_mut().zip(samples) {
                    *bytes = sample.to_le_bytes();
                }
            }
        }
    }
}

/// One codec instance's decoder. A host failure (no decoder, a form psxrs does not decode)
/// is `Err` and stops the run by name; the title's own data errors are result flags.
pub(super) trait StreamDecoder: Send {
    /// The codec's initialization parameters (`sceAjmBatchJobInitialize`).
    fn initialize(&mut self, params: &[u8]) -> Result<Outcome, RegistryError>;

    /// Back to the stream's start (`sceAjmBatchJobClearContext`).
    fn reset(&mut self);

    /// Decodes from `input` into `output`: one frame, or as many as fit when `multiple`.
    fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple: bool,
    ) -> Result<Outcome, RegistryError>;
}
