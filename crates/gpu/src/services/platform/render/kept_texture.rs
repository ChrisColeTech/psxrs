//! A kept texture as a draw holds it: its image and the bytes it was made from. Only the render
//! device makes one, and only it takes the image back out.

use std::sync::Arc;

use crate::services::platform::resources::Image;

pub(crate) struct KeptTexture {
    pub(super) image: Arc<Image>,
    pub(super) source: Arc<[u8]>,
}

impl KeptTexture {
    /// The bytes the image was made from.
    pub fn bytes(&self) -> &[u8] {
        &self.source
    }
}
