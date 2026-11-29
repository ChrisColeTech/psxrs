use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent};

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
    pub info: DeviceInfo,
}

// SAFETY: the handle and OVERLAPPED are owned by Device and used only on its polling thread.
unsafe impl Send for Device {}

impl Device {
    pub fn open(info: DeviceInfo) -> Option<Self> {
        // SAFETY: path is NUL-terminated; the handle and event are owned by the returned Device.
        unsafe {
            let handle = CreateFileW(
                info.path.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            );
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
                info,
            })
        }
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
