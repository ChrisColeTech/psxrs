//! The host's audio output for one AudioOut port: a 48 kHz, 16-bit stereo wave-out device with
//! two buffers in rotation. `play` hands one buffer of frames to the device and returns when the
//! other buffer can be refilled, so a caller that plays buffer after buffer runs at the device's
//! rate, as `sceAudioOutOutput` does on the console.

#[cfg(windows)]
mod device {
    use std::time::Duration;

    use windows_sys::Win32::Media::Audio::{
        HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, WHDR_PREPARED,
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
        waveOutWrite,
    };

    const HEADER_BYTES: u32 = std::mem::size_of::<WAVEHDR>() as u32;
    const POLL: Duration = Duration::from_millis(1);

    struct Slot {
        header: Box<WAVEHDR>,
        samples: Vec<i16>,
    }

    pub(crate) struct AudioDevice {
        handle: HWAVEOUT,
        slots: [Slot; 2],
        next: usize,
    }

    // SAFETY: the device handle and its headers are used only through `&mut self`.
    unsafe impl Send for AudioDevice {}

    impl AudioDevice {
        pub(crate) fn open(sample_rate: u32) -> Result<Self, String> {
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 2,
                nSamplesPerSec: sample_rate,
                nAvgBytesPerSec: sample_rate * 4,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut handle: HWAVEOUT = std::ptr::null_mut();
            // SAFETY: `handle` and `format` are valid for the call; no callback is installed.
            let code = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, 0) };
            if code != 0 {
                return Err(format!("waveOutOpen failed with code {code}"));
            }
            let slot = || Slot {
                // SAFETY: an all-zero WAVEHDR is the documented initial state.
                header: Box::new(unsafe { std::mem::zeroed() }),
                samples: Vec::new(),
            };
            Ok(Self {
                handle,
                slots: [slot(), slot()],
                next: 0,
            })
        }

        /// Queues interleaved stereo frames; blocks while the buffer it reuses still plays.
        pub(crate) fn play(&mut self, stereo: &[i16]) -> Result<(), String> {
            let handle = self.handle;
            let slot = &mut self.slots[self.next];
            self.next ^= 1;
            let header: *mut WAVEHDR = &mut *slot.header;
            // SAFETY: the header is boxed (its address is stable) and stays alive, with the
            // samples it points at, until it is unprepared here or in Drop after a reset; the
            // device only reads the samples.
            unsafe {
                if (*header).dwFlags & WHDR_PREPARED != 0 {
                    while std::ptr::read_volatile(&raw const (*header).dwFlags) & WHDR_DONE == 0 {
                        std::thread::sleep(POLL);
                    }
                    waveOutUnprepareHeader(handle, header, HEADER_BYTES);
                }
                slot.samples.clear();
                slot.samples.extend_from_slice(stereo);
                *header = std::mem::zeroed();
                (*header).lpData = slot.samples.as_mut_ptr().cast();
                (*header).dwBufferLength = (slot.samples.len() * 2) as u32;
                let code = match waveOutPrepareHeader(handle, header, HEADER_BYTES) {
                    0 => waveOutWrite(handle, header, HEADER_BYTES),
                    code => code,
                };
                if code != 0 {
                    return Err(format!("wave-out write failed with code {code}"));
                }
            }
            Ok(())
        }
    }

    impl Drop for AudioDevice {
        fn drop(&mut self) {
            // SAFETY: reset returns every queued header, after which they may be unprepared and
            // the device closed; the boxes outlive these calls.
            unsafe {
                waveOutReset(self.handle);
                for slot in &mut self.slots {
                    waveOutUnprepareHeader(self.handle, &mut *slot.header, HEADER_BYTES);
                }
                waveOutClose(self.handle);
            }
        }
    }
}

#[cfg(windows)]
pub(crate) use device::AudioDevice;

#[cfg(not(windows))]
pub(crate) struct AudioDevice;

#[cfg(not(windows))]
impl AudioDevice {
    pub(crate) fn open(_sample_rate: u32) -> Result<Self, String> {
        Err("audio output is implemented for Windows only".to_owned())
    }

    pub(crate) fn play(&mut self, _stereo: &[i16]) -> Result<(), String> {
        Err("audio output is implemented for Windows only".to_owned())
    }
}
