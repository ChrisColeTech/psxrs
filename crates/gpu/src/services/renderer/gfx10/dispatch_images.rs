//! A PS5 dispatch's images on the device (`platform/render/stored.rs`). Each is read from its
//! T#: a sampled one's texels from guest memory, untiled (`tiling::Swizzle`), for its dispatch
//! alone; a stored one is kept on the device by its address, its texels read from guest memory
//! only the first time. **Its guest memory then never holds what was stored** (`Rendered`), so
//! any use of it is refused by name, and the draws that sample it read the device's image.
//! A drawn colour target is bound as the device's target image (`dispatch_targets.rs`).

use std::sync::Arc;

use os::GuestAccess;
use shader::ImageShape;

use super::DeviceRenderer;
use super::dispatch_targets::Drawn;
use super::mapped_read::read_committed;
use crate::constants::tiling::IMAGE_3D;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::model::gfx10::descriptors::{Image, sampler};
use crate::model::gfx10::stored_images::StoredImage;
use crate::model::tiling::Swizzle;
use crate::services::platform::{Compute, DispatchImage, DispatchRun};
use crate::services::renderer::request::SamplerSpec;
use crate::services::renderer::samplers;
use crate::services::renderer::textures::stored_key;

/// An image binding of a checked dispatch.
pub(crate) struct DispatchTexture {
    pub binding: u32,
    /// Its element of the binding: a bindless table's entry, or 0.
    pub element: u32,
    pub words: [u32; 8],
    pub shape: ImageShape,
    pub stored: bool,
    /// A stored image the module reads too (`OpImageRead`).
    pub read: bool,
    /// The module combines its texels atomically (an `R32ui` view).
    pub atomic: bool,
    /// The mip level, from the T#'s base level, the module stores to or loads from through
    /// it (`shader::DispatchModule::image_levels`): a stored image's view is that level alone.
    pub level: u32,
}

/// The texture a T# describes in memory, all the bytes its surface covers there, and the span
/// of the levels and layers it shows (from its address, and its bytes): what a dispatch can
/// reach through it. A volume's is all of it.
pub(crate) fn image_memory(words: [u32; 8]) -> Result<(Texture, u64, (u64, u64)), Error> {
    image_span(Image::from_words(words).map_err(Error::Unsupported)?)
}

/// `image_memory` of a T# already read.
pub(crate) fn image_span(image: Image) -> Result<(Texture, u64, (u64, u64)), Error> {
    let texture = image.in_memory().map_err(Error::Unsupported)?;
    if Swizzle::address_xor(image.swizzle, texture.address) != 0 {
        let at = texture.address;
        let text = format!("a dispatch's image at {at:#x} with a pipe and bank XOR");
        return Err(Error::Unsupported(text));
    }
    texture_span(texture)
}

/// `image_memory` of a texture already in memory's terms.
pub(crate) fn texture_span(texture: Texture) -> Result<(Texture, u64, (u64, u64)), Error> {
    let layout = texture.surface()?.layout()?;
    let levels = (0..).zip(&layout.levels);
    let shown = levels.filter(|(it, _)| (texture.base_level..=texture.last_level).contains(it));
    let spans = shown.map(|(_, level)| (level.offset, level.offset + level.slice_bytes));
    let (low, high) = spans.fold((u64::MAX, 0), |(low, high), it| {
        (low.min(it.0), high.max(it.1))
    });
    let layer = layout.levels.first().map_or(0, |it| it.layer_bytes);
    let (first, last) = (texture.base_layer, texture.last_layer);
    let span = match texture.kind == IMAGE_3D || low >= high {
        true => (0, layout.bytes),
        false => {
            let start = u64::from(first) * layer + low;
            (start, u64::from(last) * layer + high - start)
        }
    };
    Ok((texture, layout.bytes, span))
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

/// Every level's texels, as tight rows, slice after slice.
pub(crate) fn texels(
    texture: &Texture,
    bytes: u64,
    guest: &dyn GuestAccess,
) -> Result<Vec<Vec<u8>>, Error> {
    let surface = texture.surface()?;
    let layout = surface.layout()?;
    let mut raw = vec![0; usize::try_from(bytes).unwrap_or(usize::MAX)];
    read_committed(guest, &os::partially_resident, texture.address, &mut raw)?;
    let levels = layout.levels.iter();
    levels
        .map(|level| surface.read_level(&raw, level, 0))
        .collect()
}

impl DeviceRenderer {
    /// The targets drawn into, for a dispatch's T#s to be looked up in.
    pub(crate) fn drawn(&self) -> Drawn<'static> {
        Drawn::of(&self.rendered)
    }

    /// Runs a checked dispatch with its images (`DispatchRun`'s memories are its buffers').
    pub(crate) fn dispatch_gfx10(
        &mut self,
        compute: &mut Compute,
        run: DispatchRun<'_>,
        bound: &[DispatchTexture],
        guest: &dyn GuestAccess,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let drawn = self.drawn().reading(guest);
        let mut images = Vec::with_capacity(bound.len());
        let mut found = Vec::with_capacity(bound.len());
        for it in bound {
            let (texture, bytes, _, target) = drawn.placed(it.words)?;
            // The module takes the T#'s integers (`dispatch/images.rs`), unless atomically.
            let (key, mut view) = stored_key(&texture, it.shape, (it.atomic, !it.atomic))?;
            if it.level > 0 {
                let level = texture.base_level + it.level;
                if target || level > texture.last_level {
                    let (base, last) = (texture.base_level, texture.last_level);
                    return Err(Error::Unsupported(format!(
                        "a dispatch's access at mip level {} of the image at {:#x}, {}: levels \
                         {base} to {last} of the T#",
                        it.level,
                        texture.address,
                        if target {
                            "a render target"
                        } else {
                            "past the T#'s last level"
                        },
                    )));
                }
                view.levels.0 = level;
            }
            images.push(DispatchImage {
                binding: it.binding,
                element: it.element,
                key,
                view,
                stored: it.stored,
                read: it.read,
                atomic: it.atomic,
                target: target.then_some(texture),
                texels: None,
            });
            found.push((texture, bytes));
        }
        let kept: Vec<bool> = {
            let device = self.recorder.device()?;
            let kept = |it: &DispatchImage| it.target.is_some() || device.keeps(&it.key);
            images.iter().map(kept).collect()
        };
        for ((image, (texture, bytes)), kept) in images.iter_mut().zip(&found).zip(kept) {
            if !kept {
                // An image stored there before, as other texels, is put in the memory first.
                let address = texture.address;
                (self.use_memory(address, *bytes, guest)).map_err(Error::Unsupported)?;
                image.texels = Some(Arc::new(texels(texture, *bytes, guest)?));
            }
        }
        let mut device = self.recorder.device()?;
        let after = device.dispatch(compute, run, &images)?;
        drop(device);
        for (image, (texture, bytes)) in images.iter().zip(&found) {
            match (image.stored, image.target.is_some()) {
                (false, _) => {}
                // A store to a level nothing drew into makes it drawn (`dispatch_targets.rs`).
                (true, true) => {
                    if let Some(level) = drawn.stored_level(texture) {
                        self.rendered.add(level);
                    }
                }
                (true, false) => self.rendered.stored.store(stored_image(texture, *bytes)),
            }
        }
        Ok(after)
    }
}
