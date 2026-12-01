use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

/// How many levels and layers an image has, and a volume's depth.
#[derive(Clone, Copy)]
pub(in crate::services::platform) struct Parts {
    pub levels: u32,
    pub layers: u32,
    /// `None` is a 2D image.
    pub depth: Option<u32>,
}

/// A device image with its memory and a whole-image view; `layout` is where the last command
/// left it.
pub(in crate::services::platform) struct Image {
    context: Arc<Context>,
    pub image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    pub extent: vk::Extent2D,
    pub aspect: vk::ImageAspectFlags,
    pub layout: vk::ImageLayout,
}

impl Image {
    pub fn create(
        context: &Arc<Context>,
        format: vk::Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Self, Error> {
        let one = Parts {
            levels: 1,
            layers: 1,
            depth: None,
        };
        Self::with_parts(context, format, extent, one, usage, aspect)
    }

    pub fn with_parts(
        context: &Arc<Context>,
        format: vk::Format,
        extent: vk::Extent2D,
        parts: Parts,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Self, Error> {
        let device = &context.device;
        let (image_type, view_type) = match (parts.depth, parts.layers) {
            (Some(_), _) => (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D),
            (None, 1) => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D),
            (None, _) => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D_ARRAY),
        };
        let info = vk::ImageCreateInfo::default()
            .image_type(image_type)
            .format(format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: parts.depth.unwrap_or(1),
            })
            .mip_levels(parts.levels)
            .array_layers(parts.layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: info has no pointers; the image is released in Drop.
        let image = unsafe { device.create_image(&info, None) }
            .map_err(|error| vk_error("image creation", error))?;
        let mut created = Self {
            context: Arc::clone(context),
            image,
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            extent,
            aspect,
            layout: vk::ImageLayout::UNDEFINED,
        };
        // SAFETY: the image was just created on this device.
        let requirements = unsafe { device.get_image_memory_requirements(image) };
        let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(context.memory_type(requirements, local)?);
        // SAFETY: the memory type was chosen from this image's requirements.
        created.memory = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("image memory allocation", error))?;
        // SAFETY: the memory satisfies the requirements; offset zero is aligned.
        unsafe { device.bind_image_memory(image, created.memory, 0) }
            .map_err(|error| vk_error("image memory binding", error))?;
        let view = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(format)
            .subresource_range(range(aspect));
        // SAFETY: the image is bound and the view has its type, its format and all of it.
        created.view = unsafe { device.create_image_view(&view, None) }
            .map_err(|error| vk_error("image-view creation", error))?;
        Ok(created)
    }

    /// The view of the whole image.
    pub fn view(&self) -> vk::ImageView {
        self.view
    }

    /// Records a layout change from where the image is to `layout`.
    pub fn transition(&mut self, commands: vk::CommandBuffer, layout: vk::ImageLayout) {
        transition(
            &self.context.device,
            commands,
            self.image,
            self.aspect,
            self.layout,
            layout,
        );
        self.layout = layout;
    }
}

/// Every level and layer of an image.
pub(in crate::services::platform) fn range(
    aspect: vk::ImageAspectFlags,
) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(aspect)
        .level_count(vk::REMAINING_MIP_LEVELS)
        .layer_count(vk::REMAINING_ARRAY_LAYERS)
}

pub(in crate::services::platform) fn layers(
    aspect: vk::ImageAspectFlags,
) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers::default()
        .aspect_mask(aspect)
        .layer_count(1)
}

/// A full barrier between two layouts of one image (every stage and access: these commands are
/// submitted and waited on one at a time).
pub(in crate::services::platform) fn transition(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    if from == to {
        return;
    }
    let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
    let barrier = [vk::ImageMemoryBarrier::default()
        .src_access_mask(if from == vk::ImageLayout::UNDEFINED {
            vk::AccessFlags::empty()
        } else {
            all
        })
        .dst_access_mask(all)
        .old_layout(from)
        .new_layout(to)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range(aspect))];
    let stages = vk::PipelineStageFlags::ALL_COMMANDS;
    let none = vk::DependencyFlags::empty();
    // SAFETY: the command buffer is recording and the image is live on this device.
    unsafe { device.cmd_pipeline_barrier(commands, stages, stages, none, &[], &[], &barrier) };
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: the handles are owned here and no submitted work still uses them (callers
        // wait for their submissions).
        unsafe {
            self.context.device.destroy_image_view(self.view, None);
            self.context.device.destroy_image(self.image, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}
