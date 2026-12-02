//! Which physical device an index names. The loader's order isn't stable: on Windows it puts the
//! adapter that drives the main display first, so it changes when the display moves. **An index
//! counts devices as `nvidia-smi` does instead: discrete GPUs by PCI address, then the rest.**
//! A device that doesn't report its PCI address (`VK_EXT_pci_bus_info`) comes after every one
//! that does, in the loader's order, and a discrete one of those is refused by name: its place
//! among the discrete GPUs can't be known.

use ash::{Instance, vk};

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

/// The device at `index`, in the order above, and where it is.
pub(super) fn physical_at(
    instance: &Instance,
    index: usize,
) -> Result<(vk::PhysicalDevice, Place), Error> {
    // SAFETY: instance is live for the enumeration.
    let physicals = unsafe { instance.enumerate_physical_devices() }
        .map_err(|error| super::context::vk_error("physical-device enumeration", error))?;
    let mut placed = Vec::with_capacity(physicals.len());
    for (listed, physical) in physicals.into_iter().enumerate() {
        placed.push((place(instance, physical, listed)?, physical));
    }
    placed.sort_by_key(|(place, _)| *place);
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
