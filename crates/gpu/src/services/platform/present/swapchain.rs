//! Surface owner; swapchain generations retire through maintenance1 present fences.
use super::generation::Generation;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use ash::vk;
use std::sync::Arc;
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

pub(in crate::services::platform) struct Swapchain {
    pub(super) context: Arc<Context>,
    surfaces: ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    pub(super) generation: Option<Generation>,
    format: vk::SurfaceFormatKHR,
    mode: vk::PresentModeKHR,
    pub(super) extent: vk::Extent2D,
    pub(super) failed: bool,
}

impl Swapchain {
    #[cfg(windows)]
    pub fn create(context: &Arc<Context>, window: isize) -> Result<Self, Error> {
        let win32 = ash::khr::win32_surface::Instance::new(&context.entry, &context.instance);
        // SAFETY: null name asks for this process's module handle.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) } as isize;
        let info = vk::Win32SurfaceCreateInfoKHR::default()
            .hinstance(instance)
            .hwnd(window);
        // SAFETY: the caller retains its own HWND until explicit presenter detachment.
        let surface = unsafe { win32.create_win32_surface(&info, None) }
            .map_err(|error| vk_error("surface creation", error))?;
        let mut result = Self {
            context: context.clone(),
            surfaces: ash::khr::surface::Instance::new(&context.entry, &context.instance),
            surface,
            generation: None,
            format: vk::SurfaceFormatKHR::default(),
            mode: vk::PresentModeKHR::FIFO,
            extent: vk::Extent2D::default(),
            failed: false,
        };
        (result.format, result.mode) = super::surface_choice::choose(
            &result.surfaces,
            context.physical,
            context.queue_family,
            surface,
        )?;
        Ok(result)
    }

    /// A Metal surface: `window` is the `CAMetalLayer*` the front handed across the boundary
    /// (docs/13 §4.2). It is not the window handle, which stays owned by the AppKit adapter.
    #[cfg(target_os = "macos")]
    pub fn create(context: &Arc<Context>, window: isize) -> Result<Self, Error> {
        let metal = ash::ext::metal_surface::Instance::new(&context.entry, &context.instance);
        let info = vk::MetalSurfaceCreateInfoEXT::default().layer(window as *const _);
        // SAFETY: the caller retains the CAMetalLayer until explicit presenter detachment.
        let surface = unsafe { metal.create_metal_surface(&info, None) }
            .map_err(|error| vk_error("surface creation", error))?;
        let mut result = Self {
            context: context.clone(),
            surfaces: ash::khr::surface::Instance::new(&context.entry, &context.instance),
            surface,
            generation: None,
            format: vk::SurfaceFormatKHR::default(),
            mode: vk::PresentModeKHR::FIFO,
            extent: vk::Extent2D::default(),
            failed: false,
        };
        (result.format, result.mode) = super::surface_choice::choose(
            &result.surfaces,
            context.physical,
            context.queue_family,
            surface,
        )?;
        Ok(result)
    }

    /// A window surface is refused by name here: only Windows and macOS have a surface path
    /// (docs/13 §4.2).
    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn create(_context: &Arc<Context>, _window: isize) -> Result<Self, Error> {
        Err(Error::Unsupported(
            crate::constants::present::HOST_SURFACE_MISSING.into(),
        ))
    }

    pub(super) fn ensure(&mut self) -> Result<bool, Error> {
        // SAFETY: the close boundary keeps the window/surface live during presentation.
        let capabilities = unsafe {
            self.surfaces
                .get_physical_device_surface_capabilities(self.context.physical, self.surface)
        }
        .map_err(|error| vk_error("surface capability query", error))?;
        let extent = capabilities.current_extent;
        if extent.width == 0 || extent.height == 0 {
            return Ok(false);
        }
        if self.generation.is_some() && extent == self.extent {
            return Ok(true);
        }
        self.retire()?;
        self.generation = None;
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
            .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(capabilities.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(self.mode)
            .clipped(false);
        self.generation = Some(Generation::create(&self.context, &info)?);
        self.extent = extent;
        // Once a swapchain: the acceptance report names the present mode (docs/09 §7.3).
        eprintln!(
            "graphics: swapchain {} x {}, {:?}, present mode {}",
            extent.width,
            extent.height,
            self.format.format,
            mode_name(self.mode)
        );
        Ok(true)
    }

    pub fn exists(&self) -> bool {
        self.generation.is_some()
    }

    pub fn retire(&mut self) -> Result<(), Error> {
        if let Some(generation) = &mut self.generation {
            generation.retire()?;
        }
        Ok(())
    }
}

/// Vulkan's name for the modes `surface_choice` picks from.
fn mode_name(mode: vk::PresentModeKHR) -> &'static str {
    match mode {
        vk::PresentModeKHR::MAILBOX => "MAILBOX",
        vk::PresentModeKHR::IMMEDIATE => "IMMEDIATE",
        vk::PresentModeKHR::FIFO => "FIFO",
        _ => "other",
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // Generation's Drop refuses unsafe retirement, including on partial/error paths.
        self.generation = None;
        // SAFETY: the swapchain was destroyed before its surface.
        unsafe { self.surfaces.destroy_surface(self.surface, None) };
    }
}
