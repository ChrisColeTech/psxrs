//! The Windows audio sink: one `waveOut` device per port, fed 16-bit PCM. A write returns
//! while at most `depth` buffers are waiting, and otherwise waits for the device to finish
//! one, so a caller is paced at the rate the device plays.

mod position;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use position::Position;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::Audio::{
    CALLBACK_EVENT, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE,
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::RegistryError;
use crate::audio_out::usage::Device;
use crate::audio_out::{AudioHost, AudioSink, depth};

/// How long one wait for the device lasts before the queue is looked at again.
const WAIT_MILLISECONDS: u32 = 100;
const BITS_PER_SAMPLE: u16 = 16;
const HEADER_BYTES: u32 = size_of::<WAVEHDR>() as u32;

fn failed(call: &'static str, code: u32) -> RegistryError {
    RegistryError::new("host audio", call, format!("MMRESULT {code}"))
}

/// A buffer the device holds: its header and samples stay at one address until it is done.
struct Block {
    header: WAVEHDR,
    samples: Vec<i16>,
}

struct WaveOut {
    device: HWAVEOUT,
    event: HANDLE,
    queued: VecDeque<Box<Block>>,
    channels: u16,
    usage: Device,
    opened: Instant,
    position: Position,
}

// SAFETY: the device and event handles are owned by this value alone and Windows allows
// their use from any thread; the blocks' pointers point into heap memory the value owns.
unsafe impl Send for WaveOut {}

impl WaveOut {
    fn open(sample_rate: u32, channels: u16) -> Result<Self, RegistryError> {
        let block_align = channels * (BITS_PER_SAMPLE / 8);
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: channels,
            nSamplesPerSec: sample_rate,
            nAvgBytesPerSec: sample_rate * u32::from(block_align),
            nBlockAlign: block_align,
            wBitsPerSample: BITS_PER_SAMPLE,
            cbSize: 0,
        };
        // SAFETY: no attributes, no name; the result is checked below.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        if event.is_null() {
            let error = std::io::Error::last_os_error().to_string();
            return Err(RegistryError::new("host audio", "CreateEventW", error));
        }
        let mut device: HWAVEOUT = std::ptr::null_mut();
        // SAFETY: `device` and `format` are valid for the call; with CALLBACK_EVENT the
        // callback argument is the event handle, which outlives the device (see `Drop`).
        let code = unsafe {
            waveOutOpen(
                &mut device,
                WAVE_MAPPER,
                &format,
                event as usize,
                0,
                CALLBACK_EVENT,
            )
        };
        if code != 0 {
            // SAFETY: the event was created above and nothing else holds it.
            unsafe { CloseHandle(event) };
            return Err(failed("waveOutOpen", code));
        }
        Ok(Self {
            device,
            event,
            queued: VecDeque::new(),
            channels,
            usage: Device::opened(channels, sample_rate),
            opened: Instant::now(),
            position: Position::default(),
        })
    }

    /// Releases the buffers the device has finished, oldest first.
    fn reap(&mut self) {
        while let Some(block) = self.queued.front_mut() {
            // SAFETY: the header is a live WAVEHDR; the driver sets its flags from another
            // thread, so the read is volatile.
            let flags = unsafe { std::ptr::read_volatile(&raw const block.header.dwFlags) };
            if flags & WHDR_DONE == 0 {
                return;
            }
            // SAFETY: the header was prepared for this device and the device is done with it.
            unsafe { waveOutUnprepareHeader(self.device, &raw mut block.header, HEADER_BYTES) };
            self.queued.pop_front();
        }
    }
}

impl AudioSink for WaveOut {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        self.write_cancellable(samples, &|| Ok(()))
    }

    fn write_cancellable(
        &mut self,
        samples: &[i16],
        running: &dyn Fn() -> Result<(), RegistryError>,
    ) -> Result<(), RegistryError> {
        running()?;
        // SAFETY: WAVEHDR is plain data (integers and pointers); all zero is a valid start.
        let header: WAVEHDR = unsafe { std::mem::zeroed() };
        let mut block = Box::new(Block {
            header,
            samples: samples.to_vec(),
        });
        block.header.lpData = block.samples.as_mut_ptr().cast();
        block.header.dwBufferLength = u32::try_from(size_of_val(samples))
            .map_err(|_| RegistryError::new("host audio", "buffer", "over 4 GiB"))?;
        // SAFETY: the header and the samples it points to live in `block`, which is kept in
        // `queued` at a fixed heap address until the device reports it done.
        let code =
            unsafe { waveOutPrepareHeader(self.device, &raw mut block.header, HEADER_BYTES) };
        if code != 0 {
            return Err(failed("waveOutPrepareHeader", code));
        }
        self.reap();
        let played = self.position.played(self.device);
        let now = self.opened.elapsed();
        self.usage.given(samples, self.queued.len(), now, played);
        // SAFETY: as above; the header was just prepared for this device.
        let code = unsafe { waveOutWrite(self.device, &raw mut block.header, HEADER_BYTES) };
        if code != 0 {
            return Err(failed("waveOutWrite", code));
        }
        self.queued.push_back(block);
        let depth = depth(samples.len() / usize::from(self.channels).max(1));
        loop {
            running()?;
            self.reap();
            if self.queued.len() <= depth {
                return Ok(());
            }
            // SAFETY: the event handle is open for the life of `self`.
            unsafe { WaitForSingleObject(self.event, WAIT_MILLISECONDS) };
        }
    }
}

impl Drop for WaveOut {
    fn drop(&mut self) {
        // SAFETY: the device is open; a reset returns every queued buffer as done, after
        // which each is unprepared before its memory is freed, then the handles are closed.
        unsafe {
            waveOutReset(self.device);
            for block in &mut self.queued {
                waveOutUnprepareHeader(self.device, &raw mut block.header, HEADER_BYTES);
            }
            waveOutClose(self.device);
            CloseHandle(self.event);
        }
    }
}

struct WaveOutHost;

impl AudioHost for WaveOutHost {
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        Ok(Box::new(WaveOut::open(sample_rate, channels)?))
    }
}

/// The default audio device of this machine.
pub(crate) fn host() -> Arc<dyn AudioHost> {
    Arc::new(WaveOutHost)
}

#[cfg(test)]
#[path = "tests/audio.rs"]
mod tests;
