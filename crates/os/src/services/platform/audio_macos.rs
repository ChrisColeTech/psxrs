//! The macOS audio sink: one AudioQueue (CoreAudio/AudioToolbox) per port, fed 16-bit
//! interleaved PCM. A write enqueues a buffer, then waits until at most `depth` buffers are
//! still with the device, so a caller is paced at the rate the device plays — the same contract
//! as the Windows `waveOut` sink (`audio.rs`). A machine without an output device sees
//! `kAudioQueueErr_InvalidDevice` and plays on silently (`audio_gone.rs` reuses the contract).

mod ffi;
mod sink;

use std::sync::Arc;

use crate::RegistryError;
use crate::audio_out::{AudioHost, AudioSink};

pub(crate) use ffi::{INVALID_DEVICE, audio_output_present};

struct QueueHost;

impl AudioHost for QueueHost {
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        Ok(Box::new(sink::AudioQueueSink::open(sample_rate, channels)?))
    }
}

/// The default audio device of this machine.
pub(crate) fn host() -> Arc<dyn AudioHost> {
    Arc::new(QueueHost)
}

#[cfg(test)]
#[path = "tests/audio_macos.rs"]
mod tests;
