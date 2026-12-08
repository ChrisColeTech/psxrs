//! The Vulkan loader and the driver a run uses, discovered on the host. macOS ships no system
//! loader: the LunarG SDK has one at `$VULKAN_SDK/macOS/lib/libvulkan.dylib`, and its drivers as
//! ICD manifests under `.../share/vulkan/icd.d`. `PSXRS_VULKAN_LOADER` names the loader, then the
//! SDK's is used. `VK_DRIVER_FILES`/`VK_ICD_FILENAMES` selects the driver when the environment
//! already chose one; otherwise the SDK's MoltenVK is the default and KosmicKrisp the fallback
//! (D-M6 as revised by M7: KosmicKrisp's Metal compiler service dies on the wave model's large
//! compute modules, MoltenVK builds them in seconds). One driver serves the whole run.
//! reference-matched: docs/13 §4.6 (the loader by an explicit path, then the SDK), §0.3 (D-M6);
//! the same rules `build`'s `doctor` probe (`services/platform/vulkan.rs`) applies.

use std::path::PathBuf;

use ash::Entry;

/// The process's Vulkan entry point, loading the SDK's loader where the host has no system one.
pub(super) fn load() -> Result<Entry, String> {
    choose_driver();
    match loader_path() {
        Some(path) => {
            // SAFETY: `path` names the SDK's Vulkan loader; ash owns the library's function table
            // for the returned `Entry`'s lifetime and nothing else unloads it.
            unsafe { Entry::load_from(path) }.map_err(|error| error.to_string())
        }
        None => {
            // SAFETY: the platform loader from the default search path is loaded and owned by ash.
            unsafe { Entry::load() }.map_err(|error| error.to_string())
        }
    }
}

/// `PSXRS_VULKAN_LOADER`, else the SDK's loader on macOS. `None` on a host whose loader the
/// default search path finds (the `Entry::load` fallback).
fn loader_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PSXRS_VULKAN_LOADER") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if cfg!(target_os = "macos") {
        return sdk_root()
            .map(|sdk| sdk.join("macOS/lib/libvulkan.dylib"))
            .filter(|path| path.is_file());
    }
    None
}

/// Points `VK_DRIVER_FILES` at the SDK's default driver when the environment names none, so the
/// loader enumerates a driver. MoltenVK is the default; KosmicKrisp is the fallback.
fn choose_driver() {
    if std::env::var_os("VK_DRIVER_FILES").is_some()
        || std::env::var_os("VK_ICD_FILENAMES").is_some()
    {
        return;
    }
    let Some(manifest) = default_driver() else {
        return;
    };
    // SAFETY: the loader reads `VK_DRIVER_FILES` at `vkCreateInstance`; the device is created
    // after this and nothing else here mutates the environment.
    unsafe { std::env::set_var("VK_DRIVER_FILES", manifest) };
}

/// The SDK's default ICD manifest: MoltenVK, then KosmicKrisp.
fn default_driver() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let icd = sdk_root()?.join("macOS/share/vulkan/icd.d");
    ["MoltenVK_icd.json", "libkosmickrisp_icd.json"]
        .iter()
        .map(|name| icd.join(name))
        .find(|path| path.is_file())
}

/// The SDK root: `$VULKAN_SDK`, else `~/VulkanSDK`.
fn sdk_root() -> Option<PathBuf> {
    if let Some(sdk) = std::env::var_os("VULKAN_SDK") {
        return Some(PathBuf::from(sdk));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("VulkanSDK"))
}
