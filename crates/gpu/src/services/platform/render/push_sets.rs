//! A draw's last stage set pushed into its command buffer instead of allocated and written
//! (REC-FL change 2, `VK_KHR_push_descriptor`; FLWIN-REF item 7). A pipeline layout holds at
//! most one pushed set, so only the last stage's is (the pixel stage's when it has one): its
//! writes are kept by the draw's objects (`sets.rs`) and pushed as it is recorded, which saves
//! the recorder that set's allocation and its `vkUpdateDescriptorSets`. A device without the
//! extension, or a set with more descriptors than it pushes, or of a kind it can't push,
//! allocates every set as before.

use ash::vk;

use super::descriptor_writes::Writes;
use super::key_parts::Bindings;
use super::layouts::Pipeline;
use super::pipeline_key::PipelineKey;
use crate::services::platform::context::Context;

/// Whether the pipeline's last stage set is pushed.
pub(super) fn last_pushed(context: &Context, key: &PipelineKey) -> bool {
    let last = (key.pixel.as_ref()).map_or(&key.vertex.1, |(_, bindings)| bindings);
    pushed(context.supported.extras.push_most, last)
}

/// A stage set's layout's flags.
pub(super) fn layout_flags(pushed: bool) -> vk::DescriptorSetLayoutCreateFlags {
    match pushed {
        true => vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR,
        false => vk::DescriptorSetLayoutCreateFlags::empty(),
    }
}

/// Whether a stage set with these bindings is pushed on a device that pushes `most`.
pub(super) fn pushed(most: u32, bindings: &Bindings) -> bool {
    let total: u64 = bindings.iter().map(|(_, _, count)| u64::from(*count)).sum();
    let dynamic = [
        vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC,
        vk::DescriptorType::STORAGE_BUFFER_DYNAMIC,
        vk::DescriptorType::INLINE_UNIFORM_BLOCK,
    ];
    let pushable = bindings.iter().all(|(_, kind, _)| !dynamic.contains(kind));
    most > 0 && total <= u64::from(most) && pushable
}

/// Binds a draw's allocated sets around its pushed one, and pushes that.
///
/// # Safety
/// The buffer is recording; the sets, the layout and what the writes show outlive its
/// submission.
pub(super) unsafe fn bind(
    device: &ash::Device,
    pushes: Option<&ash::khr::push_descriptor::Device>,
    buffer: vk::CommandBuffer,
    pipeline: &Pipeline,
    (sets, pushed): (&[vk::DescriptorSet], Option<&Writes>),
) {
    let graphics = vk::PipelineBindPoint::GRAPHICS;
    let layout = pipeline.layout;
    let (Some(at), Some(pushes)) = (pipeline.pushed, pushes) else {
        // SAFETY: as the caller's.
        unsafe { device.cmd_bind_descriptor_sets(buffer, graphics, layout, 0, sets, &[]) };
        return;
    };
    let (before, after) = sets.split_at(at.min(sets.len()));
    // SAFETY: as the caller's; the pushed set's writes name no set, and their infos live
    // through the call.
    unsafe {
        if !before.is_empty() {
            device.cmd_bind_descriptor_sets(buffer, graphics, layout, 0, before, &[]);
        }
        if let Some(writes) = pushed {
            let set = at as u32;
            writes.apply(vk::DescriptorSet::null(), |writes| {
                pushes.cmd_push_descriptor_set(buffer, graphics, layout, set, writes);
            });
        }
        if !after.is_empty() {
            let first = at as u32 + 1;
            device.cmd_bind_descriptor_sets(buffer, graphics, layout, first, after, &[]);
        }
    }
}
