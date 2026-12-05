//! The images a dispatch binds, and the ones it stores to, which the device keeps by their
//! guest address as it keeps render targets: later draws sample the device's image
//! (`Bound::Stored`), and the guest memory never holds what was stored
//! (`model::gfx10::surfaces::Rendered`). A sampled image is read for its dispatch alone.
//!
//! **Order.** The draws recorded before a dispatch are finished first, since one may sample an
//! image the dispatch stores to; the dispatch runs to its end before it returns, and leaves
//! each stored image ready to be sampled.

use ash::vk;

use super::RenderDevice;
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::compute_images::{BoundImage, staged};
use crate::services::platform::resources::{Image, ImageView, Parts, ViewKey};
use crate::services::platform::{Binding, Compute};

/// What a kept image is: two dispatches with the same key store to one device image.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StoredKey {
    pub address: u64,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub volume: bool,
}

/// An image a dispatch binds.
pub(crate) struct DispatchImage {
    pub binding: u32,
    pub key: StoredKey,
    /// A sampled image's channel selects; a stored one has none.
    pub channels: vk::ComponentMapping,
    pub stored: bool,
    /// Its texels as tight rows: a sampled image's, and a stored one's that the device doesn't
    /// keep yet (`keeps`).
    pub texels: Option<Vec<u8>>,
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
}

fn new_image(device: &RenderDevice, wanted: &DispatchImage) -> Result<Image, Error> {
    let (key, color) = (wanted.key, vk::ImageAspectFlags::COLOR);
    let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    if wanted.stored {
        let features = device.context.format_features(key.format);
        if !features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
            let text = format!(
                "a dispatch that stores to an image of format {:?}",
                key.format
            );
            return Err(Error::Unsupported(text));
        }
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    let extent = vk::Extent2D {
        width: key.extent.width,
        height: key.extent.height,
    };
    let parts = Parts {
        levels: 1,
        layers: 1,
        depth: key.volume.then_some(key.extent.depth),
    };
    Image::with_parts(&device.context, key.format, extent, parts, usage, color)
}

impl RenderDevice {
    /// Whether the device keeps this image, so a dispatch needn't read its texels.
    pub fn keeps(&self, key: &StoredKey) -> bool {
        self.held
            .stored
            .get(&key.address)
            .is_some_and(|it| it.key == *key)
    }

    /// Runs a checked dispatch with its images; answers the memories as they are after.
    pub fn dispatch(
        &mut self,
        compute: &mut Compute,
        run: DispatchRun<'_>,
        images: &[DispatchImage],
    ) -> Result<Vec<Vec<u8>>, Error> {
        if images.iter().any(|it| it.stored) && !self.context.supported.storage_without_format {
            let text = "a dispatch that stores to an image, on a device that can't write one \
                        without a format";
            return Err(Error::Unsupported(text.into()));
        }
        self.finish(Flush::Alone)?;
        // Each image, and whether the device keeps it after: a stored one, or a sampled one
        // that an earlier dispatch stored to.
        let mut owned = Vec::with_capacity(images.len());
        for wanted in images {
            let kept = self.held.stored.remove(&wanted.key.address);
            let image = match kept.filter(|it| it.key == wanted.key) {
                Some(kept) => (kept.image, true),
                None => (new_image(self, wanted)?, wanted.stored),
            };
            owned.push(image);
        }
        let mut views: Vec<std::sync::Arc<ImageView>> = Vec::new();
        let mut bound = Vec::with_capacity(images.len());
        for (wanted, (image, _)) in images.iter().zip(owned.iter_mut()) {
            let view = match wanted.stored {
                true => image.view(),
                false => {
                    let kind = match wanted.key.volume {
                        true => vk::ImageViewType::TYPE_3D,
                        false => vk::ImageViewType::TYPE_2D,
                    };
                    let (format, color) = (wanted.key.format, vk::ImageAspectFlags::COLOR);
                    let key = ViewKey::new(kind, format, wanted.channels, color, (0, 1), (0, 1));
                    let view = image.sampled_view(key)?;
                    let handle = view.handle;
                    views.push(view);
                    handle
                }
            };
            let upload = wanted.texels.as_deref().map(|it| staged(&self.context, it));
            bound.push(BoundImage {
                binding: wanted.binding,
                image,
                view,
                extent: wanted.key.extent,
                stored: wanted.stored,
                upload: upload.transpose()?,
            });
        }
        let buffers = (run.bindings, run.memories);
        let after = compute.run_images(run.spirv, buffers, &mut bound, run.groups);
        drop(bound);
        drop(views);
        for (wanted, (image, keep)) in images.iter().zip(owned) {
            if keep {
                let stored = Stored {
                    key: wanted.key,
                    image,
                };
                self.held.stored.insert(wanted.key.address, stored);
            }
        }
        after
    }
}
