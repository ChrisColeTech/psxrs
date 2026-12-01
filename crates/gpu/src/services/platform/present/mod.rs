//! Showing frames: the device on physical device 1, a swapchain on the player's window when
//! there is one (the window belongs to this process), and the path from a display surface's
//! bytes to the screen (staging buffer, device image, letterboxed blit into the swapchain).
//! Without a window the surface is still uploaded, and nothing is shown.

mod blit;
mod from_target;
mod surface_choice;
mod swapchain;

use std::sync::Arc;

use ash::vk;

use super::context::Context;
use super::resources::{Commands, HostBuffer, Image, layers};
use crate::constants::PHYSICAL_DEVICE_INDEX;
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::shown::Shown;
use swapchain::Swapchain;

struct Upload {
    shape: SurfaceShape,
    staging: HostBuffer,
    image: Image,
    /// The image was copied from a render target, and the staging buffer does not hold it.
    from_target: bool,
}

pub(crate) struct Presenter {
    commands: Commands,
    upload: Option<Upload>,
    swapchain: Option<Swapchain>,
    context: Arc<Context>,
    /// The frames that reached the window.
    pub shown: Shown,
}

impl Presenter {
    /// `window` is the player's window handle; `None` runs without a window.
    pub fn create(window: Option<isize>) -> Result<Self, Error> {
        let context = Arc::new(Context::create_for(
            PHYSICAL_DEVICE_INDEX,
            window.is_some(),
        )?);
        let swapchain = window
            .map(|window| Swapchain::create(&context, window))
            .transpose()?;
        Ok(Self {
            commands: Commands::create(&context)?,
            upload: None,
            swapchain,
            context,
            shown: Shown::default(),
        })
    }

    pub fn device_name(&self) -> Result<String, Error> {
        self.context.device_name()
    }

    /// The device, for what else draws on it.
    pub fn context(&self) -> &Arc<Context> {
        &self.context
    }

    pub fn has_window(&self) -> bool {
        self.swapchain.is_some()
    }

    /// Makes sure the image and its staging buffer are for surfaces of this shape.
    fn hold(&mut self, shape: SurfaceShape) -> Result<(), Error> {
        let bytes = shape.byte_count()?;
        if self.upload.as_ref().is_none_or(|held| held.shape != shape) {
            self.upload = None;
            let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC;
            let extent = vk::Extent2D {
                width: shape.width,
                height: shape.height,
            };
            let color = vk::ImageAspectFlags::COLOR;
            self.upload = Some(Upload {
                shape,
                staging: HostBuffer::create(
                    &self.context,
                    bytes,
                    vk::BufferUsageFlags::TRANSFER_SRC,
                )?,
                image: Image::create(&self.context, format(shape.format), extent, usage, color)?,
                from_target: false,
            });
        }
        Ok(())
    }

    /// Shows the image in the window, when there is one.
    fn show(&mut self) -> Result<(), Error> {
        if let (Some(swapchain), Some(upload)) = (self.swapchain.as_mut(), self.upload.as_mut())
            && swapchain.present(&mut self.commands, Some(&mut upload.image))?
        {
            self.shown.add();
        }
        Ok(())
    }

    /// Uploads a surface whose bytes `fill` writes (pitch x height texels) and shows it.
    pub fn present_surface(
        &mut self,
        shape: SurfaceShape,
        fill: impl FnOnce(&mut [u8]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.hold(shape)?;
        let Some(upload) = self.upload.as_mut() else {
            return Err(Error::Driver("the upload image was not created".into()));
        };
        fill(upload.staging.bytes_mut())?;
        let (device, staging) = (self.context.device.clone(), upload.staging.buffer);
        let image = &mut upload.image;
        self.commands.run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            image.transition(buffer, writing);
            let region = [vk::BufferImageCopy::default()
                .buffer_row_length(shape.pitch)
                .image_subresource(layers(vk::ImageAspectFlags::COLOR))
                .image_extent(image.extent.into())];
            // SAFETY: the staging buffer holds pitch x height texels, the image is in the
            // transfer layout, and the region is the whole image.
            unsafe {
                device.cmd_copy_buffer_to_image(buffer, staging, image.image, writing, &region)
            };
            Ok(())
        })?;
        upload.from_target = false;
        self.show()
    }

    /// Shows a black frame.
    pub fn present_blank(&mut self) -> Result<(), Error> {
        if let Some(swapchain) = self.swapchain.as_mut() {
            swapchain.present(&mut self.commands, None)?;
        }
        Ok(())
    }
}

fn format(format: DisplayFormat) -> vk::Format {
    match format {
        DisplayFormat::Bgra8Srgb => vk::Format::B8G8R8A8_SRGB,
        DisplayFormat::Rgba8Srgb => vk::Format::R8G8B8A8_SRGB,
    }
}
