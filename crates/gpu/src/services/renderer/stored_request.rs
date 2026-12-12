//! The image a gfx7 draw's pixel program stores to, and what it writes back
//! (`docs/waves/M7.md` §20). Kept apart from `request.rs` so each file stays one concern.

use crate::model::descriptors::Texture;
use crate::services::renderer::request::{
    Bound, StageRequest, StoredKey, TargetSpec, TextureKey, TextureView,
};

/// A texture a gfx7 draw's pixel program stores texels to (`Bound::StorageImage`): its T# and
/// bytes as guest memory holds them, and the surface the write-back lays them into
/// (`docs/waves/M7.md` §20). A store to a render target's address goes to the device's image
/// there instead of guest memory, as a dispatch's does (`stored_surfaces.rs`).
pub(crate) struct StoredImageSpec {
    /// The texture's device key, with the swizzle and the format the T# names.
    pub key: TextureKey,
    /// The part of the surface the T# shows, of which the first level is stored.
    pub view: TextureView,
    /// The surface the texels go back into, laid out as its T# says.
    pub stored: StoredKey,
    /// The T#, for the write-back's guest address and layout.
    pub texture: Texture,
    /// Its texels as guest memory holds them now; empty for a render target's image.
    pub bytes: Vec<u8>,
    /// The store goes to the render target at its address, which the device keeps, not to
    /// guest memory: no image is made and nothing is written back.
    pub target: bool,
}

impl StoredImageSpec {
    /// The render target a store to its own address draws into.
    pub fn target_spec(&self) -> TargetSpec {
        let surface = &self.key.surface;
        TargetSpec {
            address: self.texture.address,
            width: self.texture.width,
            height: self.texture.height,
            format: self.key.format,
            levels: surface.levels,
            level: self.texture.base_level,
            layers: surface.layers,
            layer: self.texture.base_layer,
        }
    }
}

/// What a stored draw writes back: its T#, and every level's texels as tight rows.
pub(crate) type StoredBack = (Texture, Vec<Vec<u8>>);

impl StageRequest {
    /// The images this stage stores texels to.
    pub(crate) fn stored(&self) -> impl Iterator<Item = &StoredImageSpec> {
        self.bound.iter().filter_map(|(_, bound)| match bound {
            Bound::StorageImage(spec) => Some(spec),
            _ => None,
        })
    }

    /// Whether the stage stores texels to an image in guest memory, which is written back
    /// after it runs. A store to a render target stays on the device and writes nothing back
    /// (`docs/waves/FLWIN-BACK.md`).
    pub(crate) fn writes_back(&self) -> bool {
        self.stored().any(|it| !it.target)
    }
}
