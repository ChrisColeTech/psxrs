//! The arena's only Vulkan calls. The CPU fixture implements this boundary with checked handles.
use super::descriptor_capacity::{Capacity, KINDS};
use crate::constants::descriptors as words;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use ash::vk;
use std::sync::Arc;

pub(super) trait DescriptorDevice: Send + Sync {
    fn create(&self, capacity: Capacity) -> Result<vk::DescriptorPool, Error>;
    fn allocate(
        &self,
        pool: vk::DescriptorPool,
        layouts: &[vk::DescriptorSetLayout],
    ) -> Result<Vec<vk::DescriptorSet>, Error>;
    fn reset(&self, pool: vk::DescriptorPool) -> Result<(), Error>;
    fn destroy(&self, pool: vk::DescriptorPool);
}

pub(super) struct VulkanDescriptors(pub Arc<Context>);

impl DescriptorDevice for VulkanDescriptors {
    fn create(&self, capacity: Capacity) -> Result<vk::DescriptorPool, Error> {
        let sizes: Vec<_> = KINDS
            .into_iter()
            .zip(capacity.kinds)
            .filter(|(_, count)| *count != 0)
            .map(|(ty, count)| {
                vk::DescriptorPoolSize::default()
                    .ty(ty)
                    .descriptor_count(count)
            })
            .collect();
        let info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(capacity.sets)
            .pool_sizes(&sizes);
        // SAFETY: sizes are live; the arena owns the pool. No individual frees/update-after-bind.
        unsafe { self.0.device.create_descriptor_pool(&info, None) }
            .map_err(|error| vk_error(words::CREATE, error))
    }

    fn allocate(
        &self,
        pool: vk::DescriptorPool,
        layouts: &[vk::DescriptorSetLayout],
    ) -> Result<Vec<vk::DescriptorSet>, Error> {
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(pool)
            .set_layouts(layouts);
        // SAFETY: caller holds the pool and live pipeline layouts, and never updates a live set.
        unsafe { self.0.device.allocate_descriptor_sets(&info) }
            .map_err(|error| vk_error(words::ALLOCATE, error))
    }

    fn reset(&self, pool: vk::DescriptorPool) -> Result<(), Error> {
        // SAFETY: the arena requires completion/discard and zero outstanding set leases.
        unsafe {
            self.0
                .device
                .reset_descriptor_pool(pool, vk::DescriptorPoolResetFlags::empty())
        }
        .map_err(|error| vk_error(words::RESET, error))
    }

    fn destroy(&self, pool: vk::DescriptorPool) {
        // SAFETY: the last pool owner is gone only after commands finish or are discarded.
        // An uncertain submission quarantines the complete renderer, including these owners.
        unsafe { self.0.device.destroy_descriptor_pool(pool, None) };
    }
}
