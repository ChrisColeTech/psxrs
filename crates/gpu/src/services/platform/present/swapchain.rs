//! The swapchain on the player's window (a window of this process): created for the window's
//! current size, recreated when the size changes, and filled by blitting a finished image into
//! the next back buffer, letterboxed.

use std::sync::Arc;

use ash::vk;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

use super::blit::draw;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::resources::{Commands, Image};

pub(in crate::services::platform) struct Swapchain {
    context: Arc<Context>,
    surfaces: ash::khr::surface::Instance,
    swapchains: ash::khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    format: vk::SurfaceFormatKHR,
    mode: vk::PresentModeKHR,
    extent: vk::Extent2D,
    acquired: vk::Semaphore,
    drawn: vk::Semaphore,
}

impl Swapchain {
    pub fn create(context: &Arc<Context>, window: isize) -> Result<Self, Error> {
        let win32 = ash::khr::win32_surface::Instance::new(&context.entry, &context.instance);
        // SAFETY: a null name asks for this process's own module handle.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) } as isize;
        let info = vk::Win32SurfaceCreateInfoKHR::default()
            .hinstance(instance)
            .hwnd(window);
        // SAFETY: the module handle is this process's; a window handle that is not a live
        // window of this process makes the call fail.
        let surface = unsafe { win32.create_win32_surface(&info, None) }
            .map_err(|error| vk_error("surface creation", error))?;
        let surfaces = ash::khr::surface::Instance::new(&context.entry, &context.instance);
        let semaphore = vk::SemaphoreCreateInfo::default();
        let device = &context.device;
        let mut created = Self {
            context: Arc::clone(context),
            swapchains: ash::khr::swapchain::Device::new(&context.instance, device),
            surfaces,
            surface,
            swapchain: vk::SwapchainKHR::null(),
            images: Vec::new(),
            format: vk::SurfaceFormatKHR::default(),
            mode: vk::PresentModeKHR::FIFO,
            extent: vk::Extent2D::default(),
            acquired: vk::Semaphore::null(),
            drawn: vk::Semaphore::null(),
        };
        // SAFETY: the semaphores have no chained structures and are released in Drop.
        unsafe {
            created.acquired = device
                .create_semaphore(&semaphore, None)
                .map_err(|error| vk_error("semaphore creation", error))?;
            created.drawn = device
                .create_semaphore(&semaphore, None)
                .map_err(|error| vk_error("semaphore creation", error))?;
        }
        (created.format, created.mode) = super::surface_choice::choose(
            &created.surfaces,
            context.physical,
            context.queue_family,
            surface,
        )?;
        Ok(created)
    }

    /// Makes the swapchain match the window; false while the window has no area.
    fn ensure(&mut self) -> Result<bool, Error> {
        // SAFETY: the surface is live on this physical device.
        let capabilities = unsafe {
            self.surfaces
                .get_physical_device_surface_capabilities(self.context.physical, self.surface)
        }
        .map_err(|error| vk_error("surface capability query", error))?;
        let extent = capabilities.current_extent;
        if extent.width == 0 || extent.height == 0 {
            return Ok(false);
        }
        if self.swapchain != vk::SwapchainKHR::null() && extent == self.extent {
            return Ok(true);
        }
        let count = (capabilities.min_image_count + 1).min(match capabilities.max_image_count {
            0 => u32::MAX,
            limit => limit,
        });
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(count)
            .image_format(self.format.format)
            .image_color_space(self.format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(capabilities.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(self.mode)
            .clipped(false)
            .old_swapchain(self.swapchain);
        // SAFETY: the device is idle between batches; the old swapchain is retired by the
        // create call and destroyed after it.
        unsafe {
            let created = self
                .swapchains
                .create_swapchain(&info, None)
                .map_err(|error| vk_error("swapchain creation", error))?;
            self.swapchains.destroy_swapchain(self.swapchain, None);
            self.swapchain = created;
            self.images = self
                .swapchains
                .get_swapchain_images(created)
                .map_err(|error| vk_error("swapchain image query", error))?;
        }
        self.extent = extent;
        Ok(true)
    }

    /// Whether the window has had a swapchain, which covers what is painted on it.
    pub fn exists(&self) -> bool {
        self.swapchain != vk::SwapchainKHR::null()
    }

    /// Blits `source` (or black, without one) into the next back buffer and presents it; false
    /// when the window could not show it (no area, its size changed meanwhile, or no back buffer
    /// was free within `wait` nanoseconds).
    pub fn present(
        &mut self,
        commands: &mut Commands,
        mut source: Option<&mut Image>,
        wait: u64,
    ) -> Result<bool, Error> {
        for _ in 0..2 {
            if !self.ensure()? {
                return Ok(false);
            }
            let none = vk::Fence::null();
            // SAFETY: the swapchain and semaphore are live; one image is acquired at a time.
            let next = unsafe {
                self.swapchains
                    .acquire_next_image(self.swapchain, wait, self.acquired, none)
            };
            let index = match next {
                Ok((index, _)) => index,
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(false),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.extent = vk::Extent2D::default();
                    continue;
                }
                Err(error) => return Err(vk_error("swapchain image acquire", error)),
            };
            let target = self.images[index as usize];
            let (device, extent) = (self.context.device.clone(), self.extent);
            commands.run(Some(self.acquired), Some(self.drawn), |buffer| {
                draw(&device, buffer, target, extent, source.as_deref_mut());
                Ok(())
            })?;
            let (swapchains, indices, waits) = ([self.swapchain], [index], [self.drawn]);
            let info = vk::PresentInfoKHR::default()
                .wait_semaphores(&waits)
                .swapchains(&swapchains)
                .image_indices(&indices);
            let swapchains = &self.swapchains;
            // SAFETY: the image was acquired above and its commands have completed; the
            // queue's lock is held for the present.
            let presented = self
                .context
                .queue
                .with(|queue| unsafe { swapchains.queue_present(queue, &info) });
            match presented {
                Ok(_) => return Ok(true),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(false),
                Err(error) => return Err(vk_error("present", error)),
            }
        }
        Ok(false)
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: the handles are owned here and idle (every batch waited); the swapchain goes
        // before its surface.
        unsafe {
            let device = &self.context.device;
            let _ = self.context.queue.with(|_| device.device_wait_idle());
            self.context.device.destroy_semaphore(self.acquired, None);
            self.context.device.destroy_semaphore(self.drawn, None);
            self.swapchains.destroy_swapchain(self.swapchain, None);
            self.surfaces.destroy_surface(self.surface, None);
        }
    }
}
