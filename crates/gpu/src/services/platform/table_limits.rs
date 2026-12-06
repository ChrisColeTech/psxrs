//! Kept bindless tables (`render/tables.rs`): each a set of its own of one array, made with
//! update-after-bind and partially bound descriptors (Vulkan 1.2's
//! `descriptorBindingSampledImageUpdateAfterBind` and `descriptorBindingPartiallyBound`, both
//! turned on where the device has them), so a set stays in use across batches and only
//! changed elements are written. The device's update-after-bind limits bound each table and a
//! pipeline's tables; past them a draw is refused by name.

use ash::vk;

use crate::model::Error;

/// The device's update-after-bind limits that kept tables meet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableLimits {
    /// Sampled images and samplers in one set: `maxDescriptorSetUpdateAfterBindSampledImages`,
    /// `maxDescriptorSetUpdateAfterBindSamplers`.
    pub set: [u32; 2],
    /// The same, for all the sets one stage sees: `maxPerStageDescriptorUpdateAfterBind*`.
    pub stage: [u32; 2],
    /// `maxPerStageUpdateAfterBindResources`.
    pub resources: u32,
    /// `maxUpdateAfterBindDescriptorsInAllPools`.
    pub all_pools: u32,
}

impl TableLimits {
    /// The limits, where the device has both features.
    pub fn of(
        features: &vk::PhysicalDeviceVulkan12Features<'_>,
        properties: &vk::PhysicalDeviceDescriptorIndexingProperties<'_>,
    ) -> Option<Self> {
        let on = features.descriptor_binding_sampled_image_update_after_bind == vk::TRUE
            && features.descriptor_binding_partially_bound == vk::TRUE;
        on.then_some(Self {
            set: [
                properties.max_descriptor_set_update_after_bind_sampled_images,
                properties.max_descriptor_set_update_after_bind_samplers,
            ],
            stage: [
                properties.max_per_stage_descriptor_update_after_bind_sampled_images,
                properties.max_per_stage_descriptor_update_after_bind_samplers,
            ],
            resources: properties.max_per_stage_update_after_bind_resources,
            all_pools: properties.max_update_after_bind_descriptors_in_all_pools,
        })
    }

    /// Refuses a table of `count` descriptors of `kind` past the set limit, then the tables a
    /// pipeline's stage sees (`tables`: each table's type and count), past the stage limits.
    pub fn check(&self, tables: &[(vk::DescriptorType, u32)]) -> Result<(), Error> {
        let index = |kind| usize::from(kind == vk::DescriptorType::SAMPLER);
        let mut sums = [0_u64; 2];
        for (kind, count) in tables {
            let at = index(*kind);
            if *count > self.set[at] {
                return Err(Error::Unsupported(format!(
                    "a bindless table of {count} {kind:?}s, past the device's {} in a set",
                    self.set[at]
                )));
            }
            sums[at] += u64::from(*count);
        }
        let all = sums[0] + sums[1];
        let past = (0..2).find(|at| sums[*at] > u64::from(self.stage[*at]));
        if let Some(at) = past {
            return Err(Error::Unsupported(format!(
                "bindless tables of {} descriptors for one stage, past the device's {}",
                sums[at], self.stage[at]
            )));
        }
        if all > u64::from(self.resources) {
            return Err(Error::Unsupported(format!(
                "bindless tables of {all} descriptors for one stage, past the device's {} \
                 resources",
                self.resources
            )));
        }
        Ok(())
    }
}
