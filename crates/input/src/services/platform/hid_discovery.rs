use std::ffi::c_void;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub path: Vec<u16>,
    pub vendor: u16,
    pub product_id: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub feature_len: u16,
    pub product: String,
    pub bluetooth: bool,
}

fn describe(path: Vec<u16>) -> Option<DeviceInfo> {
    // SAFETY: path is NUL-terminated and the returned handle is closed before return.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: all structures carry their documented sizes and handle is a live HID interface.
    let result = unsafe {
        let mut attributes: HIDD_ATTRIBUTES = std::mem::zeroed();
        attributes.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
        if !HidD_GetAttributes(handle, &mut attributes) || attributes.VendorID != 0x054c {
            CloseHandle(handle);
            return None;
        }
        let mut prepared: PHIDP_PREPARSED_DATA = 0;
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        if !HidD_GetPreparsedData(handle, &mut prepared)
            || HidP_GetCaps(prepared, &mut caps) != HIDP_STATUS_SUCCESS
        {
            if prepared != 0 {
                HidD_FreePreparsedData(prepared);
            }
            CloseHandle(handle);
            return None;
        }
        HidD_FreePreparsedData(prepared);
        let mut name = [0u16; 128];
        let has_name = HidD_GetProductString(
            handle,
            name.as_mut_ptr().cast::<c_void>(),
            (name.len() * 2) as u32,
        );
        CloseHandle(handle);
        let length = if has_name {
            name.iter()
                .position(|value| *value == 0)
                .unwrap_or(name.len())
        } else {
            0
        };
        let lower = String::from_utf16_lossy(&path).to_ascii_lowercase();
        DeviceInfo {
            path,
            vendor: attributes.VendorID,
            product_id: attributes.ProductID,
            input_len: caps.InputReportByteLength,
            output_len: caps.OutputReportByteLength,
            feature_len: caps.FeatureReportByteLength,
            product: String::from_utf16_lossy(&name[..length]),
            bluetooth: lower.contains("bthenum") || lower.contains("{00001124-"),
        }
    };
    Some(result)
}

pub fn enumerate() -> Vec<DeviceInfo> {
    let mut found = Vec::new();
    // SAFETY: SetupAPI structures are initialized with documented sizes; every allocated list is
    // destroyed and copied paths are NUL-terminated before handles are opened.
    unsafe {
        let list = SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_HID,
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if list == INVALID_HANDLE_VALUE as HDEVINFO {
            return found;
        }
        for index in 0.. {
            let mut interface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            interface.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(
                list,
                std::ptr::null(),
                &GUID_DEVINTERFACE_HID,
                index,
                &mut interface,
            ) == 0
            {
                break;
            }
            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                list,
                &interface,
                std::ptr::null_mut(),
                0,
                &mut needed,
                std::ptr::null_mut(),
            );
            let mut storage = vec![0u64; (needed as usize).div_ceil(8)];
            let detail = storage
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                list,
                &interface,
                detail,
                needed,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) == 0
            {
                continue;
            }
            let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
            let mut length = 0usize;
            while *start.add(length) != 0 {
                length += 1;
            }
            let mut path = std::slice::from_raw_parts(start, length).to_vec();
            path.push(0);
            if let Some(info) = describe(path) {
                found.push(info);
            }
        }
        SetupDiDestroyDeviceInfoList(list);
    }
    found
}
