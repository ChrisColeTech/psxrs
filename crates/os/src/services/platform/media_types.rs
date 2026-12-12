//! Reading Media Foundation media types and samples: a stream's description, the layout of a
//! decoded NV12 picture, and a sample's bytes.

use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSample, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_VIDEO_NOMINAL_RANGE,
    MFMediaType_Audio, MFMediaType_Video,
};
use windows::core::GUID;

use crate::RegistryError;
use crate::av_player::{MediaStream, StreamKind, VideoFrame};

/// `MFNominalRange_0_255`: full-range video.
const NOMINAL_RANGE_FULL: u32 = 1;
/// An `MFVideoArea`: two 16.16 offsets, then the size.
const AREA_BYTES: usize = 16;
const TICKS_PER_MILLISECOND: i64 = 10_000;
const TICKS_PER_MICROSECOND: i64 = 10;

pub(super) fn failed(call: &'static str, error: &windows::core::Error) -> RegistryError {
    RegistryError::new("host movie decoder", call, error.message())
}

/// A 64-bit attribute holding two 32-bit numbers, high first.
fn pair(media_type: &IMFMediaType, key: &GUID) -> Option<(u32, u32)> {
    // SAFETY: `media_type` is a live interface; the call only reads an attribute.
    let value = unsafe { media_type.GetUINT64(key) }.ok()?;
    Some(((value >> 32) as u32, value as u32))
}

fn number(media_type: &IMFMediaType, key: &GUID) -> Option<u32> {
    // SAFETY: as in `pair`.
    unsafe { media_type.GetUINT32(key) }.ok()
}

pub(super) fn milliseconds(ticks: i64) -> u64 {
    (ticks.max(0) / TICKS_PER_MILLISECOND).cast_unsigned()
}

pub(super) fn microseconds(ticks: i64) -> u64 {
    (ticks.max(0) / TICKS_PER_MICROSECOND).cast_unsigned()
}

/// What a stream's native type says of it. The language is not carried by the type.
pub(super) fn stream(media_type: &IMFMediaType, duration_ms: u64) -> MediaStream {
    // SAFETY: as in `pair`.
    let major = unsafe { media_type.GetGUID(&MF_MT_MAJOR_TYPE) }.ok();
    let (width, height) = pair(media_type, &MF_MT_FRAME_SIZE).unwrap_or((0, 0));
    let (rate, scale) = pair(media_type, &MF_MT_FRAME_RATE).unwrap_or((0, 1));
    let (wide, high) = pair(media_type, &MF_MT_PIXEL_ASPECT_RATIO).unwrap_or((1, 1));
    MediaStream {
        kind: match major {
            Some(kind) if kind == MFMediaType_Video => StreamKind::Video,
            Some(kind) if kind == MFMediaType_Audio => StreamKind::Audio,
            _ => StreamKind::Other,
        },
        width,
        height,
        frame_rate: (rate + scale.max(1) / 2) / scale.max(1),
        pixel_aspect: wide as f32 / high.max(1) as f32,
        channels: number(media_type, &MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0) as u16,
        sample_rate: number(media_type, &MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(0),
        duration_ms,
        language: [0; 4],
    }
}

/// How a decoded NV12 sample is laid out: rows of `stride` bytes, `rows` luma rows before the
/// chroma, of which `width` x `height` is the picture.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub(super) stride: usize,
    pub(super) rows: usize,
    pub(super) width: usize,
    pub(super) height: usize,
    full_range: bool,
}

impl Shape {
    pub(super) fn of(media_type: &IMFMediaType) -> Result<Self, RegistryError> {
        let (coded_width, coded_height) = pair(media_type, &MF_MT_FRAME_SIZE)
            .filter(|(width, height)| *width > 0 && *height > 0)
            .ok_or_else(|| RegistryError::new("host movie decoder", "frame size", "none"))?;
        let stride = number(media_type, &MF_MT_DEFAULT_STRIDE)
            .map(|stride| stride.cast_signed().unsigned_abs())
            .filter(|stride| *stride >= coded_width)
            .unwrap_or(coded_width);
        let mut area = [0u8; AREA_BYTES];
        let mut length = 0u32;
        // SAFETY: `area` is writable for its length and `length` receives the blob's size.
        let aperture = unsafe {
            media_type.GetBlob(
                &MF_MT_MINIMUM_DISPLAY_APERTURE,
                &mut area,
                Some(&mut length),
            )
        };
        let word =
            |at: usize| u32::from_le_bytes([area[at], area[at + 1], area[at + 2], area[at + 3]]);
        let shown = (aperture.is_ok() && length as usize >= AREA_BYTES)
            .then(|| (word(8), word(12)))
            .filter(|(width, height)| {
                *width > 0 && *height > 0 && *width <= coded_width && *height <= coded_height
            });
        let (width, height) = shown.unwrap_or((coded_width, coded_height));
        Ok(Self {
            stride: stride as usize,
            rows: coded_height as usize,
            width: width as usize,
            height: height as usize,
            full_range: number(media_type, &MF_MT_VIDEO_NOMINAL_RANGE) == Some(NOMINAL_RANGE_FULL),
        })
    }

    /// The picture inside a decoded sample's bytes, without its padding.
    pub(super) fn picture(&self, bytes: &[u8], ticks: i64) -> Result<VideoFrame, RegistryError> {
        let chroma_rows = self.height.div_ceil(2);
        let chroma_width = self.width + (self.width & 1);
        let chroma = self.stride * self.rows;
        let needed = chroma + self.stride * (chroma_rows - 1) + chroma_width;
        if chroma_rows == 0 || bytes.len() < needed {
            let detail = format!("{} bytes for {self:?}", bytes.len());
            return Err(RegistryError::new("host movie decoder", "picture", detail));
        }
        let mut nv12 = Vec::with_capacity(self.width * self.height + chroma_width * chroma_rows);
        for row in 0..self.height {
            nv12.extend_from_slice(&bytes[row * self.stride..row * self.stride + self.width]);
        }
        for row in 0..chroma_rows {
            let at = chroma + row * self.stride;
            nv12.extend_from_slice(&bytes[at..at + chroma_width]);
        }
        Ok(VideoFrame {
            width: self.width as u32,
            height: self.height as u32,
            timestamp_us: microseconds(ticks),
            full_range: self.full_range,
            nv12,
        })
    }
}

/// A sample's bytes, copied out of its buffers.
pub(super) fn bytes(sample: &IMFSample) -> Result<Vec<u8>, RegistryError> {
    // SAFETY: `sample` is a live interface; the call returns a buffer it owns a reference to.
    let buffer = unsafe { sample.ConvertToContiguousBuffer() }
        .map_err(|error| failed("ConvertToContiguousBuffer", &error))?;
    let mut data = std::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: `data` and `length` are valid for writes; the buffer stays locked until Unlock.
    unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }
        .map_err(|error| failed("IMFMediaBuffer::Lock", &error))?;
    // SAFETY: while locked, `data` points to `length` readable bytes owned by the buffer.
    let copy = unsafe { std::slice::from_raw_parts(data, length as usize) }.to_vec();
    // SAFETY: the buffer was locked above and `copy` no longer borrows from it.
    unsafe { buffer.Unlock() }.map_err(|error| failed("IMFMediaBuffer::Unlock", &error))?;
    Ok(copy)
}
