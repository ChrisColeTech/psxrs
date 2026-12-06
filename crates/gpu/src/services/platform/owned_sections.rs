//! Guest memory as sections this process makes itself (`os::sections`): what the device tests
//! read by address, made the way the runner makes them (pagefile sections, docs/12 F3). Only
//! the test crates compile it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use os::sections::{GuestSection, GuestSections};
use windows_sys::Win32::Foundation::{
    CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, SEC_COMMIT, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// Views are made in 64 KiB steps, as the system maps them.
const STEP: u64 = 0x1_0000;

struct Made {
    section: GuestSection,
    handle: usize,
    view: usize,
}

#[derive(Default)]
pub(crate) struct OwnedSections {
    made: Mutex<Vec<Made>>,
    generation: AtomicU64,
}

impl OwnedSections {
    /// A section at guest `address` holding `words` (then zeros to the next 64 KiB).
    pub fn add(&self, address: u64, words: &[u32]) -> Result<(), String> {
        let size = (words.len() as u64 * 4).next_multiple_of(STEP);
        let (high, low) = ((size >> 32) as u32, size as u32);
        // SAFETY: a new pagefile section and a view of it in this process; both are released
        // in `remove` or `drop`, and the copy writes inside the view only.
        let (handle, view) = unsafe {
            let protection = PAGE_READWRITE | SEC_COMMIT;
            let (none, unnamed) = (std::ptr::null(), std::ptr::null());
            let handle =
                CreateFileMappingW(INVALID_HANDLE_VALUE, none, protection, high, low, unnamed);
            if handle.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size as usize).Value;
            if view.is_null() {
                CloseHandle(handle);
                return Err(std::io::Error::last_os_error().to_string());
            }
            std::ptr::copy_nonoverlapping(words.as_ptr(), view.cast::<u32>(), words.len());
            (handle as usize, view as usize)
        };
        let serial = self.generation.fetch_add(1, Ordering::SeqCst);
        let section = GuestSection {
            address,
            size,
            offset: 0,
            serial,
        };
        let mut made = self.made.lock().map_err(|error| error.to_string())?;
        made.push(Made {
            section,
            handle,
            view,
        });
        Ok(())
    }

    /// Drops the section at guest `address`, as the guest drops a view.
    pub fn remove(&self, address: u64) {
        let Ok(mut made) = self.made.lock() else {
            return;
        };
        if let Some(at) = made.iter().position(|it| it.section.address == address) {
            release(&made.remove(at));
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn release(made: &Made) {
    // SAFETY: the view and handle `add` made, released once.
    unsafe {
        UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
            Value: made.view as _,
        });
        CloseHandle(made.handle as HANDLE);
    }
}

impl Drop for OwnedSections {
    fn drop(&mut self) {
        if let Ok(made) = self.made.get_mut() {
            made.iter().for_each(release);
        }
    }
}

impl GuestSections for OwnedSections {
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    fn live(&self) -> Vec<GuestSection> {
        let Ok(made) = self.made.lock() else {
            return Vec::new();
        };
        let mut live: Vec<GuestSection> = made.iter().map(|it| it.section).collect();
        live.sort_by_key(|section| section.address);
        live
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        let made = self.made.lock().map_err(|error| error.to_string())?;
        let found = made.iter().find(|it| it.section == *section);
        let found = found.ok_or_else(|| format!("no section at {:#x}", section.address))?;
        let mut copy: HANDLE = std::ptr::null_mut();
        // SAFETY: a live handle of this process, copied for the caller, who closes the copy.
        let copied = unsafe {
            let me = GetCurrentProcess();
            let source = found.handle as HANDLE;
            DuplicateHandle(me, source, me, &mut copy, 0, 0, DUPLICATE_SAME_ACCESS)
        };
        match copied {
            0 => Err(std::io::Error::last_os_error().to_string()),
            _ => Ok(copy as usize as u64),
        }
    }
}
