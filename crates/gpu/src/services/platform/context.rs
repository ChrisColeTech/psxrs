use ash::{Entry, Instance, vk};

use super::device_features::Supported;
use super::device_order::Place;
use super::pipeline_cache::{Maker, PipelineCache};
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
    /// Every submit, present and wait for the device to be idle goes through its lock (G37).
    pub queue: super::queue::Queue,
    pub queue_family: u32,
    pub properties: vk::PhysicalDeviceProperties,
    pub memory: vk::PhysicalDeviceMemoryProperties,
    /// The greatest anisotropy a sampler may have; `None` when the device has none.
    pub max_anisotropy: Option<f32>,
    pub supported: Supported,
    /// The mesh draw's command, where `supported.mesh` is.
    pub mesh_tasks: Option<ash::ext::mesh_shader::Device>,
    pub place: Place,
    /// Every pipeline this device makes goes through it; kept per title (docs/12 F9).
    pub pipeline_cache: PipelineCache,
}

struct DeviceParts {
    pipeline_cache: PipelineCache,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    queue_family: u32,
    properties: vk::PhysicalDeviceProperties,
    memory: vk::PhysicalDeviceMemoryProperties,
    max_anisotropy: Option<f32>,
    supported: Supported,
    place: Place,
}

impl Context {
    pub fn create(index: usize) -> Result<Self, Error> {
        Self::create_for(index, false)
    }

    /// On the card `PSXRS_GPU_BUS` names (`device_order::selected_index`).
    #[allow(dead_code)] // The tests' own devices; the host picks its card in `present`.
    pub fn create_selected() -> Result<Self, Error> {
        Self::create(super::device_order::selected_index()?)
    }

    /// `presenting` adds the surface and swapchain extensions a window needs.
    pub fn create_for(index: usize, presenting: bool) -> Result<Self, Error> {
        // SAFETY: ash loads the process Vulkan loader and owns its function table.
        let entry = unsafe { Entry::load() }.map_err(|error| Error::Loader(error.to_string()))?;
        let application = vk::ApplicationInfo::default()
            .application_name(APPLICATION_NAME)
            .api_version(vk::API_VERSION_1_3);
        let surface = if presenting {
            super::present_support::instance_extensions(&entry)?
        } else {
            Vec::new()
        };
        let create = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(if presenting { &surface } else { &[] });
        // SAFETY: create points to live Rust values and static extension names.
        let instance = unsafe { entry.create_instance(&create, None) }
            .map_err(|error| vk_error("instance creation", error))?;
        match Self::create_device(&instance, index, presenting) {
            Ok(parts) => Ok(Self {
                mesh_tasks: parts
                    .supported
                    .mesh
                    .map(|_| ash::ext::mesh_shader::Device::new(&instance, &parts.device)),
                entry,
                instance,
                physical: parts.physical,
                device: parts.device,
                queue: super::queue::Queue::new(parts.queue),
                queue_family: parts.queue_family,
                properties: parts.properties,
                memory: parts.memory,
                max_anisotropy: parts.max_anisotropy,
                supported: parts.supported,
                place: parts.place,
                pipeline_cache: parts.pipeline_cache,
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
        let mut clip_enable =
            vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default().depth_clip_enable(true);
        let supported = Supported::query(instance, physical);
        let features = supported.features();
        let mut extensions = vec![
            ash::ext::depth_clip_control::NAME.as_ptr(),
            ash::ext::depth_clip_enable::NAME.as_ptr(),
        ];
        extensions.extend(supported.extensions());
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
            .push_next(&mut clip_enable)
            .push_next(&mut vulkan13);
        let mut device_info = chained.chain(&supported, device_info);
        if let Some(feature) = &mut maintenance {
            device_info = device_info.push_next(feature);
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
        let pipeline_cache = PipelineCache::create(&device, Maker::of(&properties))
            // SAFETY: the device was made above, and nothing else holds it yet.
            .inspect_err(|_| unsafe { device.destroy_device(None) })?;
        Ok(DeviceParts {
            pipeline_cache,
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
            place,
        })
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        self.pipeline_cache.finish(&self.device);
        // SAFETY: this context owns the device and instance, and resources drop before it.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
