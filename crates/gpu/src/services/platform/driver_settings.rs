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
const PREFILL: &CStr = c"MVK_CONFIG_PREFILL_METAL_COMMAND_BUFFERS";

/// The values, in the order of `NAMES`: 0, never use argument buffers; 0
/// (`MVK_CONFIG_FAST_MATH_NEVER`), compile every Metal shader with safe math; then the prefill
/// style (`values`).
const NAMES: [&CStr; 3] = [ARGUMENT_BUFFERS, FAST_MATH, PREFILL];

/// The values for a device that keeps bindless tables (`kept_tables`, PS5 titles) or not.
/// Without them, command buffers are encoded into Metal as they are recorded (prefill style 2,
/// `MVK_CONFIG_PREFILL_METAL_COMMAND_BUFFERS_STYLE_IMMEDIATE_ENCODING`, docs/waves/ISSREF.md
/// item 4), not later inside `vkQueueSubmit`. MoltenVK prefills nothing on a device with an
/// update-after-bind feature on (REC-FL.md), which kept tables need; their devices keep 0, the
/// default, no prefill.
pub(super) fn values(kept_tables: bool) -> [i32; 3] {
    [0, 0, if kept_tables { 0 } else { 2 }]
}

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

/// The settings, reading `values` (`values`), which outlive the instance creation.
pub(super) fn settings(values: &[i32; 3]) -> [vk::LayerSettingEXT<'_>; 3] {
    let setting = |(name, value): (&'static CStr, &i32)| {
        let mut setting = vk::LayerSettingEXT::default()
            .layer_name(LAYER)
            .setting_name(name)
            .ty(vk::LayerSettingTypeEXT::INT32);
        setting.value_count = 1;
        setting.p_values = (value as *const i32).cast();
        setting
    };
    [0, 1, 2].map(|at| setting((NAMES[at], &values[at])))
}

/// Whether the device keeps bindless tables: wherever they are `wanted` (a PS5 title's), and
/// on any driver but MoltenVK, where the update-after-bind features cost nothing. On MoltenVK
/// a PS4 title's device leaves them off, so its command buffers can be prefilled (`values`).
pub(super) fn keeps_tables(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    wanted: bool,
) -> bool {
    wanted || driver_id(instance, physical) != vk::DriverId::MOLTENVK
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

/// Whether lane dispatches wait only where their ranges meet (`wave_order.rs`, docs/waves/
/// ISSREF.md item 2): on MoltenVK, whose compute encoders psxrs's own build runs concurrently
/// (`patched_driver.rs`). Elsewhere every lane dispatch is followed by a barrier, as before.
pub(super) fn orders_by_range(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    driver_id(instance, physical) == vk::DriverId::MOLTENVK
}

/// Whether a label lands when the device passes an event at its batch's end, and the command
/// thread with nothing queued leaves the labels to their thread (`render/label_event.rs`,
/// ISSREF.md item 5): on MoltenVK, whose fences are signalled after the completion handlers.
pub(super) fn lands_by_event(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    driver_id(instance, physical) == vk::DriverId::MOLTENVK
}

fn driver_id(instance: &Instance, physical: vk::PhysicalDevice) -> vk::DriverId {
    driver(instance, physical).0
}

/// The driver's id and its `driverInfo` text.
pub(super) fn driver(instance: &Instance, physical: vk::PhysicalDevice) -> (vk::DriverId, String) {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    // SAFETY: physical belongs to instance, which is for Vulkan 1.3 (driver properties are
    // core 1.2), and the chained structure lives through the call.
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    let info = driver
        .driver_info_as_c_str()
        .map(|it| it.to_string_lossy().into_owned());
    (driver.driver_id, info.unwrap_or_default())
}

#[cfg(test)]
#[path = "tests/driver_settings.rs"]
mod tests;
