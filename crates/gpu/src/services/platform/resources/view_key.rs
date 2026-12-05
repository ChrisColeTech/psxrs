//! A view's complete creation input, apart from its owning image allocation.
use ash::vk;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::services::platform) struct ViewKey {
    pub flags: vk::ImageViewCreateFlags,
    pub kind: vk::ImageViewType,
    pub format: vk::Format,
    pub channels: [vk::ComponentSwizzle; 4],
    pub aspect: vk::ImageAspectFlags,
    pub levels: [u32; 2],
    pub layers: [u32; 2],
    /// What the view is used for, when it is less than its image's usage (a view in another
    /// format than its image's that this format can't do all of); empty for the image's own.
    pub usage: vk::ImageUsageFlags,
}
impl ViewKey {
    pub fn new(
        kind: vk::ImageViewType,
        format: vk::Format,
        channels: vk::ComponentMapping,
        aspect: vk::ImageAspectFlags,
        levels: (u32, u32),
        layers: (u32, u32),
    ) -> Self {
        Self {
            flags: vk::ImageViewCreateFlags::empty(),
            kind,
            format,
            channels: [channels.r, channels.g, channels.b, channels.a],
            aspect,
            levels: [levels.0, levels.1],
            layers: [layers.0, layers.1],
            usage: vk::ImageUsageFlags::empty(),
        }
    }

    /// The same view, used only for sampling.
    pub fn sampled_only(self) -> Self {
        Self {
            usage: vk::ImageUsageFlags::SAMPLED,
            ..self
        }
    }
    pub fn info(&self, image: vk::Image) -> vk::ImageViewCreateInfo<'static> {
        let Self {
            flags,
            kind,
            format,
            channels,
            aspect,
            levels,
            layers,
            usage: _,
        } = *self;
        let [r, g, b, a] = channels;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(aspect)
            .base_mip_level(levels[0])
            .level_count(levels[1])
            .base_array_layer(layers[0])
            .layer_count(layers[1]);
        vk::ImageViewCreateInfo::default()
            .flags(flags)
            .image(image)
            .view_type(kind)
            .format(format)
            .components(vk::ComponentMapping { r, g, b, a })
            .subresource_range(range)
    }
}

#[cfg(test)]
#[path = "tests/view_key.rs"]
mod tests;
