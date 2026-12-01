//! The boundary between the player and whatever decodes a movie on the host: the player hands
//! over a file's bytes and takes streams, NV12 pictures and 16-bit PCM back. The Windows
//! implementation is `services/platform/media.rs` (Media Foundation); tests script their own.

use crate::RegistryError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamKind {
    Video,
    Audio,
    /// A stream the host reads but the player has no use for (text, data).
    Other,
}

/// One stream of an opened movie, in the file's own order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaStream {
    pub kind: StreamKind,
    /// A picture's displayed size (video).
    pub width: u32,
    pub height: u32,
    /// Pictures per second, rounded (video).
    pub frame_rate: u32,
    /// A pixel's width over its height (video); 1 for square pixels.
    pub pixel_aspect: f32,
    pub channels: u16,
    pub sample_rate: u32,
    pub duration_ms: u64,
    /// ISO 639-2 letters, zero when the file names none.
    pub language: [u8; 4],
}

/// One decoded picture: `width * height` luma bytes, then the interleaved chroma rows
/// (`width * ((height + 1) / 2)` bytes), without padding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    /// Microseconds on the stream's own timeline.
    pub timestamp_us: u64,
    pub full_range: bool,
    pub nv12: Vec<u8>,
}

/// Decoded interleaved 16-bit PCM and the time of its first sample.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioBlock {
    pub timestamp_us: u64,
    pub samples: Vec<i16>,
}

/// One opened movie. Reads are in presentation order; `None` is the end of the stream.
pub trait MediaDecoder: Send {
    fn streams(&self) -> &[MediaStream];

    /// Turns the decoding of `stream` on; unselected streams are skipped.
    fn select(&mut self, stream: usize) -> Result<(), RegistryError>;

    fn video(&mut self, stream: usize) -> Result<Option<VideoFrame>, RegistryError>;

    fn audio(&mut self, stream: usize) -> Result<Option<AudioBlock>, RegistryError>;

    /// Back to the first picture and sample (a restart, a loop).
    fn rewind(&mut self) -> Result<(), RegistryError>;
}

/// Why a movie did not open.
#[derive(Debug)]
pub enum OpenError {
    /// The host's decoder does not read this container or codec; the text is the host's.
    Unsupported(String),
    /// The host failed in another way.
    Host(RegistryError),
}

/// The host's movie decoders.
pub trait MediaHost: Send + Sync {
    /// Opens the movie held in `bytes`.
    fn open(&self, bytes: Vec<u8>) -> Result<Box<dyn MediaDecoder>, OpenError>;
}
