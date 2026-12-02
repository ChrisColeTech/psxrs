//! The probe's cases that change a page itself: its protection (`PROTECT`) and its commit
//! (`UNMAP` then `MAP`), done from the host on the guest's handle.

use std::ffi::c_void;

use crate::host::Guest;
use crate::probe::{line, page, written};
use crate::shared::COMMAND_STORE;
use crate::sys::{self, PAGE};

/// `PROTECT` as the runner does it (`VirtualProtect`), here from the host: a page made
/// read-only and writable again, then written, and a written page whose protection changes
/// before the report. Also with an executable protection, as the image's pages have.
pub fn protect_cases(guest: &Guest) -> Result<bool, String> {
    let set = |index: u64, protection: u32| -> Result<(), String> {
        let mut old = 0u32;
        let address = page(guest, index) as *mut c_void;
        // SAFETY: the page is inside the guest's committed area.
        let ok =
            unsafe { sys::VirtualProtectEx(guest.process.0, address, PAGE, protection, &mut old) };
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("protect of page {index} failed"))
        }
    };
    let mut pass = true;
    written(guest, true)?;
    set(30, sys::PAGE_READONLY)?;
    set(30, sys::PAGE_READWRITE)?;
    set(31, sys::PAGE_EXECUTE_READWRITE)?;
    guest.control.run(COMMAND_STORE, page(guest, 30));
    guest.control.run(COMMAND_STORE, page(guest, 31));
    pass &= line(
        "guest stores after a protection change",
        &written(guest, true)?,
        &[30, 31],
    );
    guest.control.run(COMMAND_STORE, page(guest, 32));
    set(32, sys::PAGE_READONLY)?;
    set(32, sys::PAGE_READWRITE)?;
    pass &= line(
        "a store, then a protection change, then the report",
        &written(guest, true)?,
        &[32],
    );
    set(31, sys::PAGE_READWRITE)?;
    Ok(pass)
}

/// Working-set trims in each order against a reset, a host read (which brings the page back)
/// and a store, one page each, 20 times. Prints how many stores were not reported.
pub fn trim_cases(guest: &Guest) -> Result<bool, String> {
    let process = guest.process;
    let mut bytes = [0u8; 8];
    let mut lost = [0u32; 4];
    for round in 0..20u64 {
        for (case, slot) in lost.iter_mut().enumerate() {
            let index = 40 + case as u64;
            let at = page(guest, index) + 8 * (round % 64);
            let store = |by_host: bool| {
                if by_host {
                    process.write(at, &(round + 1).to_le_bytes())
                } else {
                    guest.control.run(COMMAND_STORE, at);
                    true
                }
            };
            store(true);
            match case {
                // written, reset, trimmed, read back, then stored by the guest
                0 => {
                    written(guest, true)?;
                    process.trim();
                    process.read(at, &mut bytes);
                    store(false);
                }
                // written, trimmed, reset, read back, then stored by the guest
                1 => {
                    process.trim();
                    written(guest, true)?;
                    process.read(at, &mut bytes);
                    store(false);
                }
                // written, reset, trimmed, then stored by the guest without a read
                2 => {
                    written(guest, true)?;
                    process.trim();
                    store(false);
                }
                // written, reset, trimmed, read back, then written by the host
                _ => {
                    written(guest, true)?;
                    process.trim();
                    process.read(at, &mut bytes);
                    store(true);
                }
            }
            *slot += u32::from(!written(guest, true)?.contains(&index));
        }
    }
    println!("info trims: stores not reported, of 20 each, by order: {lost:?}");
    Ok(lost.iter().all(|&count| count == 0))
}

/// Decommits the page and commits it again, as `UNMAP` then `MAP` do.
pub fn recommit(guest: &Guest, index: u64) -> Result<(), String> {
    let address = page(guest, index) as *mut c_void;
    // SAFETY: the page is inside the guest's committed area; the guest touches it only on
    // command.
    let ok = unsafe {
        sys::VirtualFreeEx(guest.process.0, address, PAGE, sys::MEM_DECOMMIT) != 0
            && !sys::VirtualAllocEx(
                guest.process.0,
                address,
                PAGE,
                sys::MEM_COMMIT,
                sys::PAGE_READWRITE,
            )
            .is_null()
    };
    if ok {
        Ok(())
    } else {
        Err(format!("decommit or commit of page {index} failed"))
    }
}
