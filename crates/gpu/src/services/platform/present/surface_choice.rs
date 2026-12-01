use ash::vk;

use crate::model::Error;
use crate::services::platform::context::vk_error;

/// The format and present mode for the window's surface: B8G8R8A8 sRGB when the surface has it
/// (frames are sRGB-encoded), and a mode that never waits on the compositor. VideoOut's vblank
/// paces the title, and a session whose desktop is not being composed (locked, display off)
/// must not stall a flip.
pub(super) fn choose(
    surfaces: &ash::khr::surface::Instance,
    physical: vk::PhysicalDevice,
    family: u32,
    surface: vk::SurfaceKHR,
) -> Result<(vk::SurfaceFormatKHR, vk::PresentModeKHR), Error> {
    // SAFETY: the surface was created on the instance that owns the physical device.
    let supported =
        unsafe { surfaces.get_physical_device_surface_support(physical, family, surface) }
            .map_err(|error| vk_error("surface support query", error))?;
    if !supported {
        return Err(Error::Driver(
            "the queue cannot present to the window".into(),
        ));
    }
    // SAFETY: as above.
    let formats = unsafe { surfaces.get_physical_device_surface_formats(physical, surface) }
        .map_err(|error| vk_error("surface format query", error))?;
    let format = formats
        .iter()
        .find(|format| format.format == vk::Format::B8G8R8A8_SRGB)
        .or(formats.first())
        .copied()
        .ok_or_else(|| Error::Driver("the window surface has no format".into()))?;
    // SAFETY: as above.
    let modes = unsafe { surfaces.get_physical_device_surface_present_modes(physical, surface) }
        .map_err(|error| vk_error("present mode query", error))?;
    let mode = [vk::PresentModeKHR::MAILBOX, vk::PresentModeKHR::IMMEDIATE]
        .into_iter()
        .find(|mode| modes.contains(mode))
        .unwrap_or(vk::PresentModeKHR::FIFO);
    Ok((format, mode))
}
