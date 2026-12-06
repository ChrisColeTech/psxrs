//! One kept table on the device (`tables.rs`): a set of one array binding, update-after-bind
//! and partially bound (`table_limits.rs`), sized to the table's elements, in a pool of its own.
//! Every element is written when it is made, the null image or the sampler of zeros, and from
//! then on only the elements that change.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use crate::model::descriptors::Texture;

use super::super::sampler_cache::Sampler;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::resources::{Image, ImageView};

/// The stages a table's set is seen from: every table layout has them, so a pipeline's layout
/// and the table's own are made alike (Vulkan's compatible set layouts).
pub(in crate::services::platform::render) fn stages(context: &Context) -> vk::ShaderStageFlags {
    let mesh = match context.supported.mesh {
        Some(_) => vk::ShaderStageFlags::MESH_EXT,
        None => vk::ShaderStageFlags::empty(),
    };
    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT | mesh
}

/// A table's set layout: binding 0, `count` descriptors of `kind`.
pub(in crate::services::platform::render) fn layout(
    context: &Context,
    kind: vk::DescriptorType,
    count: u32,
) -> Result<vk::DescriptorSetLayout, Error> {
    let binding = [vk::DescriptorSetLayoutBinding::default()
        .binding(0)
        .descriptor_type(kind)
        .descriptor_count(count)
        .stage_flags(stages(context))];
    let flags =
        [vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
            | vk::DescriptorBindingFlags::PARTIALLY_BOUND];
    let mut binding_flags =
        vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&flags);
    let info = vk::DescriptorSetLayoutCreateInfo::default()
        .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
        .bindings(&binding)
        .push_next(&mut binding_flags);
    // SAFETY: info points at live arrays; the caller destroys the layout.
    unsafe { context.device.create_descriptor_set_layout(&info, None) }
        .map_err(|error| vk_error("a bindless table's set layout", error))
}

/// A T#'s image as a table's element shows it: kept alive while any element or draw has it.
/// A render target's is a view of the target's own image, sampled in the feedback-loop layout
/// (`table_targets.rs`).
pub(crate) struct TableImage {
    /// Held for the view; a target's image is the target's.
    pub(in crate::services::platform::render) _image: Option<Arc<Image>>,
    pub(in crate::services::platform::render) view: Arc<ImageView>,
    pub(in crate::services::platform::render) layout: vk::ImageLayout,
    /// A target's address, its image when the view was made, and the T# that shows it.
    pub(in crate::services::platform::render) target: Option<(u64, vk::Image, Texture)>,
}

/// The elements a table holds. A sampler table's are written first by its first use, which
/// brings every one (`renderer/kept_tables.rs`); none is read before.
pub(in crate::services::platform::render) enum Elements {
    Images(Vec<Option<Arc<TableImage>>>),
    Samplers(Vec<Option<Arc<Sampler>>>),
}

pub(crate) struct DeviceTable {
    context: Arc<Context>,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    pub(in crate::services::platform::render) set: vk::DescriptorSet,
    /// The renderer's changes it has had (`TableUse::step`).
    pub(in crate::services::platform::render) step: u64,
    pub(in crate::services::platform::render) elements: Elements,
    /// The elements that show each render target, by its address.
    pub(in crate::services::platform::render) targets: HashMap<u64, Vec<u32>>,
}

impl DeviceTable {
    /// A table of `count` elements of `kind`: images, each the null image, or samplers.
    pub fn create(
        context: &Arc<Context>,
        count: u32,
        kind: vk::DescriptorType,
    ) -> Result<Self, Error> {
        let images = kind == vk::DescriptorType::SAMPLED_IMAGE;
        let mut table = Self {
            context: Arc::clone(context),
            layout: layout(context, kind, count)?,
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            step: 0,
            elements: match images {
                true => Elements::Images(vec![None; count as usize]),
                false => Elements::Samplers(vec![None; count as usize]),
            },
            targets: HashMap::new(),
        };
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(kind)
            .descriptor_count(count)];
        let info = vk::DescriptorPoolCreateInfo::default()
            .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND)
            .max_sets(1)
            .pool_sizes(&sizes);
        let device = &context.device;
        // SAFETY: sizes are live; the table owns the pool and destroys it in Drop.
        table.pool = unsafe { device.create_descriptor_pool(&info, None) }
            .map_err(|error| vk_error("a bindless table's pool", error))?;
        let layouts = [table.layout];
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(table.pool)
            .set_layouts(&layouts);
        // SAFETY: the pool and layout are live and the pool has room for this one set.
        let sets = unsafe { device.allocate_descriptor_sets(&info) }
            .map_err(|error| vk_error("a bindless table's set", error))?;
        table.set = sets.first().copied().unwrap_or_default();
        if images {
            let all: Vec<u32> = (0..count).collect();
            table.write(&all);
        }
        Ok(table)
    }

    /// Writes `elements` as the table holds them. The set's earlier draws have finished, or
    /// use none of these (`tables.rs` ends their batch first).
    pub fn write(&self, elements: &[u32]) {
        let reading = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let infos: Vec<vk::DescriptorImageInfo> = elements
            .iter()
            .map(|element| match &self.elements {
                Elements::Images(images) => {
                    let image = images.get(*element as usize).and_then(Option::as_ref);
                    vk::DescriptorImageInfo::default()
                        .image_view(image.map_or(vk::ImageView::null(), |it| it.view.handle))
                        .image_layout(image.map_or(reading, |it| it.layout))
                }
                Elements::Samplers(samplers) => {
                    let sampler = samplers.get(*element as usize).and_then(Option::as_ref);
                    vk::DescriptorImageInfo::default()
                        .sampler(sampler.map_or(vk::Sampler::null(), |it| it.handle))
                }
            })
            .collect();
        let kind = match self.elements {
            Elements::Images(_) => vk::DescriptorType::SAMPLED_IMAGE,
            Elements::Samplers(_) => vk::DescriptorType::SAMPLER,
        };
        // Runs of consecutive elements are one write each.
        let mut writes = Vec::new();
        let mut start = 0;
        while start < elements.len() {
            let mut end = start + 1;
            while end < elements.len() && elements[end] == elements[end - 1] + 1 {
                end += 1;
            }
            writes.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(0)
                    .dst_array_element(elements[start])
                    .descriptor_type(kind)
                    .image_info(&infos[start..end]),
            );
            start = end;
        }
        // SAFETY: the infos outlive the call, every view and sampler is held by the table, and
        // no pending work uses these elements.
        unsafe { self.context.device.update_descriptor_sets(&writes, &[]) };
    }
}

impl Drop for DeviceTable {
    fn drop(&mut self) {
        let device = &self.context.device;
        // SAFETY: the pool (and its set) and layout are owned here; draws hold the table until
        // their batch has finished.
        unsafe {
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
