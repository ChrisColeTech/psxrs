//! What the device says it was doing when it was lost (docs/waves/FLWIN.md R2.5, A1). On a
//! device that lists `VK_EXT_device_fault` the feature is turned on at creation, and the first
//! `ERROR_DEVICE_LOST` any call reports prints the driver's fault record once: its description,
//! each faulting address with its kind and precision, and each vendor record. Nothing relies on
//! it; a device without the extension is lost as before, with no record.

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use ash::ext::device_fault;
use ash::vk;

static DEVICE: Mutex<Option<device_fault::Device>> = Mutex::new(None);
static REPORTED: AtomicBool = AtomicBool::new(false);

/// The most addresses and vendor records read from one fault.
const MOST: u32 = 64;

/// The device whose loss is reported: the last one made with the extension.
pub(super) fn watch(instance: &ash::Instance, device: &ash::Device) {
    let watched = device_fault::Device::new(instance, device);
    *DEVICE.lock().unwrap_or_else(PoisonError::into_inner) = Some(watched);
}

/// Prints the fault record once, the first time a loss is seen.
pub(super) fn lost(operation: &str) {
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let held = DEVICE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(device) = held.as_ref() else {
        eprintln!("device lost at {operation}: the device has no fault record (no extension)");
        return;
    };
    match query(device) {
        Some((description, addresses, vendors)) => {
            eprintln!("{}", text(operation, &description, &addresses, &vendors));
        }
        None => eprintln!("device lost at {operation}: the fault record could not be read"),
    }
}

/// An address the device names: its kind, the address, and the precision mask.
pub(super) type Address = (i32, u64, u64);
/// A vendor record: its description, code and data.
pub(super) type Vendor = (String, u64, u64);

fn query(device: &device_fault::Device) -> Option<(String, Vec<Address>, Vec<Vendor>)> {
    let get = device.fp().get_device_fault_info_ext;
    let mut counts = vk::DeviceFaultCountsEXT::default();
    // SAFETY: the counts query takes no arrays; the device was made with the extension.
    let first = unsafe { get(device.device(), &mut counts, std::ptr::null_mut()) };
    if first != vk::Result::SUCCESS && first != vk::Result::INCOMPLETE {
        return None;
    }
    counts.address_info_count = counts.address_info_count.min(MOST);
    counts.vendor_info_count = counts.vendor_info_count.min(MOST);
    counts.vendor_binary_size = 0;
    let mut addresses =
        vec![vk::DeviceFaultAddressInfoEXT::default(); counts.address_info_count as usize];
    let mut vendors =
        vec![vk::DeviceFaultVendorInfoEXT::default(); counts.vendor_info_count as usize];
    let mut info = vk::DeviceFaultInfoEXT {
        p_address_infos: addresses.as_mut_ptr(),
        p_vendor_infos: vendors.as_mut_ptr(),
        ..Default::default()
    };
    // SAFETY: the arrays hold the counts passed, and no vendor binary is asked for.
    let second = unsafe { get(device.device(), &mut counts, &mut info) };
    if second != vk::Result::SUCCESS && second != vk::Result::INCOMPLETE {
        return None;
    }
    let words = |text: &[std::ffi::c_char]| {
        // SAFETY: the driver writes a terminated string into the fixed array.
        unsafe { CStr::from_ptr(text.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    };
    let addresses = addresses.iter().take(counts.address_info_count as usize);
    let addresses = addresses.map(|it| {
        let kind = it.address_type.as_raw();
        (kind, it.reported_address, it.address_precision)
    });
    let vendors = vendors.iter().take(counts.vendor_info_count as usize);
    let vendors = vendors.map(|it| {
        let code = it.vendor_fault_code;
        (words(&it.description), code, it.vendor_fault_data)
    });
    Some((
        words(&info.description),
        addresses.collect(),
        vendors.collect(),
    ))
}

/// The address kinds of `VkDeviceFaultAddressTypeEXT`, in its order.
const KINDS: [&str; 7] = [
    "none",
    "read invalid",
    "write invalid",
    "execute invalid",
    "instruction pointer unknown",
    "instruction pointer invalid",
    "instruction pointer fault",
];

/// The record as lines: what the device said, then each address and vendor record.
pub(super) fn text(
    operation: &str,
    description: &str,
    addresses: &[Address],
    vendors: &[Vendor],
) -> String {
    let mut lines = vec![format!("device lost at {operation}: {description}")];
    for &(kind, address, precision) in addresses {
        let name = usize::try_from(kind).ok().and_then(|at| KINDS.get(at));
        let name = name.map_or_else(|| format!("kind {kind}"), |it| (*it).to_owned());
        lines.push(format!(
            "  {name} at {address:#x} (precision {precision:#x})"
        ));
    }
    for (description, code, data) in vendors {
        lines.push(format!(
            "  vendor {description}: code {code:#x}, data {data:#x}"
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
#[path = "tests/device_fault.rs"]
mod tests;
