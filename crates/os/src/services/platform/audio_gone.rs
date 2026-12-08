//! A machine whose audio device is missing or goes away during a run (a disconnected remote
//! session's endpoint comes and goes: ledger G49) does not stop the game: the port plays on
//! silently, taken at the rate a device would play it, and stderr says so once. Any other device
//! error still stops the run by name.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use windows_sys::Win32::Media::{MMSYSERR_BADDEVICEID, MMSYSERR_NODRIVER};

use crate::RegistryError;
use crate::audio_out::{AudioHost, AudioSink};

/// What `waveOut*` answers when there is no device (any more).
#[cfg(windows)]
const GONE: [u32; 2] = [MMSYSERR_BADDEVICEID, MMSYSERR_NODRIVER];
static SAID: AtomicBool = AtomicBool::new(false);

/// Whether a device error means that the device is not there.
#[cfg(windows)]
pub(crate) fn gone(error: &RegistryError) -> bool {
    error.kind == "host audio"
        && GONE
            .iter()
            .any(|code| error.detail == format!("MMRESULT {code}"))
}

/// Whether a device error means that the device is not there (macOS: the AudioQueue's
/// `kAudioQueueErr_InvalidDevice`).
#[cfg(target_os = "macos")]
pub(crate) fn gone(error: &RegistryError) -> bool {
    error.kind == "host audio"
        && error.detail == format!("OSStatus {}", super::audio_macos::INVALID_DEVICE)
}

fn say(error: &RegistryError) {
    if !SAID.swap(true, Ordering::Relaxed) {
        eprintln!(
            "audio is silent: the machine's audio device is not there ({} {}: {}); buffers \
             are taken at the rate a device would play them",
            error.kind, error.import, error.detail
        );
    }
}

struct Fallback {
    device: Option<Box<dyn AudioSink>>,
    silent: Option<Box<dyn AudioSink>>,
    format: (u32, u16),
}

impl Fallback {
    fn silent(&mut self) -> Result<&mut Box<dyn AudioSink>, RegistryError> {
        if self.silent.is_none() {
            let (rate, channels) = self.format;
            self.silent = Some(crate::silent_audio().open(rate, channels)?);
        }
        self.silent
            .as_mut()
            .ok_or_else(|| RegistryError::new("silent audio", "open", "not opened"))
    }
}

impl AudioSink for Fallback {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        self.write_cancellable(samples, &|| Ok(()))
    }

    fn write_cancellable(
        &mut self,
        samples: &[i16],
        running: &dyn Fn() -> Result<(), RegistryError>,
    ) -> Result<(), RegistryError> {
        if let Some(device) = &mut self.device {
            match device.write_cancellable(samples, running) {
                Err(error) if gone(&error) => {
                    say(&error);
                    self.device = None;
                }
                other => return other,
            }
        }
        self.silent()?.write_cancellable(samples, running)
    }
}

struct FallbackHost(Arc<dyn AudioHost>);

impl AudioHost for FallbackHost {
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        let device = match self.0.open(sample_rate, channels) {
            Ok(device) => Some(device),
            Err(error) if gone(&error) => {
                say(&error);
                None
            }
            Err(error) => return Err(error),
        };
        let mut sink = Fallback {
            device,
            silent: None,
            format: (sample_rate, channels),
        };
        if sink.device.is_none() {
            sink.silent()?;
        }
        Ok(Box::new(sink))
    }
}

/// `device`, playing on silently where it is not there.
pub(crate) fn host(device: Arc<dyn AudioHost>) -> Arc<dyn AudioHost> {
    Arc::new(FallbackHost(device))
}

#[cfg(test)]
#[path = "tests/audio_gone.rs"]
mod tests;
