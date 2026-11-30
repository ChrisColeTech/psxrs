use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::AtomicUsize;

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE, VirtualAlloc, VirtualFree, VirtualProtect,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::execution::{count, decrement, increment};
use super::memory::last_error;
use crate::RuntimeError;
use crate::module_image::ModuleImage;

static MAPPINGS: AtomicUsize = AtomicUsize::new(0);
const PAGE_SIZE: u64 = 0x1000;

pub(crate) struct Mapping {
    address: *mut c_void,
}

impl Mapping {
    pub(crate) fn new(module: &ModuleImage) -> Result<Self, RuntimeError> {
        let start = module
            .sections
            .first()
            .map(|section| section.address)
            .ok_or_else(|| RuntimeError::new("mapping", "module", "has no sections"))?;
        let end = module
            .sections
            .iter()
            .filter_map(|section| section.address.checked_add(section.bytes.len() as u64))
            .max()
            .ok_or_else(|| RuntimeError::new("mapping", "module", "range overflow"))?;
        if start & 0xffff != 0
            || module
                .sections
                .iter()
                .any(|section| section.address & 0xfff != 0)
        {
            return Err(RuntimeError::new(
                "mapping",
                format!("{start:#x}"),
                "module and sections are not allocation aligned",
            ));
        }
        let size = usize::try_from(end - start)
            .map_err(|_| RuntimeError::new("mapping", "module", "size overflow"))?;
        // SAFETY: reserves an inaccessible range at the manifest address.
        let address =
            unsafe { VirtualAlloc(start as *const c_void, size, MEM_RESERVE, PAGE_NOACCESS) };
        if address as u64 != start {
            if !address.is_null() {
                // SAFETY: releases the unexpected reservation returned above.
                unsafe { VirtualFree(address, 0, MEM_RELEASE) };
            }
            return Err(last_error("mapping", &format!("cannot reserve {start:#x}")).into());
        }
        // SAFETY: commits the complete reservation once so overlapping ELF load segments can overlay it.
        let committed = unsafe { VirtualAlloc(address, size, MEM_COMMIT, PAGE_READWRITE) };
        if committed.is_null() {
            // SAFETY: releases the reservation acquired above after commit failure.
            unsafe { VirtualFree(address, 0, MEM_RELEASE) };
            return Err(last_error("mapping", "module commit failed").into());
        }
        let mapping = Self { address };
        increment(&MAPPINGS);
        for section in &module.sections {
            mapping.copy(section.address, &section.bytes[..section.file_size]);
        }
        for section in &module.sections {
            for &(start, end) in &section.patch_ranges {
                mapping.copy(section.address + start as u64, &section.bytes[start..end]);
            }
        }
        mapping.protect(start, 0, size)?;
        for (page, flags) in page_flags(module) {
            mapping.protect(page, flags, PAGE_SIZE as usize)?;
        }
        // SAFETY: publishes all copied executable bytes for this process.
        if unsafe { FlushInstructionCache(GetCurrentProcess(), address, size) } == 0 {
            return Err(last_error("mapping", "instruction cache flush failed").into());
        }
        Ok(mapping)
    }

    fn copy(&self, address: u64, bytes: &[u8]) {
        // SAFETY: the complete module reservation is committed writable during segment overlay.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
    }

    fn protect(&self, address: u64, flags: u32, size: usize) -> Result<(), RuntimeError> {
        let mut previous = 0;
        // SAFETY: changes protection on the committed section range.
        if unsafe {
            VirtualProtect(
                address as *const c_void,
                size,
                protection(flags),
                &mut previous,
            )
        } == 0
        {
            return Err(last_error("mapping", "section protection failed").into());
        }
        Ok(())
    }
}

fn page_flags(module: &ModuleImage) -> BTreeMap<u64, u32> {
    let mut pages = BTreeMap::new();
    for section in &module.sections {
        let end = section.address + section.bytes.len() as u64;
        let mut page = section.address & !(PAGE_SIZE - 1);
        while page < end {
            *pages.entry(page).or_default() |= section.flags;
            page += PAGE_SIZE;
        }
    }
    pages
}

impl Drop for Mapping {
    fn drop(&mut self) {
        if !self.address.is_null() {
            // SAFETY: releases the reservation uniquely owned by this object.
            if unsafe { VirtualFree(self.address, 0, MEM_RELEASE) } != 0 {
                decrement(&MAPPINGS);
                self.address = std::ptr::null_mut();
            }
        }
    }
}

pub(crate) fn mapping_count() -> usize {
    count(&MAPPINGS)
}

fn protection(flags: u32) -> u32 {
    match (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0) {
        (true, true, _) => PAGE_EXECUTE_READWRITE,
        (true, false, true) => PAGE_EXECUTE_READ,
        (true, false, false) => PAGE_EXECUTE,
        (false, true, _) => PAGE_READWRITE,
        (false, false, true) => PAGE_READONLY,
        (false, false, false) => PAGE_NOACCESS,
    }
}
