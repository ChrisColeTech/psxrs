//! Images that are gone, kept whole (image, memory and view) for the next image made the same
//! way. First Light draws to targets it replaces at the same address every frame, and its
//! dispatches read parts of them through images of their own: each frame made and destroyed
//! the same dozen images, and after their memory was kept (`memory_pool.rs`) the making,
//! binding and destroying were still a fifth of the command thread's time
//! (`vkDestroyImage`, `vkBindImageMemory`; docs/waves/FLWIN.md C2).
//!
//! An image comes here only when its last owner lets it go, which is after every use of it
//! has finished (`image_allocation.rs`), so the device is done with it. What it holds is as
//! undefined to its next owner as a new image's is: every owner starts from `UNDEFINED`.

use std::sync::{Mutex, PoisonError};

use ash::vk;

/// The most images kept, in bytes and in count; one more is destroyed instead.
const KEPT_BYTES: u64 = 2 << 30;
const KEPT_IMAGES: usize = 512;

/// Everything an image and its whole view were made with.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ImageKey {
    flags: vk::ImageCreateFlags,
    kind: (vk::ImageType, vk::ImageViewType, vk::ImageAspectFlags),
    format: vk::Format,
    extent: [u32; 3],
    /// Mip levels and array layers.
    counts: [u32; 2],
    usage: vk::ImageUsageFlags,
    /// The formats its views may have, in the order given.
    listed: Vec<vk::Format>,
}

impl ImageKey {
    /// The key of an image made from `info` with the view formats `listed`, or `None` for
    /// one this pool does not describe (multisampled, or not in the optimal tiling).
    pub fn of(
        info: &vk::ImageCreateInfo<'_>,
        (view, aspect): (vk::ImageViewType, vk::ImageAspectFlags),
        listed: &[vk::Format],
    ) -> Option<Self> {
        let plain = info.samples == vk::SampleCountFlags::TYPE_1
            && info.tiling == vk::ImageTiling::OPTIMAL
            && info.initial_layout == vk::ImageLayout::UNDEFINED;
        plain.then(|| Self {
            flags: info.flags,
            kind: (info.image_type, view, aspect),
            format: info.format,
            extent: [info.extent.width, info.extent.height, info.extent.depth],
            counts: [info.mip_levels, info.array_layers],
            usage: info.usage,
            listed: listed.to_vec(),
        })
    }
}

/// A kept image's handles and its memory's size and type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct KeptImage {
    pub image: vk::Image,
    pub memory: vk::DeviceMemory,
    pub view: vk::ImageView,
    pub bytes: u64,
    pub memory_type: u32,
}

#[derive(Default)]
pub(crate) struct ImagePool {
    kept: Mutex<Vec<(ImageKey, KeptImage)>>,
}

impl ImagePool {
    /// A kept image made as `key` says.
    pub fn take(&self, key: &ImageKey) -> Option<KeptImage> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().rposition(|(held, _)| held == key)?;
        Some(kept.swap_remove(at).1)
    }

    /// Keeps an image its last owner let go. Answers it when there is no room, for the
    /// caller to destroy.
    pub fn give(&self, key: ImageKey, image: KeptImage) -> Option<KeptImage> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let held: u64 = kept.iter().map(|(_, it)| it.bytes).sum();
        if kept.len() >= KEPT_IMAGES || held + image.bytes > KEPT_BYTES {
            return Some(image);
        }
        kept.push((key, image));
        None
    }

    /// Every kept image, for the device's owner to destroy before the device goes.
    pub fn drain(&self) -> Vec<KeptImage> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.drain(..).map(|(_, image)| image).collect()
    }
}

#[cfg(test)]
#[path = "tests/image_pool.rs"]
mod tests;
