//! Ownership of the named slot mapping and its events.
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::CreateEventW;

use crate::constants::slots as words;

pub struct Slots {
    pub(super) view: *mut u8,
    mapping: HANDLE,
    pub(super) door: HANDLE,
    pub(super) requests: Vec<HANDLE>,
    pub(super) answers: Vec<HANDLE>,
}

// SAFETY: shared words are atomic; each slot's payload is accessed by its two peers in turn.
unsafe impl Send for Slots {}
// SAFETY: as above; the mapping outlives every reference to it.
unsafe impl Sync for Slots {}

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}

fn event(name: &str) -> Result<HANDLE, String> {
    // SAFETY: an auto-reset event, not set, with a NUL-terminated name.
    let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(name).as_ptr()) };
    if handle.is_null() {
        return Err(format!(
            "CreateEvent {name}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(handle)
}

impl Slots {
    pub fn create(name: &str) -> Result<Self, String> {
        // SAFETY: a paging-file-backed section of BLOCK_BYTES bytes with a terminated name.
        let mapping = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                words::BLOCK_BYTES as u32,
                wide(name).as_ptr(),
            )
        };
        if mapping.is_null() {
            return Err(format!(
                "CreateFileMapping {name}: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: the whole section, read-write; checked below.
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
        let mut slots = Self {
            view: view.Value.cast(),
            mapping,
            door: std::ptr::null_mut(),
            requests: Vec::new(),
            answers: Vec::new(),
        };
        if slots.view.is_null() {
            return Err(format!(
                "MapViewOfFile {name}: {}",
                std::io::Error::last_os_error()
            ));
        }
        slots.door = event(&format!("{name}-door"))?;
        for slot in 0..words::SLOTS {
            slots.requests.push(event(&format!("{name}-q{slot}"))?);
            slots.answers.push(event(&format!("{name}-a{slot}"))?);
        }
        // SAFETY: ours alone until the guest starts; a fresh section is zero initialized.
        unsafe {
            slots.view.cast::<u32>().write(words::MAGIC);
            slots.view.cast::<u32>().add(1).write(words::VERSION);
        }
        Ok(slots)
    }
}

impl Drop for Slots {
    fn drop(&mut self) {
        // SAFETY: each acquired handle and view is released exactly once, including partial setup.
        unsafe {
            for event in self
                .requests
                .iter()
                .chain(&self.answers)
                .chain([&self.door])
            {
                if !event.is_null() {
                    CloseHandle(*event);
                }
            }
            if !self.view.is_null() {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view.cast(),
                });
            }
            CloseHandle(self.mapping);
        }
    }
}
