//! A kept texture as a draw holds it: its image, the bytes it was made from, and the write
//! watch's look made before those bytes were read. Only the render device makes one, and only
//! it takes the image back out.

use std::sync::Arc;

use os::watch::Stamp;

use crate::services::platform::resources::Image;

pub(crate) struct KeptTexture {
    pub(super) image: Arc<Image>,
    pub(super) source: Arc<[u8]>,
    pub(super) stamp: Option<Stamp>,
}

impl KeptTexture {
    /// The bytes the image was made from.
    pub fn bytes(&self) -> &[u8] {
        &self.source
    }

    /// The look made before `bytes` were read; none when memory couldn't say.
    pub fn stamp(&self) -> Option<Stamp> {
        self.stamp
    }
}
