//! The host's audio device as an AudioOut sink: one wave-out device per port (the system mixes
//! them), opened when the title opens the port.

use std::sync::Arc;

use crate::audio_out::{AudioOpener, AudioSink};
use crate::services::platform::audio::AudioDevice;

impl AudioSink for AudioDevice {
    fn play(&mut self, stereo: &[i16]) -> Result<(), String> {
        AudioDevice::play(self, stereo)
    }
}

/// The opener a run uses: the default output device of the host.
pub fn host_audio() -> AudioOpener {
    Arc::new(|sample_rate| {
        AudioDevice::open(sample_rate).map(|device| Box::new(device) as Box<dyn AudioSink>)
    })
}
