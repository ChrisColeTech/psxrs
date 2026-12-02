use std::ffi::CStr;

use ash::{Entry, Instance, vk};

use super::depth_clamp::Features;
use super::device_features::Supported;
use crate::constants::APPLICATION_NAME;
use crate::model::Error;

pub(super) fn vk_error(operation: &'static str, error: vk::Result) -> Error {
    Error::Vulkan {
        operation,
        code: error.as_raw(),
    }
}

/// One queue serves the compute dispatch and the graphics draw.
const QUEUE_FLAGS: vk::QueueFlags =
    vk::QueueFlags::from_raw(vk::QueueFlags::GRAPHICS.as_raw() | vk::QueueFlags::COMPUTE.as_raw());

pub(crate) struct Context {
    pub entry: Entry,
    pub instance: Instance,
    pub physical: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub queue_family: u32,
    pub properties: vk::PhysicalDeviceProperties,
    pub memory: vk::PhysicalDeviceMemoryProperties,
    /// The greatest anisotropy a sampler may have; `None` when the device has none.
    pub max_anisotropy: Option<f32>,
    pub supported: Supported,
}

struct DeviceParts {
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    queue_family: u32,
    properties: vk::PhysicalDeviceProperties,
    memory: vk::PhysicalDeviceMemoryProperties,
    max_anisotropy: Option<f32>,
    supported: Supported,
}

impl Context {
    pub fn create(index: usize) -> Result<Self, Error> {
        Self::create_for(index, false)
    }

    /// `presenting` adds the surface and swapchain extensions a window needs.
    pub fn create_for(index: usize, presenting: bool) -> Result<Self, Error> {
        // SAFETY: ash loads the process Vulkan loader and owns its function table.
        let entry = unsafe { Entry::load() }.map_err(|error| Error::Loader(error.to_string()))?;
        let application = vk::ApplicationInfo::default()
            .application_name(APPLICATION_NAME)
            .api_version(vk::API_VERSION_1_3);
        let surface = [
            ash::khr::surface::NAME.as_ptr(),
            ash::khr::win32_surface::NAME.as_ptr(),
        ];
        let create = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(if presenting { &surface } else { &[] });
        // SAFETY: create points to live Rust values and static extension names.
        let instance = unsafe { entry.create_instance(&create, None) }
            .map_err(|error| vk_error("instance creation", error))?;
        match Self::create_device(&instance, index, presenting) {
            Ok(parts) => Ok(Self {
                entry,
                instance,
                physical: parts.physical,
                device: parts.device,
                queue: parts.queue,
                queue_family: parts.queue_family,
                properties: parts.properties,
                memory: parts.memory,
                max_anisotropy: parts.max_anisotropy,
                supported: parts.supported,
            }),
            Err(error) => {
                // SAFETY: instance was created above and no device escaped on failure.
                unsafe { instance.destroy_instance(None) };
                Err(error)
            }
        }
    }

    fn create_device(
        instance: &Instance,
        index: usize,
        presenting: bool,
    ) -> Result<DeviceParts, Error> {
        // SAFETY: instance is live for the enumeration.
        let physicals = unsafe { instance.enumerate_physical_devices() }
            .map_err(|error| vk_error("physical-device enumeration", error))?;
        let physical = *physicals.get(index).ok_or_else(|| Error::Device {
            index,
            reason: format!("only {} physical devices were enumerated", physicals.len()),
        })?;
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
        let mut clip_enable =
            vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default().depth_clip_enable(true);
        let supported = Supported::query(instance, physical);
        let features = supported.features();
        let mut extensions = vec![
            ash::ext::depth_clip_control::NAME.as_ptr(),
            ash::ext::depth_clip_enable::NAME.as_ptr(),
        ];
        extensions.extend(supported.extensions());
        if presenting {
            extensions.push(ash::khr::swapchain::NAME.as_ptr());
        }
        let mut clamp = Features::new(true);
        let mut device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&extensions)
            .enabled_features(&features)
            .push_next(&mut clip_range)
            .push_next(&mut clip_enable)
            .push_next(&mut vulkan13);
        if supported.depth_clamp_control {
            device_info = device_info.push_next(&mut clamp);
        }
        // SAFETY: queue family belongs to physical and all pointed arrays live through the call.
        let device = unsafe { instance.create_device(physical, &device_info, None) }
            .map_err(|error| vk_error("logical-device creation", error))?;
        // SAFETY: queue zero exists because one queue was requested.
        let queue = unsafe { device.get_device_queue(queue_family, 0) };
        // SAFETY: physical belongs to instance and output structs are returned by value.
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        // SAFETY: physical belongs to instance and output structs are returned by value.
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        Ok(DeviceParts {
            physical,
            device,
            queue,
            queue_family,
            max_anisotropy: supported
                .anisotropic
                .then_some(properties.limits.max_sampler_anisotropy),
            supported,
            properties,
            memory,
        })
    }

    /// A memory type that satisfies `requirements` and has every flag in `flags`.
    pub fn memory_type(
        &self,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<u32, Error> {
        (0..self.memory.memory_type_count)
            .find(|index| {
                let supported = requirements.memory_type_bits & (1 << index) != 0;
                let available = self.memory.memory_types[*index as usize].property_flags;
                supported && available.contains(flags)
            })
            .ok_or_else(|| Error::Device {
                index: crate::constants::PHYSICAL_DEVICE_INDEX,
                reason: format!("no memory type with {flags:?}"),
            })
    }

    pub fn device_name(&self) -> Result<String, Error> {
        // SAFETY: Vulkan guarantees device_name is a null-terminated fixed-size C string.
        let name = unsafe { CStr::from_ptr(self.properties.device_name.as_ptr()) };
        name.to_str()
            .map(str::to_owned)
            .map_err(|error| Error::Driver(format!("device name is not UTF-8: {error}")))
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: this context owns the device and instance, and resources drop before it.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
