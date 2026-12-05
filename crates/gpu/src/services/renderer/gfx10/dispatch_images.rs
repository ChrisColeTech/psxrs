//! A PS5 dispatch's images on the device (`platform/render/stored.rs`). Each is read from its
//! T#: a sampled one's texels from guest memory, untiled (`tiling::Swizzle`), for its dispatch
//! alone; a stored one is kept on the device by its address, its texels read from guest memory
//! only the first time. **Its guest memory then never holds what was stored** (`Rendered`), so
//! any use of it is refused by name, and the draws that sample it read the device's image.

use ash::vk;
use os::GuestAccess;
use shader::ImageShape;

use super::DeviceRenderer;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::model::gfx10::descriptors::Image;
use crate::services::platform::{Compute, DispatchImage, DispatchRun, StoredKey};
use crate::services::renderer::textures;

/// An image binding of a checked dispatch.
pub(crate) struct DispatchTexture {
    pub binding: u32,
    pub words: [u32; 8],
    pub shape: ImageShape,
    pub stored: bool,
}

/// The texture a T# describes in memory, and all the bytes it covers there.
pub(crate) fn image_memory(words: [u32; 8]) -> Result<(Texture, u64), Error> {
    let image = Image::from_words(words).map_err(Error::Unsupported)?;
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    let bytes = texture.surface()?.layout()?.bytes;
    Ok((texture, bytes))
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
            let (key, view) = textures::texture(&texture, it.shape)?;
            let depth = if key.volume { texture.depth } else { 1 };
            let key = StoredKey {
                address: texture.address,
                format: key.format,
                extent: vk::Extent3D {
                    width: texture.width,
                    height: texture.height,
                    depth,
                },
                volume: key.volume,
            };
            images.push(DispatchImage {
                binding: it.binding,
                key,
                channels: view.channels,
                stored: it.stored,
                texels: None,
            });
            found.push((texture, bytes));
        }
        let mut device = self.recorder.device()?;
        for (image, (texture, bytes)) in images.iter_mut().zip(&found) {
            if !device.keeps(&image.key) {
                let address = texture.address;
                (self.rendered.check_memory(address, *bytes)).map_err(Error::Unsupported)?;
                image.texels = Some(texels(texture, *bytes, guest)?);
            }
        }
        let after = device.dispatch(compute, run, &images)?;
        drop(device);
        for (image, (texture, bytes)) in images.iter().zip(&found) {
            if image.stored {
                self.rendered.store(texture.address, *bytes);
            }
        }
        Ok(after)
    }
}
