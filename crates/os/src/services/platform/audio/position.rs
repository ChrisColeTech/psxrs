//! How many frames a `waveOut` device has played, from its own position counter: the clock the
//! drift metric (`audio_out/port_use.rs`) compares with the host's. The device counts samples
//! (frames) in 32 bits, which wrap after about a day at 48 kHz; the count here does not.

use windows_sys::Win32::Media::Audio::{HWAVEOUT, waveOutGetPosition};
use windows_sys::Win32::Media::{MMTIME, TIME_SAMPLES};

const MMTIME_BYTES: u32 = size_of::<MMTIME>() as u32;

/// The frames played, carried past the counter's wrap.
#[derive(Default)]
pub(super) struct Position {
    last: u32,
    played: u64,
}

impl Position {
    /// Reads the device's position. `None`: the call failed or the device answered in another
    /// unit, so no drift is reported for this buffer.
    pub fn played(&mut self, device: HWAVEOUT) -> Option<u64> {
        let mut time = MMTIME {
            wType: TIME_SAMPLES,
            ..MMTIME::default()
        };
        // SAFETY: `device` is an open waveOut handle and `time` is a writable MMTIME whose
        // size is passed with it.
        let code = unsafe { waveOutGetPosition(device, &raw mut time, MMTIME_BYTES) };
        let unit = time.wType;
        if code != 0 || unit != TIME_SAMPLES {
            return None;
        }
        // SAFETY: with TIME_SAMPLES the union holds the sample count.
        let sample = unsafe { time.u.sample };
        Some(self.advance(sample))
    }

    fn advance(&mut self, sample: u32) -> u64 {
        self.played += u64::from(sample.wrapping_sub(self.last));
        self.last = sample;
        self.played
    }
}

#[cfg(test)]
mod tests {
    use super::Position;

    /// The count goes on past the device's 32-bit wrap.
    #[test]
    fn the_count_carries_past_the_wrap() {
        let mut position = Position::default();
        assert_eq!(position.advance(1_000), 1_000);
        assert_eq!(position.advance(u32::MAX - 9), u64::from(u32::MAX) - 9);
        assert_eq!(position.advance(10), u64::from(u32::MAX) + 11);
    }
}
