//! Explicit EXT maintenance1 negotiation. No unextended WSI retirement fallback.
use std::ffi::CStr;

use ash::{Entry, Instance, vk};

use super::context::vk_error;
use crate::{constants::present as words, model::Error};

fn has(properties: &[vk::ExtensionProperties], name: &CStr) -> bool {
    properties.iter().any(|property| {
        // SAFETY: Vulkan returns nul-terminated extension names.
        unsafe { CStr::from_ptr(property.extension_name.as_ptr()) == name }
    })
}

pub(super) fn instance_extensions(entry: &Entry) -> Result<Vec<*const i8>, Error> {
    // The window-surface extension is the Win32 surface, or Metal's on macOS (docs/13 §4.2).
    #[cfg(windows)]
    let surface = ash::khr::win32_surface::NAME;
    #[cfg(target_os = "macos")]
    let surface = ash::ext::metal_surface::NAME;
    #[cfg(not(any(windows, target_os = "macos")))]
    let surface = ash::khr::win32_surface::NAME;
    let names = [
        ash::khr::surface::NAME,
        surface,
        ash::khr::get_surface_capabilities2::NAME,
        ash::ext::surface_maintenance1::NAME,
    ];
    // SAFETY: global loader query; no device or surface is accessed.
    let available = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(|error| vk_error("present instance extensions", error))?;
    if !names.iter().all(|name| has(&available, name)) {
        return Err(Error::Unsupported(words::SURFACE_REQUIRED.into()));
    }
    Ok(names.iter().map(|name| name.as_ptr()).collect())
}

pub(super) fn device_feature(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT<'static>, Error> {
    // SAFETY: physical belongs to this instance.
    let available = unsafe { instance.enumerate_device_extension_properties(physical) }
        .map_err(|error| vk_error("present device extensions", error))?;
    if !has(&available, ash::khr::swapchain::NAME)
        || !has(&available, ash::ext::swapchain_maintenance1::NAME)
    {
        return Err(Error::Unsupported(words::MAINTENANCE_REQUIRED.into()));
    }
    let mut maintenance = vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT::default();
    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut maintenance);
    // SAFETY: queried extension is advertised; both writable structures are live.
    unsafe { instance.get_physical_device_features2(physical, &mut features) };
    if maintenance.swapchain_maintenance1 != vk::TRUE {
        return Err(Error::Unsupported(words::MAINTENANCE_REQUIRED.into()));
    }
    Ok(maintenance)
}
