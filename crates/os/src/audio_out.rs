//! `libSceAudioOut`'s model: port formats, the host sink boundary, and the conversion of a
//! guest buffer to what a sink takes. Values are reference-matched: shadPS4
//! `core/libraries/audio/audioout.{h,cpp}` and `audioout_error.h` (docs/waves/X8.md).

pub(crate) mod audio_out2;
pub(crate) mod port_use;
pub(crate) mod silent;
pub(crate) mod usage;

use crate::RegistryError;

/// Buffers that may wait in the device before a write blocks, and how many frames may when
/// that is more. The device says that buffers are done a few at a time: with only two of the
/// shortest (256 frames, 5.3 ms) waiting, it played for 40% of the time and was idle between.
const QUEUE_DEPTH: usize = 2;
const QUEUE_FRAMES: usize = 2048;

/// How many buffers of `frames` may wait.
pub(crate) fn depth(frames: usize) -> usize {
    (QUEUE_FRAMES / frames.max(1)).max(QUEUE_DEPTH)
}

pub(crate) const INVALID_PORT: u64 = 0x8026_0003;
pub(crate) const INVALID_POINTER: u64 = 0x8026_0004;
pub(crate) const PORT_FULL: u64 = 0x8026_0005;
pub(crate) const INVALID_SIZE: u64 = 0x8026_0006;
pub(crate) const INVALID_FORMAT: u64 = 0x8026_0007;
pub(crate) const INVALID_SAMPLE_FREQ: u64 = 0x8026_0008;
pub(crate) const INVALID_PORT_TYPE: u64 = 0x8026_000a;
pub(crate) const ALREADY_INIT: u64 = 0x8026_000e;
pub(crate) const NOT_INIT: u64 = 0x8026_000f;

pub(crate) const PORTS: usize = 22;
pub(crate) const SAMPLE_RATE: u32 = 48_000;
/// Buffer lengths in frames a port may be opened with.
pub(crate) const LENGTHS: [u64; 8] = [256, 512, 768, 1024, 1280, 1536, 1792, 2048];
/// Unity volume.
pub const VOLUME_0DB: i32 = 32_768;
/// Port types: main, BGM, voice, personal, pad speaker, then the two special ones.
const PORT_TYPES: [u64; 7] = [0, 1, 2, 3, 4, 126, 127];
const FORMAT_LAST: u64 = 7;
const ATTRIBUTE_LAST: u64 = 2;
const FORMAT_BITS: u64 = 0xff;
const ATTRIBUTE_SHIFT: u32 = 16;
const ATTRIBUTE_BITS: u64 = 0xf;

/// Where a port's audio goes on the host.
pub trait AudioHost: Send + Sync {
    /// Opens a 16-bit PCM stream.
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError>;
}

pub trait AudioSink: Send {
    /// Queues interleaved samples, and returns once the device has room for the next buffer:
    /// this wait is what paces a title's audio thread.
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError>;

    /// Blocking device sinks check this lifecycle guard while waiting for room. Simple sinks
    /// need only the default, which preserves their existing write contract.
    fn write_cancellable(
        &mut self,
        samples: &[i16],
        running: &dyn Fn() -> Result<(), RegistryError>,
    ) -> Result<(), RegistryError> {
        running()?;
        self.write(samples)
    }
}

/// How a port's buffer is laid out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Format {
    pub channels: u16,
    pub float: bool,
}

impl Format {
    pub fn sample_bytes(self) -> usize {
        if self.float { 4 } else { 2 }
    }
}

/// What `sceAudioOutOpen`'s arguments ask for, or the console error they earn. Formats 2/5/6/7
/// are the eight-channel ones (`S16_8CH`, `Float_8CH`, `S16_8CH_Std`, `Float_8CH_Std`); the
/// console's default 8-channel layout plays as eight interleaved channels.
/// reference-matched: shadPS4 `audio/audioout.h` (`OrbisAudioOutParamFormat`).
pub(crate) fn requested(port_type: u64, frames: u64, rate: u64, param: u64) -> Result<Format, u64> {
    if !PORT_TYPES.contains(&port_type) {
        return Err(INVALID_PORT_TYPE);
    }
    if rate != u64::from(SAMPLE_RATE) {
        return Err(INVALID_SAMPLE_FREQ);
    }
    if !LENGTHS.contains(&frames) {
        return Err(INVALID_SIZE);
    }
    let (format, attribute) = (
        param & FORMAT_BITS,
        (param >> ATTRIBUTE_SHIFT) & ATTRIBUTE_BITS,
    );
    if format > FORMAT_LAST || attribute > ATTRIBUTE_LAST {
        return Err(INVALID_FORMAT);
    }
    Ok(match format {
        0 => Format {
            channels: 1,
            float: false,
        },
        1 => Format {
            channels: 2,
            float: false,
        },
        2 | 6 => Format {
            channels: 8,
            float: false,
        },
        3 => Format {
            channels: 1,
            float: true,
        },
        4 => Format {
            channels: 2,
            float: true,
        },
        _ => Format {
            channels: 8,
            float: true,
        },
    })
}

/// A guest buffer as 16-bit samples with each channel's volume applied.
pub(crate) fn to_pcm(format: Format, volume: &[i32], guest: &[u8]) -> Vec<i16> {
    let channels = usize::from(format.channels);
    let scale = |sample: f64, channel: usize| {
        let gain = f64::from(volume.get(channel).copied().unwrap_or(VOLUME_0DB));
        let scaled = sample * gain / f64::from(VOLUME_0DB);
        scaled.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
    };
    if format.float {
        let (samples, _) = guest.as_chunks::<4>();
        return samples
            .iter()
            .enumerate()
            .map(|(index, bytes)| {
                let value = f64::from(f32::from_le_bytes(*bytes)).clamp(-1.0, 1.0);
                scale(value * f64::from(i16::MAX), index % channels)
            })
            .collect();
    }
    let (samples, _) = guest.as_chunks::<2>();
    samples
        .iter()
        .enumerate()
        .map(|(index, bytes)| scale(f64::from(i16::from_le_bytes(*bytes)), index % channels))
        .collect()
}
