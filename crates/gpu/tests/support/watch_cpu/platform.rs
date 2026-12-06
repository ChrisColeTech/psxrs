//! No device, handles, unsafe construction or GPU calls. The production kept-texture owner
//! is compiled against an inert image type; its bytes and stamp accessors are unchanged.
pub mod resources {
    pub struct Image;
}
#[path = "../../../src/services/platform/render/kept_texture.rs"]
mod kept_texture;
pub(crate) use kept_texture::KeptTexture;

/// A kept table's image, which no CPU case makes.
pub struct TableImage;

pub fn kept(bytes: Vec<u8>, stamp: Option<os::watch::Stamp>) -> KeptTexture {
    KeptTexture {
        image: std::sync::Arc::new(resources::Image),
        source: bytes.into(),
        stamp,
    }
}
