//! libSceVideodec: the console's H.264 decoder. A title feeds it one Annex-B access unit at a
//! time and takes the decoded picture back as NV12 at the console's padded pitch (64) and
//! height (16). The host bounds the decoder (`services/platform/videodec_*`); the HLE that
//! calls it is `startup_videodec`.
//!
//! reference-matched: shadPS4 `libraries/videodec/videodec.h` (the structs), `videodec.cpp`
//! (`QueryResourceInfo`'s sizes), `videodec_impl.cpp:36-131` (`Decode`), `video_utils.cpp:15-47`
//! (the NV12 copy).

mod bits;
mod h264;
mod poc;
mod reorder;
mod stream;
#[cfg(test)]
pub(crate) mod tests;
mod vui;

use std::sync::Arc;

use crate::RegistryError;

/// One decoded picture: the raw width and height, the padded pitch (align 64) and height
/// (align 16) of the NV12 buffer, its presentation time and the title's attached data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub padded_height: u32,
    pub pts: u64,
    pub attached: u64,
}

/// The host's H.264 decoder for one stream, fed Annex-B access units. A host may hand its
/// pictures back in decode order, one per access unit (VideoToolbox does);
/// [`in_display_order`] puts them in the order the console's decoder gives them.
pub trait VideoDecoder: Send {
    /// Decodes one access unit, filling `frame` with NV12 at the padded pitch and height.
    /// `None`: no picture is ready yet (the decoder buffers for reordering).
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError>;

    /// Drains what the decoder still holds at the end of a stream.
    fn flush(&mut self, frame: &mut [u8]) -> Result<Option<Picture>, RegistryError>;

    /// Back to the start: the parameter sets are kept.
    fn reset(&mut self);
}

/// The host's decoders.
pub trait VideoDecoderHost: Send + Sync {
    /// A decoder whose sequence is at most `width` by `height`.
    fn create(&self, width: i32, height: i32) -> Result<Box<dyn VideoDecoder>, RegistryError>;
}

/// `host` behind the console's output order: the pictures in display order (each access
/// unit's POC, bumped past the SPS's reorder depth), each with its own unit's pts and attached
/// value, the rest at the flush.
pub fn in_display_order(host: Box<dyn VideoDecoder>) -> Box<dyn VideoDecoder> {
    Box::new(reorder::DisplayOrder::new(host))
}

/// This machine's video decoder (`VideoToolbox` on macOS).
pub fn videodec_host() -> Arc<dyn VideoDecoderHost> {
    crate::services::platform::videodec::host()
}
