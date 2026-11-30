use ash::vk;

use super::Graphics;
use crate::constants::COPY_FORMAT;
use crate::model::Error;
use crate::services::platform::context::vk_error;

impl Graphics<'_> {
    /// A host-visible buffer that carries the texels up and the rendered pixels back.
    fn create_staging(&mut self) -> Result<(), Error> {
        let context = self.context;
        let device = &context.device;
        let info = vk::BufferCreateInfo::default()
            .size(self.byte_count())
            .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: info has no pointers; the buffer is owned by self and destroyed in Drop.
        self.staging = unsafe { device.create_buffer(&info, None) }
            .map_err(|error| vk_error("staging-buffer creation", error))?;
        // SAFETY: the buffer was just created on this device.
        let requirements = unsafe { device.get_buffer_memory_requirements(self.staging) };
        let flags = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(context.memory_type(requirements, flags)?);
        // SAFETY: the memory type was chosen from this buffer's requirements.
        self.staging_memory = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("staging memory allocation", error))?;
        // SAFETY: the memory satisfies the requirements and offset zero is aligned.
        unsafe { device.bind_buffer_memory(self.staging, self.staging_memory, 0) }
            .map_err(|error| vk_error("staging memory binding", error))?;
        let map = vk::MemoryMapFlags::empty();
        // SAFETY: the memory is host-visible, bound, and not in use by the device yet.
        let pointer = unsafe { device.map_memory(self.staging_memory, 0, self.byte_count(), map) }
            .map_err(|error| vk_error("staging memory mapping", error))?;
        let texels = self.request.texels;
        // SAFETY: the mapping covers byte_count bytes, which execute_copy checked equals
        // texels.len(); the regions cannot overlap; the pointer is not used after unmapping.
        unsafe {
            std::ptr::copy_nonoverlapping(texels.as_ptr(), pointer.cast::<u8>(), texels.len());
            device.unmap_memory(self.staging_memory);
        }
        Ok(())
    }

    /// Creates the sampled source (`is_source`) or the render target. Each handle is stored in
    /// self as soon as it exists, so Drop releases it if a later step fails.
    fn create_image(&mut self, usage: vk::ImageUsageFlags, is_source: bool) -> Result<(), Error> {
        let context = self.context;
        let device = &context.device;
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(COPY_FORMAT)
            .extent(self.extent().into())
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let (image_slot, memory_slot, view_slot) = if is_source {
            (
                &mut self.source,
                &mut self.source_memory,
                &mut self.source_view,
            )
        } else {
            (
                &mut self.target,
                &mut self.target_memory,
                &mut self.target_view,
            )
        };
        // SAFETY: info has no pointers; the image is stored in self for Drop.
        *image_slot = unsafe { device.create_image(&info, None) }
            .map_err(|error| vk_error("image creation", error))?;
        // SAFETY: the image was just created on this device.
        let requirements = unsafe { device.get_image_memory_requirements(*image_slot) };
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(
                context.memory_type(requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?,
            );
        // SAFETY: the memory type was chosen from this image's requirements.
        *memory_slot = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("image memory allocation", error))?;
        // SAFETY: the memory satisfies the image's requirements and offset zero is aligned.
        unsafe { device.bind_image_memory(*image_slot, *memory_slot, 0) }
            .map_err(|error| vk_error("image memory binding", error))?;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let view_info = vk::ImageViewCreateInfo::default()
            .image(*image_slot)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(COPY_FORMAT)
            .subresource_range(range);
        // SAFETY: the image is bound and the view matches its format and single subresource.
        *view_slot = unsafe { device.create_image_view(&view_info, None) }
            .map_err(|error| vk_error("image-view creation", error))?;
        Ok(())
    }

    /// The staging buffer with the texels in it, the sampled source, the render target and a
    /// nearest, clamped sampler.
    pub(super) fn create_images(&mut self) -> Result<(), Error> {
        self.create_staging()?;
        let source = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        self.create_image(source, true)?;
        let target = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC;
        self.create_image(target, false)?;
        let info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::NEAREST)
            .min_filter(vk::Filter::NEAREST)
            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE);
        // SAFETY: info has no pointers; the sampler is owned by self and destroyed in Drop.
        self.sampler = unsafe { self.context.device.create_sampler(&info, None) }
            .map_err(|error| vk_error("sampler creation", error))?;
        Ok(())
    }
}
