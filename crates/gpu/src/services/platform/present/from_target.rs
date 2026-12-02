//! A flip whose picture is a render target: its texels are copied to the presenter's image on
//! the device, bit for bit, as guest memory would hold them. They are read back only for
//! whoever asks for the frame (a capture or a frame dump).

use ash::vk;

use super::Presenter;
use crate::model::{Error, SurfaceShape};
use crate::services::phases::{Phase, timed};
use crate::services::platform::RenderDevice;
use crate::services::platform::resources::{HostBuffer, four_byte_texels, layers};

/// Refuses a flip of a target whose texels don't have four bytes, as a display buffer's do:
/// the copy between the two formats would be invalid.
fn check(format: vk::Format, address: u64) -> Result<(), Error> {
    match four_byte_texels(format) {
        true => Ok(()),
        false => Err(Error::Unsupported(format!(
            "a flip of the target at {address:#x}, whose format is {format:?}"
        ))),
    }
}

impl Presenter {
    /// Shows the top-left `shape` of the colour target at `address`; false when nothing was
    /// rendered there.
    pub fn present_target(
        &mut self,
        renderer: &mut RenderDevice,
        address: u64,
        shape: SurfaceShape,
    ) -> Result<bool, Error> {
        let Some((format, target)) = renderer.shown(address) else {
            return Ok(false);
        };
        check(format, address)?;
        if shape.width > target.extent.width || shape.height > target.extent.height {
            return Err(Error::Unsupported(format!(
                "the {} x {} display buffer at {address:#x} is larger than the target rendered \
                 there",
                shape.width, shape.height
            )));
        }
        self.hold(shape)?;
        let Some(upload) = self.upload.as_mut() else {
            return Err(Error::Driver("the upload image was not created".into()));
        };
        let (device, image) = (self.context.device.clone(), &mut upload.image);
        self.commands.run(None, None, |buffer| {
            let (reading, writing) = (
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            );
            target.transition(buffer, reading);
            image.transition(buffer, writing);
            let color = layers(vk::ImageAspectFlags::COLOR);
            let region = [vk::ImageCopy::default()
                .src_subresource(color)
                .dst_subresource(color)
                .extent(image.extent.into())];
            // SAFETY: both images are live, in the layouts named and of four-byte colour
            // formats, whose texels a copy keeps; the region is inside both. The target's
            // format and size were checked above, and display formats have four bytes.
            unsafe {
                device.cmd_copy_image(buffer, target.image, reading, image.image, writing, &region);
            }
            Ok(())
        })?;
        upload.from_target = true;
        self.show()?;
        Ok(true)
    }

    /// The surface last shown: its shape and its bytes as they were presented.
    pub fn last_surface(&mut self) -> Result<Option<(SurfaceShape, Vec<u8>)>, Error> {
        let Some(upload) = self.upload.as_mut() else {
            return Ok(None);
        };
        if !upload.from_target {
            return Ok(Some((upload.shape, upload.staging.bytes().to_vec())));
        }
        // Read back as tight rows.
        let shape = SurfaceShape {
            pitch: upload.shape.width,
            ..upload.shape
        };
        let bytes = shape.byte_count()?;
        let staging = HostBuffer::read_back(&self.context, bytes)?;
        let (device, image) = (self.context.device.clone(), &mut upload.image);
        timed(Phase::ReadBack, || {
            self.commands.run(None, None, |buffer| {
                let reading = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
                image.transition(buffer, reading);
                let region = [vk::BufferImageCopy::default()
                    .image_subresource(layers(vk::ImageAspectFlags::COLOR))
                    .image_extent(image.extent.into())];
                // SAFETY: the image is in the transfer layout, the region is all of it, and
                // the buffer holds its four-byte texels.
                unsafe {
                    device.cmd_copy_image_to_buffer(
                        buffer,
                        image.image,
                        reading,
                        staging.buffer,
                        &region,
                    );
                }
                Ok(())
            })?;
            Ok(Some((shape, staging.bytes()[..bytes as usize].to_vec())))
        })
    }
}

#[cfg(test)]
#[path = "tests/from_target.rs"]
mod tests;
