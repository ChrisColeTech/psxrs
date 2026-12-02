use ash::vk;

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

/// A full barrier between two layouts of one image (every stage and access). **Between two
/// uses in the same layout there is none**, so both may only read it.
pub(in crate::services::platform) fn transition(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    if from != to {
        barrier(device, commands, image, aspect, from, to);
    }
}

/// A barrier as `barrier` recorded it: the image, its layouts, and the access and stages
/// before and after it. Tests read them in recording order (`render/tests/barriers.rs`).
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::services::platform) struct Recorded {
    pub image: vk::Image,
    pub layouts: [vk::ImageLayout; 2],
    pub access: [vk::AccessFlags; 2],
    pub stages: [vk::PipelineStageFlags; 2],
}

#[cfg(test)]
thread_local! {
    /// Every barrier recorded on this thread since the last test emptied it.
    pub(in crate::services::platform) static RECORDED: std::cell::RefCell<Vec<Recorded>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// As `transition`, and there is a barrier between two uses in the same layout too.
pub(super) fn barrier(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
    let source = match from {
        vk::ImageLayout::UNDEFINED => vk::AccessFlags::empty(),
        _ => all,
    };
    let stages = vk::PipelineStageFlags::ALL_COMMANDS;
    #[cfg(test)]
    RECORDED.with_borrow_mut(|recorded| {
        recorded.push(Recorded {
            image,
            layouts: [from, to],
            access: [source, all],
            stages: [stages; 2],
        })
    });
    let barrier = [vk::ImageMemoryBarrier::default()
        .src_access_mask(source)
        .dst_access_mask(all)
        .old_layout(from)
        .new_layout(to)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range(aspect))];
    let none = vk::DependencyFlags::empty();
    // SAFETY: the command buffer is recording and the image is live on this device.
    unsafe { device.cmd_pipeline_barrier(commands, stages, stages, none, &[], &[], &barrier) };
}
