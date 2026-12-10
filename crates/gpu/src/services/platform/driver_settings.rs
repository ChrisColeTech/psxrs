//! The driver's own settings, given at instance creation through `VK_EXT_layer_settings`
//! (a host choice, docs/waves/M7.md §29.1). MoltenVK's Metal argument buffers are turned off:
//! with them, a command buffer that binds descriptor sets is prepared with more bytes than its
//! residency asks for, and the kernel logs `IOGPUCommandDescriptor::prepare ... preparedBytes
//! != requiredBytes` for it (a device test logged one per process with them, none without).
//! A driver that isn't MoltenVK ignores a setting for another layer.

use std::ffi::CStr;

use ash::{Entry, vk};

/// MoltenVK's layer name and the setting (its environment variable's name), and the value:
/// 0, never use argument buffers.
const LAYER: &CStr = c"MoltenVK";
const ARGUMENT_BUFFERS: &CStr = c"MVK_CONFIG_USE_METAL_ARGUMENT_BUFFERS";
pub(super) const ARGUMENT_BUFFERS_OFF: i32 = 0;

/// Whether the loader offers `VK_EXT_layer_settings`.
pub(super) fn offered(entry: &Entry) -> bool {
    // SAFETY: a global loader query; no instance or device is accessed.
    let Ok(available) = (unsafe { entry.enumerate_instance_extension_properties(None) }) else {
        return false;
    };
    available.iter().any(|property| {
        // SAFETY: the loader returns nul-terminated extension names.
        let name = unsafe { CStr::from_ptr(property.extension_name.as_ptr()) };
        name == ash::ext::layer_settings::NAME
    })
}

/// The settings, reading `off` (`ARGUMENT_BUFFERS_OFF`), which outlives the instance creation.
pub(super) fn settings(off: &i32) -> [vk::LayerSettingEXT<'_>; 1] {
    let mut setting = vk::LayerSettingEXT::default()
        .layer_name(LAYER)
        .setting_name(ARGUMENT_BUFFERS)
        .ty(vk::LayerSettingTypeEXT::INT32);
    setting.value_count = 1;
    setting.p_values = (off as *const i32).cast();
    [setting]
}
