//! The logical device: the queue family, features and extensions a title's draw and dispatch
//! need, and the pipeline cache that travels with them. Split from `context.rs`, which keeps the
//! loader, instance and surface boundary (docs/00 §2: split by concern).

use ash::{Instance, vk};

use super::context::{Context, vk_error};
use super::device_features::Supported;
use super::device_order::Place;
use super::pipeline_cache::{Maker, PipelineCache};
use crate::model::Error;

/// One queue serves the compute dispatch and the graphics draw.
const QUEUE_FLAGS: vk::QueueFlags =
    vk::QueueFlags::from_raw(vk::QueueFlags::GRAPHICS.as_raw() | vk::QueueFlags::COMPUTE.as_raw());

pub(super) struct DeviceParts {
    pub(super) pipeline_cache: PipelineCache,
    pub(super) physical: vk::PhysicalDevice,
    pub(super) device: ash::Device,
    pub(super) queue: vk::Queue,
    pub(super) queue_family: u32,
    /// The driver chains every encoder of the queue (`patched_driver::switch_on`).
    pub(super) chained: bool,
    pub(super) properties: vk::PhysicalDeviceProperties,
    pub(super) memory: vk::PhysicalDeviceMemoryProperties,
    pub(super) max_anisotropy: Option<f32>,
    pub(super) supported: Supported,
    pub(super) place: Place,
}

impl Context {
    pub(super) fn create_device(
        instance: &Instance,
        index: usize,
        presenting: bool,
        kept_tables: bool,
    ) -> Result<DeviceParts, Error> {
        let (physical, place) = super::device_order::physical_at(instance, index)?;
        // SAFETY: physical was returned by this instance.
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let queue_family = families
            .iter()
            .position(|family| family.queue_flags.contains(QUEUE_FLAGS))
            .and_then(|family| u32::try_from(family).ok())
            .ok_or_else(|| Error::Device {
                index,
                reason: "no queue family with both graphics and compute".into(),
            })?;
        let priorities = [1.0];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family)
            .queue_priorities(&priorities)];
        let mut vulkan13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true);
        // A title chooses its clip-space depth range and may turn depth clipping off.
        let mut clip_range =
            vk::PhysicalDeviceDepthClipControlFeaturesEXT::default().depth_clip_control(true);
        // Depth clipping off is optional: MoltenVK has no `VK_EXT_depth_clip_enable` (docs/13
        // §0.2), so the feature is chained only where the device lists the extension, and a draw
        // that disables clipping refuses by name on a driver without it.
        let mut clip_enable =
            vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default().depth_clip_enable(true);
        let encoders_chained = super::patched_driver::switch_on(instance, physical, queue_family);
        let mut supported = Supported::query(instance, physical);
        if !super::driver_settings::keeps_tables(instance, physical, kept_tables) {
            supported.kept_tables = None;
        }
        let features = supported.features();
        let mut extensions = vec![ash::ext::depth_clip_control::NAME.as_ptr()];
        // SAFETY: physical belongs to instance; the list is returned by value and only read.
        let listed = unsafe { instance.enumerate_device_extension_properties(physical) };
        let has = |name| {
            listed.as_ref().is_ok_and(|all| {
                all.iter()
                    .any(|it| it.extension_name_as_c_str() == Ok(name))
            })
        };
        let clip_enabled = has(ash::ext::depth_clip_enable::NAME);
        if clip_enabled {
            extensions.push(ash::ext::depth_clip_enable::NAME.as_ptr());
        }
        // A portability driver (MoltenVK) must have `VK_KHR_portability_subset` enabled when it
        // lists it (Vulkan spec; docs/13 §4.2).
        if has(ash::khr::portability_subset::NAME) {
            extensions.push(ash::khr::portability_subset::NAME.as_ptr());
        }
        extensions.extend(supported.extensions());
        // What the device was doing when it is lost (`device_fault.rs`), where it can say.
        let fault = has(ash::ext::device_fault::NAME);
        if fault {
            extensions.push(ash::ext::device_fault::NAME.as_ptr());
        }
        let mut fault_feature = vk::PhysicalDeviceFaultFeaturesEXT::default().device_fault(true);
        let mut maintenance = if presenting {
            extensions.push(ash::khr::swapchain::NAME.as_ptr());
            extensions.push(ash::ext::swapchain_maintenance1::NAME.as_ptr());
            Some(super::present_support::device_feature(instance, physical)?)
        } else {
            None
        };
        let mut chained = Supported::chained();
        let device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&extensions)
            .enabled_features(&features)
            .push_next(&mut clip_range)
            .push_next(&mut vulkan13);
        let device_info = if clip_enabled {
            device_info.push_next(&mut clip_enable)
        } else {
            device_info
        };
        let mut device_info = chained.chain(&supported, device_info);
        if let Some(feature) = &mut maintenance {
            device_info = device_info.push_next(feature);
        }
        if fault {
            device_info = device_info.push_next(&mut fault_feature);
        }
        // SAFETY: queue family belongs to physical and all pointed arrays live through the call.
        let device = unsafe { instance.create_device(physical, &device_info, None) }
            .map_err(|error| vk_error("logical-device creation", error))?;
        if fault {
            super::device_fault::watch(instance, &device);
        }
        // SAFETY: queue zero exists because one queue was requested.
        let queue = unsafe { device.get_device_queue(queue_family, 0) };
        // SAFETY: physical belongs to instance and output structs are returned by value.
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        // SAFETY: physical belongs to instance and output structs are returned by value.
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let pipeline_cache = PipelineCache::create(&device, Maker::of(&properties))
            // SAFETY: the device was made above, and nothing else holds it yet.
            .inspect_err(|_| unsafe { device.destroy_device(None) })?;
        Ok(DeviceParts {
            pipeline_cache,
            physical,
            device,
            queue,
            queue_family,
            chained: encoders_chained,
            max_anisotropy: supported
                .anisotropic
                .then_some(properties.limits.max_sampler_anisotropy),
            supported,
            properties,
            memory,
            place,
        })
    }
}
