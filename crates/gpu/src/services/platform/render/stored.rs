//! The images a dispatch binds, and the ones it stores to, which the device keeps by their
//! guest address as it keeps render targets: later draws sample the device's image
//! (`Bound::Stored`), and the guest memory never holds what was stored
//! (`model::gfx10::surfaces::Rendered`). A sampled image is read for its dispatch alone.
//! The device's image is the whole surface, every level and layer (`StoredKey`); each binding
//! shows its T#'s part of it, so a dispatch may sample one level and store to another.
//!
//! **Order.** The draws recorded before a dispatch are finished first, since one may sample an
//! image the dispatch stores to; the dispatch runs to its end before it returns, and leaves
//! each stored image ready to be sampled.

#[path = "stored_parts.rs"]
mod stored_parts;
#[path = "stored_read.rs"]
pub(super) mod stored_read;
#[path = "stored_surfaces.rs"]
pub(super) mod stored_surfaces;

use std::sync::Arc;

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::platform::compute_images::{BoundImage, ImageArray};
use crate::services::platform::resources::{Image, ImageView};
use crate::services::platform::{Binding, Compute};
use crate::services::renderer::request::{SamplerSpec, StoredKey, TextureView};
use stored_parts::{Surface, surfaces, upload, view};
use stored_surfaces::{Owned, shown_target};

/// An image a dispatch binds.
pub(crate) struct DispatchImage {
    pub binding: u32,
    /// Its element of the binding: a bindless table's entry, or 0.
    pub element: u32,
    pub key: StoredKey,
    /// The part of the image the T# shows, with its channel selects (a stored one's are not
    /// used: a storage view has none).
    pub view: TextureView,
    pub stored: bool,
    /// A stored image the module reads too.
    pub read: bool,
    /// The module combines texels atomically through it.
    pub atomic: bool,
    /// A drawn colour target, as its T# shows it: bound as the target's image
    /// (`stored_surfaces.rs`), never read from memory.
    pub target: Option<Texture>,
    /// Every level's texels as tight rows, layer after layer: a sampled image's, and a stored
    /// one's that the device doesn't keep yet (`keeps`). A dispatch binding one texture at
    /// several bindings shares one read.
    pub texels: Option<Arc<Vec<Vec<u8>>>>,
}

pub(super) struct Stored {
    pub key: StoredKey,
    pub image: Image,
}

impl RenderDevice {
    /// Draws one request whose pixel program stores texels to an image, and answers the texels
    /// to write back: the draws before it are done, this one runs to its end, and its storage
    /// image is read back so the caller can fill guest memory with it
    /// (`renderer/execution.rs`, `docs/waves/M7.md` §20). No batch holds the image: nothing
    /// else may sample it before the memory does.
    pub fn record_stored(
        &mut self,
        request: &crate::services::renderer::request::DrawRequest,
    ) -> Result<Vec<crate::services::renderer::request::StoredBack>, Error> {
        self.finish(crate::services::flushes::Flush::Alone)?;
        self.add(request, None)?;
        let made = std::mem::take(&mut self.stored_made);
        self.end_batch(crate::services::flushes::Flush::Alone)?;
        let mut backs = Vec::with_capacity(made.len());
        for (texture, key, mut image) in made {
            let texel = u64::from(texture.surface()?.element_bytes);
            let levels = stored_read::read_levels(self, &mut image, &key, texel)?;
            backs.push((texture, levels));
        }
        Ok(backs)
    }
}

/// What `RenderDevice::dispatch` runs, besides its images.
pub(crate) struct DispatchRun<'a> {
    pub spirv: &'a [u32],
    pub bindings: &'a [Binding],
    pub memories: &'a [Vec<u8>],
    pub groups: [u32; 3],
    /// The samplers, by binding (from the S#s, `renderer/samplers.rs`).
    pub samplers: &'a [(u32, SamplerSpec)],
    /// Each bindless table's binding and elements; an element no image fills is null.
    pub arrays: &'a [ImageArray],
}

impl RenderDevice {
    /// Whether the device keeps this image, so a dispatch needn't read its texels.
    pub fn keeps(&self, key: &StoredKey) -> bool {
        self.held
            .stored
            .get(&key.address)
            .is_some_and(|it| it.key.covers(key))
    }

    /// Whether a drawn target is at `address`, for a dispatch's T# to be bound as it.
    pub fn holds_target(&self, address: u64) -> bool {
        self.targets.contains_key(&address)
    }

    fn refuse_unsupported(&self, images: &[DispatchImage]) -> Result<(), Error> {
        let supported = &self.context.supported;
        if images.iter().any(|it| it.stored) && !supported.storage_without_format {
            let text = "a dispatch that stores to an image, on a device that can't write one \
                        without a format";
            return Err(Error::Unsupported(text.into()));
        }
        if images.iter().any(|it| it.read) && !supported.storage_read_without_format {
            let text = "a dispatch that reads an image it stores to, on a device that can't read \
                        one without a format";
            return Err(Error::Unsupported(text.into()));
        }
        Ok(())
    }

    /// Runs a checked dispatch with its images; answers the memories as they are after.
    pub fn dispatch(
        &mut self,
        compute: &mut Compute,
        run: DispatchRun<'_>,
        images: &[DispatchImage],
    ) -> Result<Vec<Vec<u8>>, Error> {
        let (spirv, groups, arrays) = (run.spirv, run.groups, run.arrays);
        let buffers = (run.bindings, run.memories);
        self.dispatch_with(images, run.samplers, |bound, samplers| {
            compute.run_images(spirv, buffers, (bound, arrays, samplers), groups)
        })
    }

    /// Holds a dispatch's images, and its samplers, while `run` runs it with them (a checked
    /// dispatch's `run_images`, or the wave model's runner).
    pub fn dispatch_with<T>(
        &mut self,
        images: &[DispatchImage],
        samplers: &[(u32, SamplerSpec)],
        run: impl FnOnce(Bound<'_, '_>, Held<'_>) -> Ran<T>,
    ) -> Ran<T> {
        self.refuse_unsupported(images)?;
        self.finish(Flush::Alone)?;
        let surfaces = surfaces(images)?;
        let mut owned = Vec::with_capacity(surfaces.len());
        for (key, bindings) in &surfaces {
            match self.take_surface(key, bindings) {
                Ok(surface) => owned.push(surface),
                Err(error) => {
                    self.put_back(owned, false);
                    return Err(error);
                }
            }
        }
        let after = self.run_surfaces((samplers, run), &surfaces, &mut owned);
        self.put_back(owned, after.is_ok());
        after
    }

    fn run_surfaces<T>(
        &mut self,
        (samplers, run): (
            &[(u32, SamplerSpec)],
            impl FnOnce(Bound<'_, '_>, Held<'_>) -> Ran<T>,
        ),
        surfaces: &[Surface<'_>],
        owned: &mut [Owned],
    ) -> Ran<T> {
        let mut views: Vec<Arc<ImageView>> = Vec::new();
        let mut bound = Vec::with_capacity(surfaces.len());
        for ((key, bindings), surface) in surfaces.iter().zip(owned.iter_mut()) {
            let mut shown = Vec::with_capacity(bindings.len());
            for wanted in bindings {
                let made = match (&*surface, wanted.target) {
                    (Owned::Target(target, _), Some(texture)) => {
                        shown_target(&self.context, target, (wanted, &texture))?
                    }
                    (surface, _) => view(self, surface.image(), key, wanted)?,
                };
                shown.push((wanted.binding, wanted.element, made.handle, wanted.stored));
                views.push(made);
            }
            // A surface's longest level view has every level the merged image holds; a
            // shorter one's texels stop at its last level.
            let texels = bindings
                .iter()
                .filter_map(|it| it.texels.as_deref())
                .max_by_key(|it| it.len());
            bound.push(BoundImage {
                stored: bindings.iter().any(|it| it.stored),
                upload: texels
                    .map(|it| upload(&self.context, key, it))
                    .transpose()?,
                image: surface.image_mut(),
                views: shown,
            });
        }
        // The cache may let a sampler go; these hold it until the dispatch is done.
        let held: Vec<_> = (samplers.iter())
            .map(|(binding, spec)| Ok((*binding, self.held.samplers.get(spec)?)))
            .collect::<Result<_, Error>>()?;
        let samplers: Vec<_> = held.iter().map(|(at, it)| (*at, it.handle)).collect();
        run(&mut bound[..], &samplers[..])
    }
}

/// What a dispatch's run is given: its images, and its samplers by binding.
type Bound<'a, 'b> = &'a mut [BoundImage<'b>];
type Held<'a> = &'a [(u32, vk::Sampler)];
type Ran<T> = Result<T, Error>;
