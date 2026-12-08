#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use super::{gone, host};
use crate::RegistryError;
use crate::audio_out::{AudioHost, AudioSink};

/// The error a missing device raises at open (Windows: `MMSYSERR_BADDEVICEID`).
#[cfg(windows)]
fn missing(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("MMRESULT {}", 2))
}

/// The error a vanished device raises mid-run (Windows: `MMSYSERR_NODRIVER`).
#[cfg(windows)]
fn vanished(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("MMRESULT {}", 6))
}

/// Any other device error (Windows: `MMSYSERR_INVALPARAM`).
#[cfg(windows)]
fn other(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("MMRESULT {}", 11))
}

/// The error a missing device raises (macOS: `kAudioQueueErr_InvalidDevice`).
#[cfg(target_os = "macos")]
fn missing(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("OSStatus {}", -66_680))
}

/// The error a vanished device raises mid-run (macOS: the same code).
#[cfg(target_os = "macos")]
fn vanished(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("OSStatus {}", -66_680))
}

/// Any other device error (macOS: `kAudioQueueErr_InvalidParameter`).
#[cfg(target_os = "macos")]
fn other(call: &'static str) -> RegistryError {
    RegistryError::new("host audio", call, format!("OSStatus {}", -66_682))
}

/// A device that opens or not, and whose writes answer from a script (then succeed).
struct Device {
    opens: bool,
    writes: Arc<Mutex<Vec<Result<(), RegistryError>>>>,
}

impl AudioHost for Device {
    fn open(&self, _rate: u32, _channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        match self.opens {
            true => Ok(Box::new(Writes(Arc::clone(&self.writes)))),
            false => Err(missing("open")),
        }
    }
}

struct Writes(Arc<Mutex<Vec<Result<(), RegistryError>>>>);

impl AudioSink for Writes {
    fn write(&mut self, _samples: &[i16]) -> Result<(), RegistryError> {
        let mut script = self.0.lock().expect("script");
        if script.is_empty() {
            Ok(())
        } else {
            script.remove(0)
        }
    }
}

fn device(opens: bool, writes: Vec<Result<(), RegistryError>>) -> Arc<dyn AudioHost> {
    let writes = Arc::new(Mutex::new(writes));
    host(Arc::new(Device { opens, writes }))
}

/// G49: no device at open, or a device that goes away mid-run, plays on silently.
#[test]
fn a_missing_or_vanished_device_plays_on_silently() {
    let samples = [0i16; 512];
    let none = device(false, Vec::new());
    let mut sink = none.open(48_000, 2).expect("silent sink");
    sink.write(&samples).expect("silent write");
    let vanishing = device(true, vec![Ok(()), Err(vanished("write"))]);
    let mut sink = vanishing.open(48_000, 2).expect("device");
    for _ in 0..3 {
        sink.write(&samples).expect("played, then silent");
    }
}

/// Any other device error still stops the run, by name.
#[test]
fn other_device_errors_still_stop_the_run() {
    let broken = other("write");
    assert!(!gone(&broken));
    let failing = device(true, vec![Err(broken.clone())]);
    let mut sink = failing.open(48_000, 2).expect("device");
    let error = sink.write(&[0i16; 512]).expect_err("stops");
    assert_eq!(error, broken);
}
