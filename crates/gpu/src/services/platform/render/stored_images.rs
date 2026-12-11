//! The storage images a draw's request makes (`render/mod.rs::add`): one per surface its
//! pixel program stores to, made from its texels as guest memory holds them and left in
//! `GENERAL` for the draw (`stored_record.rs`, docs/waves/M7.md §20).

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::resources::Image;
use crate::services::renderer::request::{DrawRequest, StoredKey, TextureBytes, TextureSpec};

/// A storage image this draw made, with its T# and surface key.
pub(super) type Made = (Texture, StoredKey, Image);

impl RenderDevice {
    /// The storage images the request's programs store to, one per surface. A store to a
    /// render target's address uses the device's target instead; any other makes its image.
    pub(super) fn stored_images(&mut self, request: &DrawRequest) -> Result<Vec<Made>, Error> {
        let mut made = Vec::new();
        for spec in request.stored_images() {
            if spec.target {
                // The device's image at the address is the store's target, as a dispatch's
                // (`ensure_targets` would make the colour target, which writes no colour).
                self.ensure_from(spec.target_spec(), false, None)?;
                continue;
            }
            let supported = &self.context.supported;
            if !supported.storage_without_format {
                let text = "a draw that stores to an image, on a device that can't write one \
                            without a format";
                return Err(Error::Unsupported(text.into()));
            }
            let format = spec.key.format;
            let features = self.context.format_features(format);
            if !features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
                let text = format!("a draw that stores to an image of format {format:?}");
                return Err(Error::Unsupported(text));
            }
            let texture = TextureSpec {
                key: spec.key,
                view: spec.view,
                bytes: TextureBytes::New(spec.bytes.clone()),
                stamp: None,
            };
            let image = self.held.textures.storage(&texture)?;
            made.push((spec.texture, spec.stored, image));
        }
        Ok(made)
    }
}
