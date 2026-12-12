//! The driver's own settings, given at instance creation through `VK_EXT_layer_settings`
//! (host choices). MoltenVK's Metal argument buffers are turned off (docs/waves/M7.md §29.1):
//! with them, a command buffer that binds descriptor sets is prepared with more bytes than its
//! residency asks for, and the kernel logs `IOGPUCommandDescriptor::prepare ... preparedBytes
//! != requiredBytes` for it (a device test logged one per process with them, none without).
//! MoltenVK's fast math is turned off (docs/waves/F1.md): its default fuses a product into the
//! next sum across statements and drops the sign of a zero sum (`tests/float_rounding.rs`).
//! Metal's safe math rounds each statement's operations alone and keeps IEEE zeros; it still
//! fuses a product and a sum in one expression, so a product is written `fma(l, r, -0.0)`
//! (`ShaderRegisters::rounds_each_operation`) and modules need no `NoContraction`, which
//! MoltenVK keeps only by an `[[clang::optnone]]` call per operation. A driver that isn't
//! MoltenVK ignores a setting for another layer.

use std::ffi::CStr;
use std::sync::Once;

use ash::{Entry, Instance, vk};

/// MoltenVK's layer name and the settings (their environment variables' names).
const LAYER: &CStr = c"MoltenVK";
const ARGUMENT_BUFFERS: &CStr = c"MVK_CONFIG_USE_METAL_ARGUMENT_BUFFERS";
const FAST_MATH: &CStr = c"MVK_CONFIG_FAST_MATH_ENABLED";

/// The values, in the order of `NAMES`: 0, never use argument buffers; 0
/// (`MVK_CONFIG_FAST_MATH_NEVER`), compile every Metal shader with safe math.
pub(super) const VALUES: [i32; 2] = [0, 0];
const NAMES: [&CStr; 2] = [ARGUMENT_BUFFERS, FAST_MATH];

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

/// The settings, reading `values` (`VALUES`), which outlive the instance creation.
pub(super) fn settings(values: &[i32; 2]) -> [vk::LayerSettingEXT<'_>; 2] {
    let setting = |(name, value): (&'static CStr, &i32)| {
        let mut setting = vk::LayerSettingEXT::default()
            .layer_name(LAYER)
            .setting_name(name)
            .ty(vk::LayerSettingTypeEXT::INT32);
        setting.value_count = 1;
        setting.p_values = (value as *const i32).cast();
        setting
    };
    let [first, second] = [0, 1].map(|at| (NAMES[at], &values[at]));
    [setting(first), setting(second)]
}

/// Whether the device's compiler rounds each float operation alone: MoltenVK, given the
/// settings (`layered`). KosmicKrisp fuses an undecorated product into the next sum and has
/// no setting for it, so it keeps `NoContraction` (F1.md §3), as any other driver does.
/// The math mode is logged once a process.
pub(super) fn rounds_each_operation(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    layered: bool,
) -> bool {
    let driver = driver_id(instance, physical);
    let rounds = layered && driver == vk::DriverId::MOLTENVK;
    static LOGGED: Once = Once::new();
    LOGGED.call_once(|| {
        let mode = match rounds {
            true => "safe math: each float operation rounds alone, no NoContraction",
            false => "the driver's: NoContraction on each float operation",
        };
        eprintln!("gpu: math mode ({driver:?}): {mode}");
    });
    rounds
}

/// Whether the submit thread holds reserved submissions and joins them into one
/// `vkQueueSubmit` (`Queue::joins`, docs/waves/WAIT-FL.md, FEED-FL.md): on MoltenVK only,
/// where each submit costs the device a gap while Metal hands it to the kernel. Elsewhere,
/// KosmicKrisp included (not measured), a submit is cheap and the hold only delays the next
/// batch (an RTX 5090's pier: 31.8 to 32.2 fps with neither, 29.4 to 29.7 with both).
pub(super) fn joins_submissions(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    driver_id(instance, physical) == vk::DriverId::MOLTENVK
}

fn driver_id(instance: &Instance, physical: vk::PhysicalDevice) -> vk::DriverId {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    // SAFETY: physical belongs to instance, which is for Vulkan 1.3 (driver properties are
    // core 1.2), and the chained structure lives through the call.
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    driver.driver_id
}
