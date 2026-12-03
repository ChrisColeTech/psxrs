//! Independent P02 creation inputs and fresh Vulkan owners; no production key constructors.
use crate::services::platform::{context::Context, resources::ImageView};
use crate::services::renderer::request::SamplerSpec;
use ash::vk;
use std::{cell::Cell, rc::Rc, sync::Arc};

pub fn sampler_info(spec: &SamplerSpec, greatest: Option<f32>) -> vk::SamplerCreateInfo<'static> {
    let anisotropy = spec.anisotropy.zip(greatest);
    vk::SamplerCreateInfo::default()
        .anisotropy_enable(anisotropy.is_some())
        .max_anisotropy(anisotropy.map_or(1.0, |(wanted, greatest)| wanted.min(greatest)))
        .mag_filter(spec.magnify)
        .min_filter(spec.minify)
        .mipmap_mode(spec.mip)
        .address_mode_u(spec.address[0])
        .address_mode_v(spec.address[1])
        .address_mode_w(spec.address[2])
        .min_lod(spec.levels[0])
        .max_lod(spec.levels[1])
        .mip_lod_bias(spec.bias)
}

pub fn view_info(image: vk::Image, swapped: bool) -> vk::ImageViewCreateInfo<'static> {
    use vk::ComponentSwizzle as Swizzle;
    // This fixture's independent expected interpretation of RGBA8 and B/G/R/A descriptors.
    // Do not call ViewKey, target_channels, or inspect a production-created view here.
    vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_UNORM)
        .components(vk::ComponentMapping {
            r: if swapped { Swizzle::B } else { Swizzle::R },
            g: Swizzle::G,
            b: if swapped { Swizzle::R } else { Swizzle::B },
            a: Swizzle::A,
        })
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: vk::REMAINING_MIP_LEVELS,
            base_array_layer: 0,
            layer_count: vk::REMAINING_ARRAY_LAYERS,
        })
}

#[derive(Default)]
pub struct Counts {
    pub created: [Cell<usize>; 2],
    pub destroyed: [Cell<usize>; 2],
}

pub struct OneShot {
    context: Arc<Context>,
    // Only a parent lifetime lease; this view's handle is never sampled by the reference draw.
    _parent: Arc<ImageView>,
    pub sampler: vk::Sampler,
    pub view: vk::ImageView,
    counts: Rc<Counts>,
}
impl OneShot {
    pub fn create(
        context: &Arc<Context>,
        image: vk::Image,
        parent: Arc<ImageView>,
        spec: &SamplerSpec,
        swapped: bool,
        counts: &Rc<Counts>,
    ) -> Self {
        let mut owned = Self {
            context: context.clone(),
            _parent: parent,
            sampler: vk::Sampler::null(),
            view: vk::ImageView::null(),
            counts: counts.clone(),
        };
        // SAFETY: independent P02 info has no borrowed pointers; partial construction is owned.
        owned.sampler = unsafe {
            context
                .device
                .create_sampler(&sampler_info(spec, context.max_anisotropy), None)
        }
        .expect("one-shot sampler");
        counts.created[0].set(counts.created[0].get() + 1);
        // SAFETY: parent keeps the same RGBA8 single-layer image alive; info covers that image.
        owned.view = unsafe {
            context
                .device
                .create_image_view(&view_info(image, swapped), None)
        }
        .expect("one-shot view");
        counts.created[1].set(counts.created[1].get() + 1);
        owned
    }
}
impl Drop for OneShot {
    fn drop(&mut self) {
        // SAFETY: fixture retains this owner until successful finish; parent outlives view destroy.
        unsafe {
            if self.view != vk::ImageView::null() {
                self.context.device.destroy_image_view(self.view, None);
                self.counts.destroyed[1].set(self.counts.destroyed[1].get() + 1);
            }
            if self.sampler != vk::Sampler::null() {
                self.context.device.destroy_sampler(self.sampler, None);
                self.counts.destroyed[0].set(self.counts.destroyed[0].get() + 1);
            }
        }
    }
}

#[path = "object_inputs.rs"]
mod tests;
