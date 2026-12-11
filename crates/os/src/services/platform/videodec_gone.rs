//! No video decoder exists for this host yet: creating one refuses by name, and the title's
//! `sceVideodecCreateDecoder` answers that with the console's own failure.

use std::sync::Arc;

use crate::RegistryError;
use crate::videodec::{VideoDecoder, VideoDecoderHost};

struct Host;

impl VideoDecoderHost for Host {
    fn create(&self, _width: i32, _height: i32) -> Result<Box<dyn VideoDecoder>, RegistryError> {
        let reason = "only the macOS VideoToolbox decoder exists";
        Err(RegistryError::new("libSceVideodec", "decoder", reason))
    }
}

pub(crate) fn host() -> Arc<dyn VideoDecoderHost> {
    Arc::new(Host)
}
