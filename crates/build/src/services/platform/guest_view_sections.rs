//! The mirror's sections, for a device that maps and imports them itself to read guest memory
//! by address (`os::sections`, docs/waves/RDNA.md batch 12). The device maps its own view of
//! each, from a copy of the runner's handle, so the mirror's unmapping never reaches it.

use std::sync::PoisonError;

use os::sections::{GuestSection, GuestSections};
use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{GuestView, LoggedView};

fn section(view: &LoggedView) -> GuestSection {
    GuestSection {
        address: view.address,
        size: view.size,
        offset: view.offset,
        serial: view.serial,
    }
}

impl GuestSections for GuestView {
    fn generation(&self) -> u64 {
        self.follow();
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        mirror.generation
    }

    fn live(&self) -> Vec<GuestSection> {
        self.follow();
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        let mut live: Vec<GuestSection> = mirror.slots.values().map(section).collect();
        live.sort_by_key(|section| section.address);
        live
    }

    fn open(&self, wanted: &GuestSection) -> Result<u64, String> {
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        let found = mirror.slots.values().find(|view| section(view) == *wanted);
        let Some(view) = found else {
            return Err(format!(
                "the view at {:#x} is no longer live",
                wanted.address
            ));
        };
        let mut copy: HANDLE = std::ptr::null_mut();
        // SAFETY: the runner keeps a live view's handle open until this process has said it saw
        // the view die, which takes the mirror's write lock, held off by the read lock here.
        let copied = unsafe {
            let (me, source) = (GetCurrentProcess(), view.handle as usize as HANDLE);
            DuplicateHandle(
                self.runner,
                source,
                me,
                &mut copy,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        match copied {
            0 => Err(format!(
                "DuplicateHandle: {}",
                std::io::Error::last_os_error()
            )),
            _ => Ok(copy as usize as u64),
        }
    }
}
