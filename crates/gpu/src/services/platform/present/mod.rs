//! Showing frames: the device on physical device 1, a swapchain on the player's window when
//! there is one (the window belongs to this process), and the path from a display surface's
//! bytes to the screen (staging buffer, device image, letterboxed blit into the swapchain).
//! Without a window the surface is still uploaded, and nothing is shown.

mod blit;
mod fill;
mod from_target;
mod generation;
mod panel;
mod signals;
mod submission;
#[cfg(any(windows, target_os = "macos"))]
mod surface_choice;
mod swapchain;
mod sync_device;

#[cfg(test)]
#[cfg(windows)]
#[path = "tests/lifecycle.rs"]
mod lifecycle;

use std::sync::Arc;

use ash::vk;

use super::context::Context;
use super::resources::{Commands, HostBuffer, Image};
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::shown::Shown;
use fill::Fill;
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
    /// The frames that reached the window, and whether the swapchain covers it.
    pub shown: Shown,
    /// The player's panel is shown: frames are kept for captures and no longer shown.
    panel: bool,
}

impl Presenter {
    /// `window` is the player's window handle (or, on Metal, the `CAMetalLayer*`); `None` runs
    /// without a window.
    /// `kept_tables` asks for PS5 bindless tables (`Context::create_for`).
    pub fn create(window: Option<isize>, kept_tables: bool) -> Result<Self, Error> {
        // The device `PSXRS_GPU_BUS` names (bus 04 unless set), or the Mac's integrated GPU.
        let index = super::device_order::selected_index()?;
        let context = Arc::new(Context::create_for(index, window.is_some(), kept_tables)?);
        let swapchain = window
            .map(|window| Swapchain::create(&context, window))
            .transpose()?;
        Ok(Self {
            commands: Commands::create(&context)?,
            upload: None,
            swapchain,
            context,
            shown: Shown::default(),
            panel: false,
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

    /// Caller has stopped new entries and holds the presenter lock; retained frame survives.
    pub fn detach(&mut self) -> Result<(), Error> {
        if let Some(swapchain) = &mut self.swapchain {
            swapchain.retire()?;
        }
        self.swapchain = None;
        Ok(())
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

    /// Fills the retained image and shows it in the window, when there is one: one submission
    /// for both when a back buffer is acquired (P07b), else the fill alone. Either way the
    /// retained image holds this frame once it returns Ok.
    fn show(&mut self, fill: Fill<'_>) -> Result<(), Error> {
        let Some(upload) = self.upload.as_mut() else {
            return Err(Error::Driver("the upload image was not created".into()));
        };
        let mut fill = Some(fill);
        let show = !crate::services::renderer::draw_trace::no_present();
        if let (false, Some(swapchain), true) = (self.panel, self.swapchain.as_mut(), show) {
            let image = Some(&mut upload.image);
            let presented = swapchain.present(
                &mut self.commands,
                image,
                &mut fill,
                crate::constants::present::ACQUIRE_NS,
            );
            if swapchain.exists() {
                self.shown.cover();
            }
            if presented? {
                self.shown.add();
            }
        }
        if let Some(fill) = fill {
            let (device, image) = (&self.context.device, &mut upload.image);
            self.commands.run(None, None, |buffer| {
                fill::record(device, buffer, fill, image);
                Ok(())
            })?;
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
        upload.from_target = false;
        let buffer = upload.staging.buffer;
        self.show(Fill::Staging {
            buffer,
            pitch: shape.pitch,
        })
    }

    /// Shows a black frame.
    pub fn present_blank(&mut self) -> Result<(), Error> {
        if let (false, Some(swapchain)) = (self.panel, self.swapchain.as_mut()) {
            let presented = swapchain.present(
                &mut self.commands,
                None,
                &mut None,
                crate::constants::present::ACQUIRE_NS,
            );
            if swapchain.exists() {
                self.shown.cover();
            }
            presented?;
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
