use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetFeature;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

use super::hid_discovery::DeviceInfo;

pub enum Read {
    Report(Vec<u8>),
    Empty,
    Gone(u32),
}

pub struct Device {
    handle: HANDLE,
    overlapped: Box<OVERLAPPED>,
    buffer: Vec<u8>,
    pending: bool,
    writable: bool,
    pub info: DeviceInfo,
}

/// How long one output report may take before it is given up.
const WRITE_WAIT_MS: u32 = 30;

// SAFETY: the handle and OVERLAPPED are owned by Device and used only on its polling thread.
unsafe impl Send for Device {}

impl Device {
    pub fn open(info: DeviceInfo) -> Option<Self> {
        // SAFETY: path is NUL-terminated; the handle and event are owned by the returned Device.
        unsafe {
            let open = |access| {
                CreateFileW(
                    info.path.as_ptr(),
                    access,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    std::ptr::null_mut(),
                )
            };
            // Writing drives the motors and the light bar; a pad that refuses it is still read.
            let mut handle = open(GENERIC_READ | GENERIC_WRITE);
            let writable = handle != INVALID_HANDLE_VALUE;
            if !writable {
                handle = open(GENERIC_READ);
            }
            if handle == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut overlapped: Box<OVERLAPPED> = Box::new(std::mem::zeroed());
            overlapped.hEvent = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if overlapped.hEvent.is_null() {
                CloseHandle(handle);
                return None;
            }
            let length = usize::from(info.input_len.max(64));
            Some(Self {
                handle,
                overlapped,
                buffer: vec![0; length],
                pending: false,
                writable,
                info,
            })
        }
    }

    /// Sends one output report, waiting at most `WRITE_WAIT_MS`. False: not sent.
    pub fn write(&mut self, report: &[u8]) -> bool {
        if !self.writable {
            return false;
        }
        let mut packet = report.to_vec();
        packet.resize(packet.len().max(usize::from(self.info.output_len)), 0);
        // SAFETY: the handle is live; the OVERLAPPED and its event live until the write has
        // completed or been cancelled and reaped, both before this block ends.
        unsafe {
            let mut overlapped: OVERLAPPED = std::mem::zeroed();
            overlapped.hEvent = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if overlapped.hEvent.is_null() {
                return false;
            }
            let (pointer, length) = (packet.as_ptr(), packet.len() as u32);
            let mut done = 0u32;
            let mut sent = WriteFile(self.handle, pointer, length, &mut done, &mut overlapped) != 0;
            if !sent && GetLastError() == ERROR_IO_PENDING {
                if WaitForSingleObject(overlapped.hEvent, WRITE_WAIT_MS) != WAIT_OBJECT_0 {
                    CancelIoEx(self.handle, &overlapped);
                }
                sent = GetOverlappedResult(self.handle, &overlapped, &mut done, 1) != 0;
            }
            CloseHandle(overlapped.hEvent);
            sent
        }
    }

    /// Feature report `id`, `length` bytes with the id; None when the pad does not give it.
    pub fn feature(&self, id: u8, length: usize) -> Option<Vec<u8>> {
        let mut report = vec![0u8; length.max(2)];
        report[0] = id;
        let size = u32::try_from(report.len()).ok()?;
        // SAFETY: the handle is live and `report` is a writable buffer of `size` bytes.
        let given = unsafe { HidD_GetFeature(self.handle, report.as_mut_ptr().cast(), size) };
        given.then_some(report)
    }

    pub fn read(&mut self) -> Read {
        let mut read = 0u32;
        // SAFETY: handle/event are live, OVERLAPPED and buffer are owned and remain pinned in Device.
        unsafe {
            if self.pending {
                if GetOverlappedResult(self.handle, &*self.overlapped, &mut read, 0) == 0 {
                    let error = GetLastError();
                    if error == ERROR_IO_INCOMPLETE {
                        return Read::Empty;
                    }
                    self.pending = false;
                    return Read::Gone(error);
                }
                self.pending = false;
                return Read::Report(self.buffer[..read as usize].to_vec());
            }
            ResetEvent(self.overlapped.hEvent);
            let wanted = u32::from(self.info.input_len.max(1)).min(self.buffer.len() as u32);
            if ReadFile(
                self.handle,
                self.buffer.as_mut_ptr(),
                wanted,
                &mut read,
                &mut *self.overlapped,
            ) == 0
            {
                let error = GetLastError();
                if error == ERROR_IO_PENDING {
                    self.pending = true;
                    return Read::Empty;
                }
                return Read::Gone(error);
            }
            Read::Report(self.buffer[..read as usize].to_vec())
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: these are Device's live handles; pending I/O is cancelled before storage is freed.
        unsafe {
            if self.pending {
                let mut read = 0;
                CancelIoEx(self.handle, &*self.overlapped);
                GetOverlappedResult(self.handle, &*self.overlapped, &mut read, 1);
            }
            CloseHandle(self.overlapped.hEvent);
            CloseHandle(self.handle);
        }
    }
}
