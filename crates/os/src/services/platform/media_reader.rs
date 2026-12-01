//! One opened movie: a Media Foundation source reader and the output layout of each selected
//! video stream.

use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSample, IMFSourceReader, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MFAudioFormat_PCM, MFCreateMediaType, MFMediaType_Audio, MFMediaType_Video, MFVideoFormat_NV12,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::GUID;

use super::media::startup;
use super::media_types::{Shape, bytes, failed, microseconds};
use crate::RegistryError;
use crate::av_player::{AudioBlock, MediaDecoder, MediaStream, StreamKind, VideoFrame};

const PCM_BITS: u32 = 16;

pub(super) struct Reader {
    reader: IMFSourceReader,
    streams: Vec<MediaStream>,
    shapes: Vec<Option<Shape>>,
}

// SAFETY: a source reader is a free-threaded object (it serialises its own calls), and the
// player that owns this value uses it from one thread at a time, under its lock.
unsafe impl Send for Reader {}

/// The output type asked of a stream: NV12 pictures, or 16-bit PCM.
fn output_type(kind: StreamKind) -> Result<IMFMediaType, RegistryError> {
    let set = |error: windows::core::Error| failed("IMFMediaType::Set", &error);
    // SAFETY: a plain call returning a new, owned media type.
    let wanted = unsafe { MFCreateMediaType() }.map_err(|e| failed("MFCreateMediaType", &e))?;
    let (major, subtype) = match kind {
        StreamKind::Audio => (MFMediaType_Audio, MFAudioFormat_PCM),
        _ => (MFMediaType_Video, MFVideoFormat_NV12),
    };
    // SAFETY: `wanted` is a live interface and the keys and values are valid GUIDs.
    unsafe {
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &major).map_err(set)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &subtype).map_err(set)?;
        if kind == StreamKind::Audio {
            wanted
                .SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, PCM_BITS)
                .map_err(set)?;
        }
    }
    Ok(wanted)
}

impl Reader {
    pub(super) fn new(reader: IMFSourceReader, streams: Vec<MediaStream>) -> Self {
        let shapes = vec![None; streams.len()];
        Self {
            reader,
            streams,
            shapes,
        }
    }

    fn shape(&mut self, stream: usize) -> Result<Shape, RegistryError> {
        // SAFETY: `reader` is a live interface; the call returns an owned media type.
        let current = unsafe { self.reader.GetCurrentMediaType(stream as u32) }
            .map_err(|error| failed("GetCurrentMediaType", &error))?;
        let shape = Shape::of(&current)?;
        self.shapes[stream] = Some(shape);
        Ok(shape)
    }

    /// The next sample of `stream` with its time, and whether the output type changed; None
    /// at the stream's end.
    fn sample(&mut self, stream: usize) -> Result<Option<(IMFSample, i64, bool)>, RegistryError> {
        startup()?;
        loop {
            let (mut flags, mut ticks, mut sample) = (0u32, 0i64, None);
            // SAFETY: the three out pointers are valid for writes for the call's duration.
            unsafe {
                self.reader.ReadSample(
                    stream as u32,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut ticks),
                    Some(&mut sample),
                )
            }
            .map_err(|error| failed("ReadSample", &error))?;
            let changed = flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0;
            if let Some(sample) = sample {
                return Ok(Some((sample, ticks, changed)));
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }
}

impl MediaDecoder for Reader {
    fn streams(&self) -> &[MediaStream] {
        &self.streams
    }

    fn select(&mut self, stream: usize) -> Result<(), RegistryError> {
        startup()?;
        let kind = self.streams.get(stream).map(|stream| stream.kind);
        let Some(kind @ (StreamKind::Video | StreamKind::Audio)) = kind else {
            let detail = format!("stream {stream} is neither video nor audio");
            return Err(RegistryError::new("host movie decoder", "select", detail));
        };
        let wanted = output_type(kind)?;
        // SAFETY: `reader` and `wanted` are live interfaces; the reserved pointer is null.
        unsafe {
            self.reader
                .SetStreamSelection(stream as u32, true)
                .map_err(|error| failed("SetStreamSelection", &error))?;
            self.reader
                .SetCurrentMediaType(stream as u32, None, &wanted)
                .map_err(|error| failed("SetCurrentMediaType", &error))?;
        }
        if kind == StreamKind::Video {
            self.shape(stream)?;
        }
        Ok(())
    }

    fn video(&mut self, stream: usize) -> Result<Option<VideoFrame>, RegistryError> {
        let Some((sample, ticks, changed)) = self.sample(stream)? else {
            return Ok(None);
        };
        let shape = match self.shapes.get(stream).copied().flatten() {
            Some(shape) if !changed => shape,
            _ => self.shape(stream)?,
        };
        shape.picture(&bytes(&sample)?, ticks).map(Some)
    }

    fn audio(&mut self, stream: usize) -> Result<Option<AudioBlock>, RegistryError> {
        let Some((sample, ticks, _)) = self.sample(stream)? else {
            return Ok(None);
        };
        let samples = bytes(&sample)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect();
        Ok(Some(AudioBlock {
            timestamp_us: microseconds(ticks),
            samples,
        }))
    }

    fn rewind(&mut self) -> Result<(), RegistryError> {
        startup()?;
        let start = PROPVARIANT::from(0i64);
        // SAFETY: both pointers are valid for the call; the null GUID means 100 ns units.
        unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &start) }
            .map_err(|error| failed("SetCurrentPosition", &error))
    }
}
