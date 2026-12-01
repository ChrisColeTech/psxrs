use ash::vk;

use crate::model::fit;
use crate::services::platform::resources::{Image, layers, range, transition};

/// Clears the back buffer to black and blits the source into its largest centred fit, then
/// leaves the back buffer ready to present.
pub(super) fn draw(
    device: &ash::Device,
    buffer: vk::CommandBuffer,
    target: vk::Image,
    extent: vk::Extent2D,
    source: Option<&mut Image>,
) {
    let color = vk::ImageAspectFlags::COLOR;
    let (undefined, writing) = (
        vk::ImageLayout::UNDEFINED,
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    );
    transition(device, buffer, target, color, undefined, writing);
    let black = vk::ClearColorValue {
        float32: [0.0, 0.0, 0.0, 1.0],
    };
    let whole = [range(color)];
    // SAFETY: the buffer is recording; the image is in the layout the barrier just set.
    unsafe { device.cmd_clear_color_image(buffer, target, writing, &black, &whole) };
    if let Some(source) = source {
        let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        source.transition(buffer, reading);
        let from = source.extent;
        let (x, y, width, height) = fit((from.width, from.height), (extent.width, extent.height));
        let corner = |x: u32, y: u32| vk::Offset3D {
            x: x as i32,
            y: y as i32,
            z: 0,
        };
        let far = |x: u32, y: u32| vk::Offset3D {
            z: 1,
            ..corner(x, y)
        };
        let region = [vk::ImageBlit::default()
            .src_subresource(layers(color))
            .src_offsets([corner(0, 0), far(from.width, from.height)])
            .dst_subresource(layers(color))
            .dst_offsets([corner(x, y), far(x + width, y + height)])];
        let linear = vk::Filter::LINEAR;
        // SAFETY: both images are live and in the layouts named; the regions are inside them.
        unsafe {
            device.cmd_blit_image(
                buffer,
                source.image,
                reading,
                target,
                writing,
                &region,
                linear,
            )
        };
    }
    let shown = vk::ImageLayout::PRESENT_SRC_KHR;
    transition(device, buffer, target, color, writing, shown);
}
