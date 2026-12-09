//! A kept texture as a draw holds it: its image, the bytes it was made from, and the write
//! watch's look made before those bytes were read. Only the render device makes one, and only
//! it takes the image back out.

use std::sync::Arc;

use os::watch::Stamp;

use crate::services::platform::resources::Image;
use crate::services::renderer::request::TextureKey;

#[derive(Clone)]
pub(crate) struct KeptTexture {
    pub(super) image: Arc<Image>,
    pub(super) source: Arc<[u8]>,
    pub(super) stamp: Option<Stamp>,
}

/// The kept textures, looked up without the device: the recorder records under the device's
/// lock while the interpreter looks (docs/12 F4). A look takes only the cache's own lock.
#[derive(Clone)]
pub(crate) struct KeptIndex(Arc<Look>);

type Look = dyn Fn(&TextureKey) -> Option<KeptTexture> + Send + Sync;

impl KeptIndex {
    pub(super) fn new(
        kept: impl Fn(&TextureKey) -> Option<KeptTexture> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(kept))
    }

    /// The image held for `key` and the bytes it was made from. Changes nothing.
    pub fn kept(&self, key: &TextureKey) -> Option<KeptTexture> {
        (self.0)(key)
    }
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
