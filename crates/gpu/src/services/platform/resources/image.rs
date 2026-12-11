use std::sync::Arc;

use ash::vk;

use super::barriers::{barrier, transition};
use super::image_allocation::Allocation;
use super::image_blocks::ImageBlocks;
use super::view_cache::{ImageView, Views};
use super::view_key::ViewKey;
use crate::model::Error;
use crate::services::platform::context::Context;

/// How many levels and layers an image has, and a volume's depth.
#[derive(Clone, Copy)]
pub(in crate::services::platform) struct Parts {
    pub levels: u32,
    pub layers: u32,
    /// `None` is a 2D image.
    pub depth: Option<u32>,
    /// A 1D image (one texel high), which 1D views need.
    pub line: bool,
    /// The formats views may have besides the image's own (`R32ui` over 32-bit floats, a
    /// target's other number types); empty when only its own. The image is mutable then, with
    /// this format list and its own format.
    pub views: &'static [vk::Format],
}

/// A device image with its memory and a whole-image view; `layout` is where the last command
/// left it.
pub(in crate::services::platform) struct Image {
    allocation: Arc<Allocation>,
    views: Views,
    pub image: vk::Image,
    /// The size of its memory, and the memory type it was allocated from.
    pub bytes: u64,
    #[cfg(test)]
    pub memory_type: u32,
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
            line: false,
            views: &[],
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
        let shape = (format, extent, parts);
        Self::with_parts_in(context, shape, (usage, aspect), None)
    }

    /// As `with_parts`, its memory cut from `blocks` when it fits one (`image_blocks.rs`).
    pub fn with_parts_in(
        context: &Arc<Context>,
        (format, extent, parts): (vk::Format, vk::Extent2D, Parts),
        (usage, aspect): (vk::ImageUsageFlags, vk::ImageAspectFlags),
        blocks: Option<&ImageBlocks>,
    ) -> Result<Self, Error> {
        let (image_type, view_type) = match (parts.depth, parts.line, parts.layers) {
            (Some(_), _, _) => (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D),
            (None, true, 1) => (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D),
            (None, true, _) => (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D_ARRAY),
            (None, false, 1) => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D),
            (None, false, _) => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D_ARRAY),
        };
        let mut listed: Vec<vk::Format> = parts.views.to_vec();
        if !listed.is_empty() && !listed.contains(&format) {
            listed.push(format);
        }
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&listed);
        let mut flags = match listed.is_empty() {
            false => vk::ImageCreateFlags::MUTABLE_FORMAT,
            true => vk::ImageCreateFlags::empty(),
        };
        // Storage the image's own format lacks is for a view in another format of its list.
        let features = context.format_features(format);
        let lacks = !features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE);
        if !listed.is_empty() && lacks && usage.contains(vk::ImageUsageFlags::STORAGE) {
            flags |= vk::ImageCreateFlags::EXTENDED_USAGE;
        }
        let mut info = vk::ImageCreateInfo::default()
            .flags(flags)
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
        if !listed.is_empty() {
            info = info.push_next(&mut list);
        }
        let made = (&info, &listed[..]);
        let allocation = Allocation::create(context, made, (view_type, aspect), blocks)?;
        Ok(Self {
            image: allocation.image,
            bytes: allocation.bytes,
            #[cfg(test)]
            memory_type: allocation.memory_type,
            views: Views::new(allocation.clone()),
            allocation,
            extent,
            aspect,
            layout: vk::ImageLayout::UNDEFINED,
        })
    }

    /// The view of the whole image.
    pub fn view(&self) -> vk::ImageView {
        self.allocation.view
    }

    /// This allocation's view; the returned owner keeps both the view and its parent alive.
    pub fn sampled_view(&self, key: ViewKey) -> Result<Arc<ImageView>, Error> {
        self.views.get(key)
    }

    #[cfg(test)]
    pub fn view_creations(&self) -> u64 {
        self.views
            .created
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(test)]
    pub fn test_view_limit(&mut self, limit: usize) {
        self.views.test_limit(limit);
    }

    /// A weak observation: this probe cannot keep an allocation alive for a broken view lease.
    #[cfg(test)]
    pub fn test_allocation_owners(&self) -> impl Fn() -> usize + use<> {
        let weak = Arc::downgrade(&self.allocation);
        move || weak.strong_count()
    }

    /// Records a barrier between everything before and everything after it, with the change
    /// to `layout`. Two draws into one target need it even when the layout stays as it is:
    /// nothing else orders two rendering passes.
    pub fn attach(&mut self, commands: vk::CommandBuffer, layout: vk::ImageLayout) {
        barrier(
            &self.allocation.context.device,
            commands,
            self.image,
            self.aspect,
            self.layout,
            layout,
        );
        self.layout = layout;
    }

    /// Records a layout change from where the image is to `layout`.
    pub fn transition(&mut self, commands: vk::CommandBuffer, layout: vk::ImageLayout) {
        transition(
            &self.allocation.context.device,
            commands,
            self.image,
            self.aspect,
            self.layout,
            layout,
        );
        self.layout = layout;
    }
}
