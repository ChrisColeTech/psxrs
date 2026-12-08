//! Which physical device an index names. The loader's order isn't stable: on Windows it puts the
//! adapter that drives the main display first, so it changes when the display moves. **An index
//! counts devices as `nvidia-smi` does instead: discrete GPUs by PCI address, then the rest.**
//! A device that doesn't report its PCI address (`VK_EXT_pci_bus_info`) comes after every one
//! that does, in the loader's order, and a discrete one of those is refused by name: its place
//! among the discrete GPUs can't be known.

use ash::{Instance, vk};

#[cfg(not(target_os = "macos"))]
use crate::constants::{DEFAULT_GPU_BUS, GPU_BUS_ENV};
use crate::model::Error;

/// Where a device is, in the order an index counts: field by field, top to bottom.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Place {
    /// Discrete GPUs come first (`false` sorts before `true`).
    pub other: bool,
    /// Devices that report no PCI address come after those that do; their address is zero.
    pub unplaced: bool,
    pub domain: u32,
    pub bus: u32,
    pub device: u32,
    pub function: u32,
    /// The loader's order, which only separates devices with no PCI address.
    pub listed: usize,
}

/// The bus `PSXRS_GPU_BUS` asks for (bus 04 when unset); anything but one or two hex digits is
/// refused by name.
/// The physical device the crate opens. Windows counts by `PSXRS_GPU_BUS` (bus 04 unless set);
/// the Mac has no PCI buses — one integrated GPU that drives the display — so the single device
/// is selected there (docs/13 §4.2).
pub(crate) fn selected_index() -> Result<usize, Error> {
    #[cfg(target_os = "macos")]
    return integrated_index();
    #[cfg(not(target_os = "macos"))]
    index_of_bus(requested_bus()?)
}

/// The Mac's one integrated GPU: index 0. Refused by name when there is none, or more than one
/// (there is no bus to disambiguate). Enumerated with the portability flag so a portability
/// driver (MoltenVK) is listed at all (docs/13 §0.2).
#[cfg(target_os = "macos")]
pub(crate) fn integrated_index() -> Result<usize, Error> {
    let places = enumerate_places()?;
    match places.len() {
        0 => Err(Error::Device {
            index: 0,
            reason: "no physical device was enumerated (a portability driver such as MoltenVK \
                     needs VK_KHR_portability_enumeration, which the loader did not advertise)"
                .into(),
        }),
        1 => Ok(0),
        several => Err(Error::Device {
            index: 0,
            reason: format!(
                "{several} physical devices were enumerated where this Mac's one integrated GPU \
                 was expected; there is no bus to name which one"
            ),
        }),
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn requested_bus() -> Result<u32, Error> {
    parse_bus(std::env::var(GPU_BUS_ENV).ok().as_deref())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn parse_bus(value: Option<&str>) -> Result<u32, Error> {
    let Some(text) = value else {
        return Ok(DEFAULT_GPU_BUS);
    };
    let digits = text.trim();
    let hex = !digits.is_empty() && digits.len() <= 2;
    match u32::from_str_radix(digits, 16) {
        Ok(bus) if hex => Ok(bus),
        _ => Err(Error::Request(format!(
            "{GPU_BUS_ENV}={text:?} is not a PCI bus: two hex digits, such as 02 or 04"
        ))),
    }
}

/// Where the discrete GPU on PCI `bus` is in the order an index counts, if there is one.
#[cfg(not(target_os = "macos"))]
pub(crate) fn index_on_bus(places: &[Place], bus: u32) -> Option<usize> {
    places
        .iter()
        .position(|place| !place.other && !place.unplaced && place.bus == bus)
}

/// The index of the discrete GPU on PCI `bus`, enumerated on an instance of its own; refused by
/// name when no discrete GPU is on that bus.
#[cfg(not(target_os = "macos"))]
pub(crate) fn index_of_bus(bus: u32) -> Result<usize, Error> {
    let places = enumerate_places()?;
    index_on_bus(&places, bus).ok_or_else(|| {
        Error::Request(format!(
            "{GPU_BUS_ENV}: no discrete GPU on PCI bus {bus:02x} ({} devices enumerated)",
            places.len()
        ))
    })
}

/// Every device's place, enumerated on the loader with the portability flag set.
fn enumerate_places() -> Result<Vec<Place>, Error> {
    // SAFETY: ash loads the process Vulkan loader and owns its function table.
    let entry = unsafe { ash::Entry::load() }.map_err(|error| Error::Loader(error.to_string()))?;
    let instance = enumeration_instance(&entry)?;
    let places = placed(&instance).map(|all| all.into_iter().map(|(place, _)| place).collect());
    // SAFETY: instance was created above and nothing made from it outlives this call.
    unsafe { instance.destroy_instance(None) };
    places
}

/// An instance for enumerating physical devices: the portability flag lets the loader list a
/// portability driver (docs/13 §4.2).
fn enumeration_instance(entry: &ash::Entry) -> Result<Instance, Error> {
    let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let portability = super::context::portability_enumeration(entry);
    let mut extensions: Vec<*const i8> = Vec::new();
    if portability {
        extensions.push(ash::khr::portability_enumeration::NAME.as_ptr());
    }
    let create = vk::InstanceCreateInfo::default()
        .application_info(&application)
        .enabled_extension_names(&extensions)
        .flags(super::context::instance_flags(portability));
    // SAFETY: create points to live values.
    unsafe { entry.create_instance(&create, None) }
        .map_err(|error| super::context::vk_error("instance creation", error))
}

/// Every device with where it is, in the order an index counts.
fn placed(instance: &Instance) -> Result<Vec<(Place, vk::PhysicalDevice)>, Error> {
    // SAFETY: instance is live for the enumeration.
    let physicals = unsafe { instance.enumerate_physical_devices() }
        .map_err(|error| super::context::vk_error("physical-device enumeration", error))?;
    let mut placed = Vec::with_capacity(physicals.len());
    for (listed, physical) in physicals.into_iter().enumerate() {
        placed.push((place(instance, physical, listed)?, physical));
    }
    placed.sort_by_key(|(place, _)| *place);
    Ok(placed)
}

/// The device at `index`, in the order above, and where it is.
pub(super) fn physical_at(
    instance: &Instance,
    index: usize,
) -> Result<(vk::PhysicalDevice, Place), Error> {
    let placed = placed(instance)?;
    let count = placed.len();
    let (place, physical) = *placed.get(index).ok_or_else(|| Error::Device {
        index,
        reason: format!("only {count} physical devices were enumerated"),
    })?;
    Ok((physical, place))
}

fn place(instance: &Instance, physical: vk::PhysicalDevice, listed: usize) -> Result<Place, Error> {
    // SAFETY: physical was returned by this instance.
    let extensions = unsafe { instance.enumerate_device_extension_properties(physical) }
        .map_err(|error| super::context::vk_error("device-extension enumeration", error))?;
    let named = |extension: &vk::ExtensionProperties| {
        extension.extension_name_as_c_str() == Ok(ash::ext::pci_bus_info::NAME)
    };
    let reported = extensions.iter().any(named);
    let mut pci = vk::PhysicalDevicePCIBusInfoPropertiesEXT::default();
    let mut properties = vk::PhysicalDeviceProperties2::default();
    if reported {
        properties = properties.push_next(&mut pci);
    }
    // SAFETY: physical was returned by this instance, which asked for Vulkan 1.3, and a
    // chained structure is there only when its extension is supported (checked above).
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    let other = properties.properties.device_type != vk::PhysicalDeviceType::DISCRETE_GPU;
    if !reported && !other {
        return Err(Error::Device {
            index: listed,
            reason: "in the loader's order: a discrete GPU without VK_EXT_pci_bus_info, so its \
                     place among the discrete GPUs can't be known"
                .to_owned(),
        });
    }
    Ok(Place {
        other,
        unplaced: !reported,
        domain: pci.pci_domain,
        bus: pci.pci_bus,
        device: pci.pci_device,
        function: pci.pci_function,
        listed,
    })
}

#[cfg(test)]
#[path = "tests/device_order.rs"]
mod tests;
