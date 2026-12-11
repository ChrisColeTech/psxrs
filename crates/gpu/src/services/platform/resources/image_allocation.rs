//! Immutable image allocation retained by Image and all sampled views. No back-pointer to cache.
use super::image_blocks::{ImageBlocks, MemoryPiece};
use super::image_pool::{ImageKey, KeptImage};
use super::{barriers::range, view_cache::ViewDevice, view_key::ViewKey};
use crate::constants::objects as words;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use ash::vk;
use std::sync::Arc;

pub(super) struct Allocation {
    pub context: Arc<Context>,
    pub image: vk::Image,
    /// Its own memory, or null when it has a piece of a block.
    memory: vk::DeviceMemory,
    piece: Option<MemoryPiece>,
    pub bytes: u64,
    pub memory_type: u32,
    pub view: vk::ImageView,
    /// The usage the image was made with.
    usage: vk::ImageUsageFlags,
    /// What it was made with, when it is kept whole after its owner (`image_pool.rs`).
    key: Option<ImageKey>,
}
impl Allocation {
    /// What a view in `format` is used for: the image's usage, less storage when `format` can't
    /// be stored to (the image has it for a view in another format of its family,
    /// `VK_IMAGE_CREATE_EXTENDED_USAGE_BIT`). Empty when it is the image's whole usage.
    fn view_usage(&self, format: vk::Format) -> vk::ImageUsageFlags {
        let storage = vk::ImageUsageFlags::STORAGE;
        let features = self.context.format_features(format);
        match self.usage.contains(storage)
            && !features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE)
        {
            true => self.usage & !storage,
            false => vk::ImageUsageFlags::empty(),
        }
    }

    /// `blocks`: where its memory is cut from, when it may share a block (`image_blocks.rs`).
    /// `listed`: the view formats in `info`'s format list.
    pub fn create(
        context: &Arc<Context>,
        (info, listed): (&vk::ImageCreateInfo<'_>, &[vk::Format]),
        (view_type, aspect): (vk::ImageViewType, vk::ImageAspectFlags),
        blocks: Option<&ImageBlocks>,
    ) -> Result<Arc<Self>, Error> {
        let device = &context.device;
        let mut created = Self {
            context: context.clone(),
            image: vk::Image::null(),
            memory: vk::DeviceMemory::null(),
            piece: None,
            bytes: 0,
            memory_type: 0,
            view: vk::ImageView::null(),
            usage: info.usage,
            key: None,
        };
        // An image with memory of its own is one a like image's owner let go, when the pool
        // has one (`image_pool.rs`), and goes there when this owner lets it go.
        let key = match blocks {
            None => ImageKey::of(info, (view_type, aspect), listed),
            Some(_) => None,
        };
        if let Some(kept) = key.as_ref().and_then(|key| context.images.take(key)) {
            (created.image, created.memory, created.view) = (kept.image, kept.memory, kept.view);
            (created.bytes, created.memory_type, created.key) = (kept.bytes, kept.memory_type, key);
            return Ok(Arc::new(created));
        }
        // SAFETY: info's owned data outlives the call; every partial result is owned below.
        let image = unsafe { device.create_image(info, None) }
            .map_err(|error| vk_error("image creation", error))?;
        created.image = image;
        // SAFETY: the image was just created on this device.
        let requirements = unsafe { device.get_image_memory_requirements(image) };
        created.bytes = requirements.size;
        created.memory_type =
            context.memory_type(requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let piece = blocks.map(|it| it.take(context, requirements, created.memory_type));
        created.piece = piece.transpose()?.flatten();
        let (memory, offset) = match &created.piece {
            Some(piece) => (piece.block.memory, piece.offset),
            None => {
                let allocation = vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(created.memory_type);
                let kept = (context.image_memory).take(created.memory_type, requirements.size);
                created.memory = match kept {
                    Some(memory) => memory,
                    // SAFETY: the selected memory type satisfies this image's requirements.
                    None => unsafe { device.allocate_memory(&allocation, None) }
                        .map_err(|error| vk_error("image memory allocation", error))?,
                };
                (created.memory, 0)
            }
        };
        // SAFETY: the memory is of a type the requirements allow, and the offset is aligned
        // to them, with the image's size free after it (`image_blocks.rs`).
        unsafe { device.bind_image_memory(image, memory, offset) }
            .map_err(|error| vk_error("image memory binding", error))?;
        let mut limited = vk::ImageViewUsageCreateInfo::default().usage(created.usage);
        let mut view = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(info.format)
            .subresource_range(range(aspect));
        let own = created.view_usage(info.format);
        if !own.is_empty() {
            limited = limited.usage(own);
            view = view.push_next(&mut limited);
        }
        if needs_view(info.usage) {
            // SAFETY: sampled/storage/attachment usage permits views (04441); owned until Drop.
            created.view = unsafe { device.create_image_view(&view, None) }
                .map_err(|error| vk_error("image-view creation", error))?;
        }
        created.key = key;
        Ok(Arc::new(created))
    }
}
impl ViewDevice for Allocation {
    fn create(&self, key: &ViewKey) -> Result<vk::ImageView, Error> {
        if self.view == vk::ImageView::null() {
            return Err(Error::Request(words::TRANSFER_VIEW.into()));
        }
        let usage_flags = match key.usage.is_empty() {
            true => self.view_usage(key.format),
            false => key.usage,
        };
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(usage_flags);
        let mut info: vk::ImageViewCreateInfo<'_> = key.info(self.image);
        if !usage_flags.is_empty() {
            info = info.push_next(&mut usage);
        }
        // SAFETY: this allocation owns the live image; caller's validated key names its view.
        unsafe { self.context.device.create_image_view(&info, None) }
            .map_err(|error| vk_error(words::VIEW_CREATE, error))
    }
    fn destroy(&self, view: vk::ImageView) {
        // SAFETY: last view lease; its parent Arc keeps this image/memory alive through the call.
        unsafe { self.context.device.destroy_image_view(view, None) };
    }
}

fn needs_view(usage: vk::ImageUsageFlags) -> bool {
    usage.intersects(
        vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::STORAGE
            | vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            | vk::ImageUsageFlags::INPUT_ATTACHMENT,
    )
}

impl Drop for Allocation {
    fn drop(&mut self) {
        let key = self.key.take();
        let (context, memory) = (&self.context, self.memory);
        let whole = KeptImage {
            image: self.image,
            memory,
            view: self.view,
            bytes: self.bytes,
            memory_type: self.memory_type,
        };
        // Kept whole for the next image made the same way (`image_pool.rs`); else its own
        // memory is kept for the next image of its size (`memory_pool.rs`); else freed.
        let gone = match key {
            Some(key) => context.images.give(key, whole),
            None => Some(whole),
        };
        if gone.is_none() {
            return;
        }
        // SAFETY: all sampled view owners released their parent Arcs; submitted draws retain
        // their owners through completion (or P02 quarantine). Null partial handles are allowed.
        // The memory is bound to nothing once its image is destroyed.
        unsafe {
            context.device.destroy_image_view(self.view, None);
            context.device.destroy_image(self.image, None);
            let own = (memory != vk::DeviceMemory::null()).then_some(memory);
            let pool = &context.image_memory;
            let unkept = own.and_then(|memory| pool.give(self.memory_type, self.bytes, memory));
            if let Some(memory) = unkept {
                context.device.free_memory(memory, None);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/image_allocation.rs"]
mod tests;
