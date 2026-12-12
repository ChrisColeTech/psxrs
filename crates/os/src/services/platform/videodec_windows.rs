//! The Windows video decoder: Media Foundation's H.264 decoder (`videodec_windows_mft.rs`)
//! decodes the title's Annex-B access units, and each picture is copied into the title's frame
//! as NV12 at the console's pitch (align 64) and height (align 16). The decoder reorders by
//! itself, so its pictures come out in display order, each tagged with its own unit's pts and
//! attached value through the sample time.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use windows::Win32::Media::MediaFoundation::IMFSample;

use super::super::media::startup;
use super::super::media_types::Shape;
use super::videodec_windows_mft::Mft;
use super::videodec_windows_samples::copy;
use crate::RegistryError;
use crate::videodec::{Picture, VideoDecoder, VideoDecoderHost};

/// Access units whose picture may still be inside the decoder.
const IN_FLIGHT: u64 = 64;
/// A key's sample time: one 29.97 fps frame in 100 ns units, so the decoder sees a plausible
/// clock; a picture's time is read back to the nearest key.
const KEY_TICKS: i64 = 333_667;
const PITCH_ALIGN: usize = 64;
const HEIGHT_ALIGN: usize = 16;

struct Host;

impl VideoDecoderHost for Host {
    fn create(&self, width: i32, height: i32) -> Result<Box<dyn VideoDecoder>, RegistryError> {
        startup()?;
        let size = |value: i32| u32::try_from(value).unwrap_or(0);
        let mft = Mft::open(size(width), size(height))?;
        Ok(Box::new(Decoder {
            mft,
            next: 0,
            tags: HashMap::new(),
            ready: VecDeque::new(),
            draining: false,
        }))
    }
}

pub(crate) fn host() -> Arc<dyn VideoDecoderHost> {
    Arc::new(Host)
}

/// A decoded picture waiting for its call: the sample, its layout and its unit's values.
struct Ready {
    sample: IMFSample,
    shape: Shape,
    pts: u64,
    attached: u64,
}

struct Decoder {
    mft: Mft,
    next: u64,
    tags: HashMap<u64, (u64, u64)>,
    ready: VecDeque<Ready>,
    draining: bool,
}

// SAFETY: the transform and samples are free-threaded COM objects, and the HLE uses this
// decoder from one guest thread at a time, under its lock: it is moved, never shared.
unsafe impl Send for Decoder {}

impl VideoDecoder for Decoder {
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError> {
        startup()?;
        self.draining = false;
        let key = self.next;
        self.next += 1;
        self.tags.insert(key, (pts, attached));
        self.tags.retain(|&tagged, _| tagged + IN_FLIGHT > key);
        let time = key.cast_signed() * KEY_TICKS;
        while !self.mft.input(au, time)? {
            if !self.collect()? {
                let detail = "the decoder takes no input and has no output";
                return Err(RegistryError::new("host video decoder", "input", detail));
            }
        }
        self.collect()?;
        self.hand_out(frame)
    }

    fn flush(&mut self, frame: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        startup()?;
        if !self.draining {
            self.mft.drain()?;
            self.draining = true;
            self.collect()?;
        }
        self.hand_out(frame)
    }

    fn reset(&mut self) {
        // A reset that fails leaves pictures the next units replace; nothing is handed out
        // from before it either way.
        let _ = startup().and_then(|()| self.mft.discard());
        self.tags.clear();
        self.ready.clear();
        self.draining = false;
    }

    fn display_order(&self) -> bool {
        true
    }
}

impl Decoder {
    /// Every picture the decoder has ready joins the queue; true when one did.
    fn collect(&mut self) -> Result<bool, RegistryError> {
        let mut any = false;
        while let Some((sample, time)) = self.mft.output()? {
            let key = ((time + KEY_TICKS / 2) / KEY_TICKS).max(0).cast_unsigned();
            let (Some(shape), Some((pts, attached))) = (self.mft.shape, self.tags.remove(&key))
            else {
                continue;
            };
            self.ready.push_back(Ready {
                sample,
                shape,
                pts,
                attached,
            });
            any = true;
        }
        Ok(any)
    }

    /// The oldest ready picture, copied into the title's frame when it fits (the HLE answers a
    /// frame too small with the console's code).
    fn hand_out(&mut self, frame: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        let Some(ready) = self.ready.pop_front() else {
            return Ok(None);
        };
        let shape = ready.shape;
        let pitch = shape.width.next_multiple_of(PITCH_ALIGN);
        let padded = shape.height.next_multiple_of(HEIGHT_ALIGN);
        if pitch * padded * 3 / 2 <= frame.len() {
            copy(&ready.sample, &shape, pitch, padded, frame)?;
        }
        let number = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        Ok(Some(Picture {
            width: number(shape.width),
            height: number(shape.height),
            pitch: number(pitch),
            padded_height: number(padded),
            pts: ready.pts,
            attached: ready.attached,
        }))
    }
}
