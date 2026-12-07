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
mod stored_read;
#[path = "stored_surfaces.rs"]
pub(super) mod stored_surfaces;

use std::sync::Arc;

use super::RenderDevice;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::platform::compute_images::{BoundImage, ImageArray};
use crate::services::platform::resources::{Image, ImageView};
use crate::services::platform::{Binding, Compute};
use crate::services::renderer::request::{SamplerSpec, StoredKey, TextureView};
use stored_parts::{upload, view};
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
    /// one's that the device doesn't keep yet (`keeps`).
    pub texels: Option<Vec<Vec<u8>>>,
}

pub(super) struct Stored {
    pub key: StoredKey,
    pub image: Image,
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
            .is_some_and(|it| it.key == *key)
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
        let after = self.run_surfaces(compute, run, &surfaces, &mut owned);
        self.put_back(owned, after.is_ok());
        after
    }

    fn run_surfaces(
        &mut self,
        compute: &mut Compute,
        run: DispatchRun<'_>,
        surfaces: &[Surface<'_>],
        owned: &mut [Owned],
    ) -> Result<Vec<Vec<u8>>, Error> {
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
            let texels = bindings.iter().find_map(|it| it.texels.as_deref());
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
        let held: Vec<_> = (run.samplers.iter())
            .map(|(binding, spec)| Ok((*binding, self.held.samplers.get(spec)?)))
            .collect::<Result<_, Error>>()?;
        let samplers: Vec<_> = held.iter().map(|(at, it)| (*at, it.handle)).collect();
        let buffers = (run.bindings, run.memories);
        let images = (&mut bound[..], run.arrays, &samplers[..]);
        compute.run_images(run.spirv, buffers, images, run.groups)
    }
}

/// A surface the dispatch binds, with its bindings.
type Surface<'a> = (StoredKey, Vec<&'a DispatchImage>);

/// Each surface once, with its bindings. A drawn target's bindings may show it in several
/// number types; any other surface is bound as one key.
fn surfaces(images: &[DispatchImage]) -> Result<Vec<Surface<'_>>, Error> {
    let mut surfaces: Vec<Surface<'_>> = Vec::new();
    for wanted in images {
        let at = wanted.key.address;
        match surfaces.iter_mut().find(|it| it.0.address == at) {
            Some((key, _)) if *key != wanted.key && wanted.target.is_none() => {
                let other = wanted.key;
                let text = format!(
                    "a dispatch that binds the image at {at:#x} as {key:?} and as {other:?}"
                );
                return Err(Error::Unsupported(text));
            }
            Some((_, bindings)) => bindings.push(wanted),
            None => surfaces.push((wanted.key, vec![wanted])),
        }
    }
    Ok(surfaces)
}
