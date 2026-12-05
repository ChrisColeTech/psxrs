//! A PS5 dispatch's images on the device (`platform/render/stored.rs`). Each is read from its
//! T#: a sampled one's texels from guest memory, untiled (`tiling::Swizzle`), for its dispatch
//! alone; a stored one is kept on the device by its address, its texels read from guest memory
//! only the first time. **Its guest memory then never holds what was stored** (`Rendered`), so
//! any use of it is refused by name, and the draws that sample it read the device's image.

use os::GuestAccess;
use shader::ImageShape;

use super::DeviceRenderer;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::model::gfx10::descriptors::{Image, sampler};
use crate::model::gfx10::stored_images::StoredImage;
use crate::services::platform::{Compute, DispatchImage, DispatchRun};
use crate::services::renderer::request::SamplerSpec;
use crate::services::renderer::samplers;
use crate::services::renderer::textures::stored_key;

/// An image binding of a checked dispatch.
pub(crate) struct DispatchTexture {
    pub binding: u32,
    pub words: [u32; 8],
    pub shape: ImageShape,
    pub stored: bool,
    /// A stored image the module reads too (`OpImageRead`).
    pub read: bool,
}

/// The texture a T# describes in memory, and all the bytes it covers there.
pub(crate) fn image_memory(words: [u32; 8]) -> Result<(Texture, u64), Error> {
    let image = Image::from_words(words).map_err(Error::Unsupported)?;
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    let bytes = texture.surface()?.layout()?.bytes;
    Ok((texture, bytes))
}

/// A dispatch's S#s as the device's samplers, by binding, as a draw's are made.
pub(crate) fn dispatch_samplers(
    samplers: &[(u32, [u32; 4])],
) -> Result<Vec<(u32, SamplerSpec)>, Error> {
    let spec = |(binding, words): &(u32, [u32; 4])| {
        let described = sampler(*words).map_err(Error::Unsupported)?;
        Ok((*binding, samplers::sampler(&described)?))
    };
    samplers.iter().map(spec).collect()
}

/// What the queue records of an image a dispatch stored to.
pub(crate) fn stored_image(texture: &Texture, bytes: u64) -> StoredImage {
    StoredImage {
        texture: *texture,
        bytes,
    }
}

/// The texels of level 0, as tight rows.
fn texels(texture: &Texture, bytes: u64, guest: &dyn GuestAccess) -> Result<Vec<u8>, Error> {
    let surface = texture.surface()?;
    let layout = surface.layout()?;
    let mut raw = vec![0; usize::try_from(bytes).unwrap_or(usize::MAX)];
    guest.read(texture.address, &mut raw)?;
    let level = layout.levels.first().ok_or_else(|| {
        Error::Request(format!(
            "the texture at {:#x} has no level",
            texture.address
        ))
    })?;
    surface.read_level(&raw, level, 0)
}

impl DeviceRenderer {
    /// Runs a checked dispatch with its images (`DispatchRun`'s memories are its buffers').
    pub(crate) fn dispatch_gfx10(
        &mut self,
        compute: &mut Compute,
        run: DispatchRun<'_>,
        bound: &[DispatchTexture],
        guest: &dyn GuestAccess,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let mut images = Vec::with_capacity(bound.len());
        let mut found = Vec::with_capacity(bound.len());
        for it in bound {
            let (texture, bytes) = image_memory(it.words)?;
            let (key, channels) = stored_key(&texture, it.shape)?;
            images.push(DispatchImage {
                binding: it.binding,
                key,
                channels,
                stored: it.stored,
                read: it.read,
                texels: None,
            });
            found.push((texture, bytes));
        }
        let kept: Vec<bool> = {
            let device = self.recorder.device()?;
            images.iter().map(|it| device.keeps(&it.key)).collect()
        };
        for ((image, (texture, bytes)), kept) in images.iter_mut().zip(&found).zip(kept) {
            if !kept {
                // An image stored there before, as other texels, is put in the memory first.
                let address = texture.address;
                (self.use_memory(address, *bytes, guest)).map_err(Error::Unsupported)?;
                image.texels = Some(texels(texture, *bytes, guest)?);
            }
        }
        let mut device = self.recorder.device()?;
        let after = device.dispatch(compute, run, &images)?;
        drop(device);
        for (image, (texture, bytes)) in images.iter().zip(&found) {
            if image.stored {
                self.rendered.stored.store(stored_image(texture, *bytes));
            }
        }
        Ok(after)
    }
}
