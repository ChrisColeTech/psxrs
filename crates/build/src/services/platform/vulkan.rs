//! A Vulkan loader + driver probe for `doctor` (docs/13 §4.6): find the loader by an explicit
//! path (`PSXRS_VULKAN_LOADER`), then the SDK; select the supported portability driver (MoltenVK)
//! with `VK_DRIVER_FILES`; and create the instance the way `gpu` does — with
//! `VK_KHR_portability_enumeration` and its create flag — so a missing portability flag shows
//! here, not at play. `DYLD_LIBRARY_PATH` is not relied on: macOS strips `DYLD_*` for protected
//! binaries, so the loader is found by an explicit path instead.

use std::ffi::CStr;
use std::path::PathBuf;

use ash::vk;

/// Configure the same defaults for `doctor` and the renderer. Resolve beside the
/// executable, never relative to a game's directory or the caller's working directory.
#[cfg(target_os = "macos")]
pub fn select_packaged_vulkan(folder: &std::path::Path) {
    let loader = folder.join("lib/libvulkan.dylib");
    let manifest = folder.join("MoltenVK_icd.json");
    if !loader.is_file() || !manifest.is_file() || !folder.join("lib/libMoltenVK.dylib").is_file() {
        return;
    }
    // SAFETY: called only at the beginning of main, before starting any threads.
    unsafe {
        if std::env::var_os("PSXRS_VULKAN_LOADER").is_none() {
            std::env::set_var("PSXRS_VULKAN_LOADER", loader);
        }
        if std::env::var_os("VK_DRIVER_FILES").is_none()
            && std::env::var_os("VK_ICD_FILENAMES").is_none()
        {
            std::env::set_var("VK_DRIVER_FILES", manifest);
        }
    }
}

/// The portability driver the probe reached, e.g. `MoltenVK: Apple M2 Ultra (1 device)`.
pub fn driver() -> Result<String, String> {
    let loader = loader()
        .ok_or_else(|| "no Vulkan loader was found (set PSXRS_VULKAN_LOADER)".to_owned())?;
    select_moltenvk();
    // SAFETY: ash loads the named library and owns its function table until `entry` drops.
    let entry = unsafe { ash::Entry::load_from(&loader) }.map_err(|error| error.to_string())?;
    probe(&entry)
}

/// Loads the loader at `PSXRS_VULKAN_LOADER`, else the SDK's (`$VULKAN_SDK` or `~/VulkanSDK`).
fn loader() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PSXRS_VULKAN_LOADER") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    sdk_root()
        .map(|sdk| sdk.join("macOS/lib/libvulkan.dylib"))
        .filter(|path| path.is_file())
}

/// Points `VK_DRIVER_FILES` at MoltenVK's manifest, so the portability driver (the default,
/// D-M6 as revised by M7) is the one the loader probes — unless the user already chose a driver.
fn select_moltenvk() {
    if std::env::var_os("VK_DRIVER_FILES").is_some()
        || std::env::var_os("VK_ICD_FILENAMES").is_some()
    {
        return;
    }
    let Some(manifest) = moltenvk_manifest() else {
        return;
    };
    // SAFETY: setting the variable before the first `vkCreateInstance` is required for the loader
    // to read it; doctor runs in its own process and nothing else here mutates the environment.
    unsafe { std::env::set_var("VK_DRIVER_FILES", manifest) };
}

/// The MoltenVK ICD manifest (`MoltenVK_icd.json`) beside the SDK's `libMoltenVK.dylib`.
fn moltenvk_manifest() -> Option<PathBuf> {
    let sdk = sdk_root()?;
    let json = sdk.join("macOS/share/vulkan/icd.d/MoltenVK_icd.json");
    let dylib = sdk.join("macOS/lib/libMoltenVK.dylib");
    (json.is_file() && dylib.is_file()).then_some(json)
}

/// The SDK root: `$VULKAN_SDK`, else `~/VulkanSDK`.
fn sdk_root() -> Option<PathBuf> {
    if let Some(sdk) = std::env::var_os("VULKAN_SDK") {
        return Some(PathBuf::from(sdk));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("VulkanSDK"))
}

/// Creates a portability-aware instance like `gpu` does and reports its first device.
fn probe(entry: &ash::Entry) -> Result<String, String> {
    let portability = ash::khr::portability_enumeration::NAME;
    // SAFETY: global loader query; no instance or device is accessed.
    let available = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(|error| format!("instance extensions: {error}"))?;
    let has_portability = available.iter().any(|extension| {
        // SAFETY: Vulkan returns nul-terminated extension names.
        unsafe { CStr::from_ptr(extension.extension_name.as_ptr()) == portability }
    });
    let names = if has_portability {
        vec![portability.as_ptr()]
    } else {
        Vec::new()
    };
    let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let create = vk::InstanceCreateInfo::default()
        .application_info(&application)
        .enabled_extension_names(&names)
        .flags(if has_portability {
            vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR
        } else {
            vk::InstanceCreateFlags::empty()
        });
    // SAFETY: `create` points to live Rust values and static extension names.
    let instance = unsafe { entry.create_instance(&create, None) }
        .map_err(|error| format!("instance creation: {error}"))?;
    // SAFETY: `instance` is live for the enumeration.
    let devices = unsafe { instance.enumerate_physical_devices() }
        .map_err(|error| format!("physical-device enumeration: {error}"))?;
    if devices.is_empty() {
        // SAFETY: `instance` was created above and nothing made from it outlives this call.
        unsafe { instance.destroy_instance(None) };
        return Err("no physical device was enumerated (the driver was not loaded)".to_owned());
    }
    let count = devices.len();
    // SAFETY: `devices[0]` was enumerated from `instance`, which is live here.
    let properties = unsafe { instance.get_physical_device_properties(devices[0]) };
    // SAFETY: `instance` was created above and nothing made from it outlives this call.
    unsafe { instance.destroy_instance(None) };
    // SAFETY: Vulkan guarantees device_name is a nul-terminated fixed-size C string.
    let name = unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }.to_string_lossy();
    Ok(format!("{name} ({count} device)"))
}
