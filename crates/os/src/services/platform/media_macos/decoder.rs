//! The `MediaHost`/`MediaDecoder` over the adapter: open a movie, lay its streams out, and pull
//! decoded pictures and PCM through the C entry points in `ffi`.

use std::ffi::c_char;
use std::sync::Arc;

use super::ffi::{self, AUDIO, BlockC, ERROR_BYTES, FrameC, StreamC, VIDEO, failed, message};
use crate::RegistryError;
use crate::av_player::{
    AudioBlock, MediaDecoder, MediaHost, MediaStream, OpenError, StreamKind, VideoFrame,
};

fn stream(raw: &StreamC) -> MediaStream {
    MediaStream {
        kind: match raw.kind {
            VIDEO => StreamKind::Video,
            AUDIO => StreamKind::Audio,
            _ => StreamKind::Other,
        },
        width: raw.width,
        height: raw.height,
        frame_rate: raw.frame_rate,
        pixel_aspect: raw.pixel_aspect,
        channels: raw.channels,
        sample_rate: raw.sample_rate,
        duration_ms: raw.duration_ms,
        language: raw.language,
    }
}

struct Decoder {
    handle: *mut std::ffi::c_void,
    streams: Vec<MediaStream>,
}

// SAFETY: the adapter's decoder is driven from one thread at a time under the player's lock, and
// every pointer it returns is copied before the next call, so nothing is shared across threads.
unsafe impl Send for Decoder {}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: the handle is live and owned here; close frees the adapter's state.
        unsafe { ffi::psxrs_media_close(self.handle) };
    }
}

impl MediaDecoder for Decoder {
    fn streams(&self) -> &[MediaStream] {
        &self.streams
    }

    fn select(&mut self, stream: usize) -> Result<(), RegistryError> {
        let mut buffer = [0 as c_char; ERROR_BYTES];
        // SAFETY: the handle is live; the adapter writes a bounded message into `buffer`.
        let code = unsafe {
            ffi::psxrs_media_select(self.handle, stream, buffer.as_mut_ptr(), ERROR_BYTES)
        };
        if code == 0 {
            Ok(())
        } else {
            Err(failed("select", message(&buffer)))
        }
    }

    fn video(&mut self, stream: usize) -> Result<Option<VideoFrame>, RegistryError> {
        let mut buffer = [0 as c_char; ERROR_BYTES];
        let mut desc = FrameC::default();
        let mut nv12: *const u8 = std::ptr::null();
        // SAFETY: the handle and descriptor are live; the adapter writes them and the pointer.
        let code = unsafe {
            ffi::psxrs_media_video(
                self.handle,
                stream,
                &mut desc,
                &mut nv12,
                buffer.as_mut_ptr(),
                ERROR_BYTES,
            )
        };
        match code {
            0 => {
                let (width, height) = (desc.width as usize, desc.height as usize);
                let bytes = width * height + (width + (width & 1)) * height.div_ceil(2);
                // SAFETY: the pointer holds `bytes` until the next call on this decoder.
                let nv12 = unsafe { std::slice::from_raw_parts(nv12, bytes) }.to_vec();
                Ok(Some(VideoFrame {
                    width: desc.width,
                    height: desc.height,
                    timestamp_us: desc.timestamp_us,
                    full_range: desc.full_range != 0,
                    nv12,
                }))
            }
            1 => Ok(None),
            _ => Err(failed("video", message(&buffer))),
        }
    }

    fn audio(&mut self, stream: usize) -> Result<Option<AudioBlock>, RegistryError> {
        let mut buffer = [0 as c_char; ERROR_BYTES];
        let mut desc = BlockC::default();
        let mut samples: *const i16 = std::ptr::null();
        // SAFETY: the handle and descriptor are live; the adapter writes them and the pointer.
        let code = unsafe {
            ffi::psxrs_media_audio(
                self.handle,
                stream,
                &mut desc,
                &mut samples,
                buffer.as_mut_ptr(),
                ERROR_BYTES,
            )
        };
        match code {
            0 => {
                // SAFETY: the pointer holds `desc.samples` samples until the next call.
                let pcm =
                    unsafe { std::slice::from_raw_parts(samples, desc.samples as usize) }.to_vec();
                Ok(Some(AudioBlock {
                    timestamp_us: desc.timestamp_us,
                    samples: pcm,
                }))
            }
            1 => Ok(None),
            _ => Err(failed("audio", message(&buffer))),
        }
    }

    fn rewind(&mut self) -> Result<(), RegistryError> {
        let mut buffer = [0 as c_char; ERROR_BYTES];
        // SAFETY: the handle is live; the adapter writes a bounded message into `buffer`.
        let code =
            unsafe { ffi::psxrs_media_rewind(self.handle, buffer.as_mut_ptr(), ERROR_BYTES) };
        if code == 0 {
            Ok(())
        } else {
            Err(failed("rewind", message(&buffer)))
        }
    }
}

struct AvFoundation;

impl MediaHost for AvFoundation {
    fn open(&self, bytes: Vec<u8>) -> Result<Box<dyn MediaDecoder>, OpenError> {
        let mut buffer = [0 as c_char; ERROR_BYTES];
        let mut unsupported: std::ffi::c_int = 0;
        // SAFETY: `bytes` is read for the call's duration; the adapter copies it before returning.
        let handle = unsafe {
            ffi::psxrs_media_open(
                bytes.as_ptr(),
                bytes.len(),
                &mut unsupported,
                buffer.as_mut_ptr(),
                ERROR_BYTES,
            )
        };
        if handle.is_null() {
            let detail = message(&buffer);
            return if unsupported != 0 {
                Err(OpenError::Unsupported(detail))
            } else {
                Err(OpenError::Host(failed("open", detail)))
            };
        }
        // SAFETY: the handle is live; a null table just returns the count.
        let count = unsafe { ffi::psxrs_media_streams(handle, std::ptr::null_mut(), 0) };
        let count = usize::try_from(count).map_err(|_| {
            OpenError::Host(failed("streams", "a negative stream count".to_owned()))
        })?;
        let mut raw = vec![StreamC::default(); count];
        // SAFETY: `raw` holds room for `count` streams; the adapter fills them.
        let written = unsafe { ffi::psxrs_media_streams(handle, raw.as_mut_ptr(), count) };
        if usize::try_from(written).ok() != Some(count) {
            // SAFETY: the handle is live and owned here.
            unsafe { ffi::psxrs_media_close(handle) };
            return Err(OpenError::Host(failed(
                "streams",
                "the adapter changed its stream count".to_owned(),
            )));
        }
        let streams = raw.iter().map(stream).collect();
        Ok(Box::new(Decoder { handle, streams }))
    }
}

/// This machine's movie decoders.
pub(crate) fn host() -> Arc<dyn MediaHost> {
    Arc::new(AvFoundation)
}
