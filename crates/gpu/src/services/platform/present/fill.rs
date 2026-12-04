//! What a present writes into the retained image before showing it: a render target's texels,
//! bit for bit, or a staged surface. Recorded in the same command buffer as the blit to the
//! back buffer when one was acquired (P07b), or alone when nothing is shown.
use ash::vk;

use crate::services::platform::resources::{Image, layers};

pub(super) enum Fill<'a> {
    /// The top-left of a colour target whose texels have four bytes, as the display's do.
    Target(&'a mut Image),
    /// A staging buffer of `pitch` texels a row.
    Staging { buffer: vk::Buffer, pitch: u32 },
}

/// Records the fill of `image` (the retained image), leaving it in the transfer-write layout;
/// a later read (the blit, a read-back) transitions it and so orders after the write.
pub(super) fn record(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    fill: Fill,
    image: &mut Image,
) {
    let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
    let color = layers(vk::ImageAspectFlags::COLOR);
    match fill {
        Fill::Target(target) => {
            let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            target.transition(buffer, reading);
            image.transition(buffer, writing);
            let region = [vk::ImageCopy::default()
                .src_subresource(color)
                .dst_subresource(color)
                .extent(image.extent.into())];
            // SAFETY: both images are live, in the layouts named and of four-byte colour
            // formats, whose texels a copy keeps; the caller checked the region is inside both.
            unsafe {
                device.cmd_copy_image(buffer, target.image, reading, image.image, writing, &region);
            }
        }
        Fill::Staging {
            buffer: staging,
            pitch,
        } => {
            image.transition(buffer, writing);
            let region = [vk::BufferImageCopy::default()
                .buffer_row_length(pitch)
                .image_subresource(color)
                .image_extent(image.extent.into())];
            // SAFETY: the staging buffer holds pitch x height texels, the image is in the
            // transfer layout, and the region is the whole image.
            unsafe {
                device.cmd_copy_buffer_to_image(buffer, staging, image.image, writing, &region)
            };
        }
    }
}
