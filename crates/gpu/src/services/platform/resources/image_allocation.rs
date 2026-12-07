//! Immutable image allocation retained by Image and all sampled views. No back-pointer to cache.
use super::image_blocks::{ImageBlocks, MemoryPiece};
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
}
impl Allocation {
    /// `blocks`: where its memory is cut from, when it may share a block (`image_blocks.rs`).
    pub fn create(
        context: &Arc<Context>,
        info: &vk::ImageCreateInfo<'_>,
        (view_type, aspect): (vk::ImageViewType, vk::ImageAspectFlags),
        blocks: Option<&ImageBlocks>,
    ) -> Result<Arc<Self>, Error> {
        let device = &context.device;
        // SAFETY: info's owned data outlives the call; every partial result is owned below.
        let image = unsafe { device.create_image(info, None) }
            .map_err(|error| vk_error("image creation", error))?;
        let mut created = Self {
            context: context.clone(),
            image,
            memory: vk::DeviceMemory::null(),
            piece: None,
            bytes: 0,
            memory_type: 0,
            view: vk::ImageView::null(),
        };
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
                // SAFETY: the selected memory type satisfies this image's requirements.
                created.memory = unsafe { device.allocate_memory(&allocation, None) }
                    .map_err(|error| vk_error("image memory allocation", error))?;
                (created.memory, 0)
            }
        };
        // SAFETY: the memory is of a type the requirements allow, and the offset is aligned
        // to them, with the image's size free after it (`image_blocks.rs`).
        unsafe { device.bind_image_memory(image, memory, offset) }
            .map_err(|error| vk_error("image memory binding", error))?;
        let view = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(info.format)
            .subresource_range(range(aspect));
        if needs_view(info.usage) {
            // SAFETY: sampled/storage/attachment usage permits views (04441); owned until Drop.
            created.view = unsafe { device.create_image_view(&view, None) }
                .map_err(|error| vk_error("image-view creation", error))?;
        }
        Ok(Arc::new(created))
    }
}
impl ViewDevice for Allocation {
    fn create(&self, key: &ViewKey) -> Result<vk::ImageView, Error> {
        if self.view == vk::ImageView::null() {
            return Err(Error::Request(words::TRANSFER_VIEW.into()));
        }
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(key.usage);
        let mut info: vk::ImageViewCreateInfo<'_> = key.info(self.image);
        if !key.usage.is_empty() {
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
        // SAFETY: all sampled view owners released their parent Arcs; submitted draws retain
        // their owners through completion (or P02 quarantine). Null partial handles are allowed.
        unsafe {
            self.context.device.destroy_image_view(self.view, None);
            self.context.device.destroy_image(self.image, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transfer_images_have_no_view_but_shader_and_attachment_images_do() {
        let transfer = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        assert!(!needs_view(transfer));
        for usage in [
            vk::ImageUsageFlags::SAMPLED,
            vk::ImageUsageFlags::STORAGE,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            vk::ImageUsageFlags::INPUT_ATTACHMENT,
        ] {
            assert!(needs_view(transfer | usage));
        }
    }
}
