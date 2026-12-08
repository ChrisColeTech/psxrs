//! The AudioQueue sink: one queue per port, buffers reused as the device finishes them, and a
//! write that returns once the queue has room (at most `depth` buffers still playing).

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::ffi::{
    AudioQueueAllocateBuffer, AudioQueueBufferRef, AudioQueueDispose, AudioQueueEnqueueBuffer,
    AudioQueueNewOutput, AudioQueueRef, AudioQueueStart, AudioQueueStop, failed, pcm_format,
};
use crate::RegistryError;
use crate::audio_out::usage::Device;
use crate::audio_out::{AudioSink, depth};

const WAIT: Duration = Duration::from_millis(10);

/// The outstanding buffers, and the buffers a done callback returned for reuse.
struct State {
    outstanding: usize,
    free: VecDeque<AudioQueueBufferRef>,
}

struct SinkInfo {
    state: Mutex<State>,
    room: Condvar,
}

fn poison() -> RegistryError {
    RegistryError::new("host audio", "state", "lock poisoned")
}

impl SinkInfo {
    fn state(&self) -> Result<MutexGuard<'_, State>, RegistryError> {
        self.state.lock().map_err(|_| poison())
    }
}

unsafe extern "C" fn output_callback(
    user_data: *mut c_void,
    _queue: AudioQueueRef,
    buffer: AudioQueueBufferRef,
) {
    // SAFETY: `user_data` is the `SinkInfo` the queue was opened with, kept alive by the sink for
    // the queue's life, and `AudioQueueDispose(true)` is called before it is dropped.
    let info = unsafe { &*(user_data.cast::<SinkInfo>()) };
    let mut state = match info.state.lock() {
        Ok(state) => state,
        Err(poisoned) => poisoned.into_inner(),
    };
    state.outstanding = state.outstanding.saturating_sub(1);
    state.free.push_back(buffer);
    drop(state);
    info.room.notify_one();
}

pub(crate) struct AudioQueueSink {
    queue: AudioQueueRef,
    info: Box<SinkInfo>,
    channels: u16,
    usage: Device,
    opened: Instant,
}

// SAFETY: the queue handle is owned here and CoreAudio documents its use from any thread; the
// `SinkInfo` is guarded by its mutex and dropped only after the queue is disposed.
unsafe impl Send for AudioQueueSink {}

impl AudioQueueSink {
    pub(crate) fn open(sample_rate: u32, channels: u16) -> Result<Self, RegistryError> {
        let format = pcm_format(sample_rate, channels);
        let info = Box::new(SinkInfo {
            state: Mutex::new(State {
                outstanding: 0,
                free: VecDeque::new(),
            }),
            room: Condvar::new(),
        });
        let user_data = (&*info as *const SinkInfo).cast_mut().cast::<c_void>();
        let mut queue: AudioQueueRef = std::ptr::null_mut();
        // SAFETY: `format` and `queue` are live for the call; the callback and its user data
        // outlive the queue (the queue is disposed before `info` is dropped); a null run loop
        // runs the callback on AudioToolbox's own thread.
        let code = unsafe {
            AudioQueueNewOutput(
                &format,
                Some(output_callback),
                user_data,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                &mut queue,
            )
        };
        if code != 0 {
            return Err(failed("AudioQueueNewOutput", code));
        }
        // SAFETY: the queue is the one just created, and the start time is null (now).
        let code = unsafe { AudioQueueStart(queue, std::ptr::null()) };
        if code != 0 {
            // SAFETY: the queue was created above; dispose before returning the error.
            unsafe { AudioQueueDispose(queue, 1) };
            return Err(failed("AudioQueueStart", code));
        }
        Ok(Self {
            queue,
            info,
            channels,
            usage: Device::opened(channels, sample_rate),
            opened: Instant::now(),
        })
    }

    fn buffer(&mut self, bytes: u32) -> Result<AudioQueueBufferRef, RegistryError> {
        let reused = {
            let mut state = self.info.state()?;
            let at = state.free.iter().position(|buffer| {
                // SAFETY: buffers in the pool are live AudioQueueBuffers the queue owns.
                unsafe { (**buffer).data_bytes_capacity >= bytes }
            });
            at.and_then(|at| state.free.remove(at))
        };
        if let Some(buffer) = reused {
            return Ok(buffer);
        }
        let mut buffer: AudioQueueBufferRef = std::ptr::null_mut();
        // SAFETY: `buffer` is writable for the call; the queue owns the returned buffer.
        let code = unsafe { AudioQueueAllocateBuffer(self.queue, bytes, &mut buffer) };
        if code != 0 || buffer.is_null() {
            return Err(failed("AudioQueueAllocateBuffer", code));
        }
        Ok(buffer)
    }
}

impl AudioSink for AudioQueueSink {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        self.write_cancellable(samples, &|| Ok(()))
    }

    fn write_cancellable(
        &mut self,
        samples: &[i16],
        running: &dyn Fn() -> Result<(), RegistryError>,
    ) -> Result<(), RegistryError> {
        running()?;
        let bytes = samples.len() * 2;
        let buffer = self.buffer(bytes as u32)?;
        // SAFETY: `buffer.data` holds `bytes` writable bytes for the buffer's lifetime; the
        // samples and their byte length match the queue's interleaved PCM format.
        unsafe {
            std::ptr::copy_nonoverlapping(
                samples.as_ptr().cast::<u8>(),
                (*buffer).data.cast::<u8>(),
                bytes,
            );
            (*buffer).data_byte_size = bytes as u32;
        }
        let waiting = {
            let mut state = self.info.state()?;
            let waiting = state.outstanding;
            state.outstanding += 1;
            waiting
        };
        self.usage
            .given(samples, waiting, self.opened.elapsed(), None);
        // SAFETY: the queue and its buffer are live; the buffer carries PCM and needs no packet
        // descriptions (linear PCM has one frame per packet).
        let code = unsafe { AudioQueueEnqueueBuffer(self.queue, buffer, 0, std::ptr::null()) };
        if code != 0 {
            return Err(failed("AudioQueueEnqueueBuffer", code));
        }
        let frames = samples.len() / usize::from(self.channels).max(1);
        let depth = depth(frames);
        let mut guard = self.info.state()?;
        while guard.outstanding > depth {
            running()?;
            let (next, _) = self
                .info
                .room
                .wait_timeout(guard, WAIT)
                .map_err(|_| poison())?;
            guard = next;
        }
        Ok(())
    }
}

impl Drop for AudioQueueSink {
    fn drop(&mut self) {
        // SAFETY: the queue is live; stop (immediate) then dispose (immediate) before `info` is
        // dropped, so the callback never runs against freed memory.
        unsafe {
            AudioQueueStop(self.queue, 1);
            AudioQueueDispose(self.queue, 1);
        }
    }
}
