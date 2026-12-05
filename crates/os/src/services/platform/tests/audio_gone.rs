#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use super::{gone, host};
use crate::RegistryError;
use crate::audio_out::{AudioHost, AudioSink};

/// A device that opens or not, and whose writes answer from a script (then succeed).
struct Device {
    opens: bool,
    writes: Arc<Mutex<Vec<Result<(), RegistryError>>>>,
}

impl AudioHost for Device {
    fn open(&self, _rate: u32, _channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        match self.opens {
            true => Ok(Box::new(Writes(Arc::clone(&self.writes)))),
            false => Err(RegistryError::new(
                "host audio",
                "waveOutOpen",
                "MMRESULT 2",
            )),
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
    let vanished = RegistryError::new("host audio", "waveOutPrepareHeader", "MMRESULT 6");
    let vanishing = device(true, vec![Ok(()), Err(vanished)]);
    let mut sink = vanishing.open(48_000, 2).expect("device");
    for _ in 0..3 {
        sink.write(&samples).expect("played, then silent");
    }
}

/// Any other device error still stops the run, by name.
#[test]
fn other_device_errors_still_stop_the_run() {
    let broken = RegistryError::new("host audio", "waveOutWrite", "MMRESULT 11");
    assert!(!gone(&broken));
    let failing = device(true, vec![Err(broken)]);
    let mut sink = failing.open(48_000, 2).expect("device");
    let error = sink.write(&[0i16; 512]).expect_err("stops");
    assert_eq!(
        (error.import.as_str(), error.detail.as_str()),
        ("waveOutWrite", "MMRESULT 11")
    );
}
