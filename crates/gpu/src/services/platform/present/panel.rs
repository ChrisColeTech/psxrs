//! The player's painted panel, presented through the swapchain: once a window has had one,
//! nothing painted on the window itself can be seen. The panel has its own image, so the last
//! frame stays as it was for captures and frame dumps.

use ash::vk;

use super::{Presenter, format};
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::platform::resources::{HostBuffer, Image, layers};

/// How long the panel waits for a back buffer before it says that it could not be shown.
const ACQUIRE_NANOSECONDS: u64 = 1_000_000_000;

impl Presenter {
    /// Shows the panel, and no frame after it; false when the window could not show it yet.
    pub fn present_panel(&mut self, width: u32, height: u32, bgra: &[u8]) -> Result<bool, Error> {
        self.panel = true;
        let shape = SurfaceShape {
            format: DisplayFormat::Bgra8Srgb,
            width,
            height,
            pitch: width,
        };
        let bytes = shape.byte_count()?;
        if bytes == 0 || bytes != bgra.len() as u64 {
            return Err(Error::Request(format!(
                "a {width} x {height} panel of {} bytes",
                bgra.len()
            )));
        }
        let Some(swapchain) = self.swapchain.as_mut() else {
            return Err(Error::Request("a panel without a window".into()));
        };
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC;
        let (extent, color) = (vk::Extent2D { width, height }, vk::ImageAspectFlags::COLOR);
        let source = vk::BufferUsageFlags::TRANSFER_SRC;
        let mut staging = HostBuffer::create(&self.context, bytes, source)?;
        staging.bytes_mut()[..bgra.len()].copy_from_slice(bgra);
        let mut image = Image::create(&self.context, format(shape.format), extent, usage, color)?;
        let device = self.context.device.clone();
        self.commands.run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            image.transition(buffer, writing);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(color))
                .image_extent(image.extent.into())];
            // SAFETY: the staging buffer holds width x height texels (checked above), the image
            // is in the transfer layout, and the region is the whole image.
            unsafe {
                device.cmd_copy_buffer_to_image(
                    buffer,
                    staging.buffer,
                    image.image,
                    writing,
                    &region,
                )
            };
            Ok(())
        })?;
        swapchain.present(
            &mut self.commands,
            Some(&mut image),
            &mut None,
            ACQUIRE_NANOSECONDS,
        )
    }
}
