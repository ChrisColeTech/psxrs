use std::ffi::CStr;

use ash::{Entry, Instance, vk};

use super::device_features::Supported;
use super::device_order::Place;
use super::pipeline_cache::PipelineCache;
use super::resources::{ImagePool, MemoryPool, TimestampPools};
use crate::constants::APPLICATION_NAME;
use crate::model::Error;

pub(super) fn vk_error(operation: &'static str, error: vk::Result) -> Error {
    if error == vk::Result::ERROR_DEVICE_LOST {
        super::device_fault::lost(operation);
    }
    Error::Vulkan {
        operation,
        code: error.as_raw(),
    }
}

/// Whether the loader advertises `VK_KHR_portability_enumeration`, whose create flag it needs
/// before it enumerates a portability driver (MoltenVK is one; docs/13 §0.2, §4.2). Without it
/// the loader hides the driver and no physical device is found.
pub(super) fn portability_enumeration(entry: &Entry) -> bool {
    // SAFETY: a global loader query; no instance or device is accessed.
    let Ok(available) = (unsafe { entry.enumerate_instance_extension_properties(None) }) else {
        return false;
    };
    available.iter().any(|property| {
        // SAFETY: the loader returns nul-terminated extension names.
        let name = unsafe { CStr::from_ptr(property.extension_name.as_ptr()) };
        name == ash::khr::portability_enumeration::NAME
    })
}

/// The instance create flags: the portability-enumeration flag, when the loader has it.
pub(super) fn instance_flags(portability: bool) -> vk::InstanceCreateFlags {
    if portability {
        vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR
    } else {
        vk::InstanceCreateFlags::default()
    }
}

pub(crate) struct Context {
    /// The loader's entry point; the window surface (Win32 or Metal) reads it to make its
    /// surface extension wrapper (docs/13 §4.2).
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
    /// The device's compiler rounds each float operation alone, so modules compiled for it
    /// leave `NoContraction` off (`ShaderRegisters::rounds_each_operation`, F1.md).
    pub rounds_each_operation: bool,
    /// Lane dispatches wait only where their ranges meet (`wave_order.rs`), chosen from the
    /// driver (`driver_settings::orders_by_range`).
    pub orders_by_range: bool,
    /// Labels land by an event (`render/label_event.rs`, `driver_settings::lands_by_event`).
    pub lands_by_event: bool,
    /// A pixel program reads its attachment's own pixel (`patched_driver::reads_attachments`).
    pub reads_attachments: bool,
    /// The mesh draw's command, where `supported.mesh` is.
    pub mesh_tasks: Option<ash::ext::mesh_shader::Device>,
    pub place: Place,
    /// Every pipeline this device makes goes through it; kept per title (docs/12 F9).
    pub pipeline_cache: PipelineCache,
    /// Images that are gone, and the memory of others, for the next ones
    /// (`resources/image_pool.rs`, `memory_pool.rs`).
    pub images: ImagePool,
    pub image_memory: MemoryPool,
    /// The timestamp query pools its `Commands` share (`resources/timestamp_pools.rs`).
    pub timestamps: TimestampPools,
}

impl Context {
    pub fn create(index: usize) -> Result<Self, Error> {
        Self::create_for(index, false, true)
    }

    /// On the card `PSXRS_GPU_BUS` names (`device_order::selected_index`).
    #[allow(dead_code)] // The tests' own devices; the host picks its card in `present`.
    pub fn create_selected() -> Result<Self, Error> {
        Self::create(super::device_order::selected_index()?)
    }

    /// `presenting` adds the surface and swapchain extensions a window needs; `kept_tables`
    /// asks for PS5 bindless tables (`driver_settings::keeps_tables`).
    pub fn create_for(index: usize, presenting: bool, kept_tables: bool) -> Result<Self, Error> {
        let entry = super::loader::load().map_err(Error::Loader)?;
        let application = vk::ApplicationInfo::default()
            .application_name(APPLICATION_NAME)
            .api_version(vk::API_VERSION_1_3);
        let surface = if presenting {
            super::present_support::instance_extensions(&entry)?
        } else {
            Vec::new()
        };
        let portability = portability_enumeration(&entry);
        let mut extensions = surface;
        if portability {
            extensions.push(ash::khr::portability_enumeration::NAME.as_ptr());
        }
        let layered = super::driver_settings::offered(&entry);
        if layered {
            extensions.push(ash::ext::layer_settings::NAME.as_ptr());
        }
        let values = super::driver_settings::values(kept_tables);
        let settings = super::driver_settings::settings(&values);
        let mut settings = vk::LayerSettingsCreateInfoEXT::default().settings(&settings);
        let mut create = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(&extensions)
            .flags(instance_flags(portability));
        if layered {
            create = create.push_next(&mut settings);
        }
        // SAFETY: create points to live Rust values and static extension names.
        let instance = unsafe { entry.create_instance(&create, None) }
            .map_err(|error| vk_error("instance creation", error))?;
        match Self::create_device(&instance, index, presenting, kept_tables) {
            Ok(parts) => Ok(Self {
                rounds_each_operation: super::driver_settings::rounds_each_operation(
                    &instance,
                    parts.physical,
                    layered,
                ),
                orders_by_range: super::driver_settings::orders_by_range(&instance, parts.physical),
                lands_by_event: super::driver_settings::lands_by_event(&instance, parts.physical),
                reads_attachments: super::patched_driver::device_reads_attachments(
                    &instance,
                    parts.physical,
                ),
                queue: super::queue::Queue::new(
                    parts.queue,
                    super::driver_settings::joins_submissions(&instance, parts.physical),
                    parts.chained,
                ),
                mesh_tasks: parts
                    .supported
                    .mesh
                    .map(|_| ash::ext::mesh_shader::Device::new(&instance, &parts.device)),
                entry,
                instance,
                physical: parts.physical,
                device: parts.device,
                queue_family: parts.queue_family,
                properties: parts.properties,
                memory: parts.memory,
                max_anisotropy: parts.max_anisotropy,
                supported: parts.supported,
                place: parts.place,
                pipeline_cache: parts.pipeline_cache,
                images: ImagePool::default(),
                image_memory: MemoryPool::default(),
                timestamps: TimestampPools::default(),
            }),
            Err(error) => {
                // SAFETY: instance was created above and no device escaped on failure.
                unsafe { instance.destroy_instance(None) };
                Err(error)
            }
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        self.pipeline_cache.finish(&self.device);
        // SAFETY: this context owns the device; nothing is left running on it at its drop.
        let _ = unsafe { self.device.device_wait_idle() };
        for kept in self.images.drain() {
            // SAFETY: an image of this device whose last owner let it go, with its view and
            // its own memory; nothing uses them.
            unsafe {
                self.device.destroy_image_view(kept.view, None);
                self.device.destroy_image(kept.image, None);
                self.device.free_memory(kept.memory, None);
            }
        }
        for memory in self.image_memory.drain() {
            // SAFETY: an allocation of this device that its image gave up; bound to nothing.
            unsafe { self.device.free_memory(memory, None) };
        }
        self.queue.destroy(&self.device);
        // SAFETY: this context owns the device and instance, and resources drop before it.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
