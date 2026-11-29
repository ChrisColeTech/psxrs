//! Reservation-only fixed-address probes.

use crate::constants::{PS4_HIGH_BASE, PS4_LOW_BASE, PS5_EBOOT_BASE, RESERVATION_BYTES};
use crate::{AddressRange, ProbeError, ReservationReport};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Memory::{
    MEM_FREE, MEM_RELEASE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_NOACCESS, VirtualAlloc,
    VirtualFree, VirtualQuery,
};

struct Reservation {
    address: *mut c_void,
}

impl Reservation {
    fn release(&mut self) -> bool {
        if self.address.is_null() {
            return true;
        }
        // SAFETY: this address is the base returned by VirtualAlloc with MEM_RESERVE.
        let released = unsafe { VirtualFree(self.address, 0, MEM_RELEASE) } != 0;
        if released {
            self.address = std::ptr::null_mut();
        }
        released
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

fn occupied(address: u64) -> Option<AddressRange> {
    // SAFETY: zero is a valid initial state for MEMORY_BASIC_INFORMATION.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: info is writable and the queried pointer is not dereferenced.
    let read = unsafe {
        VirtualQuery(
            address as *const c_void,
            &mut info,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    (read != 0 && info.State != MEM_FREE).then_some(AddressRange {
        start: info.BaseAddress as u64,
        size: info.RegionSize,
    })
}

fn reserve(name: &'static str, start: u64) -> (ReservationReport, Option<Reservation>) {
    let requested = AddressRange {
        start,
        size: RESERVATION_BYTES,
    };
    // SAFETY: reservation only; no bytes are committed or accessed.
    let address = unsafe {
        VirtualAlloc(
            start as *const c_void,
            RESERVATION_BYTES,
            MEM_RESERVE,
            PAGE_NOACCESS,
        )
    };
    if address.is_null() {
        // SAFETY: reads the calling thread's last-error value.
        let error = unsafe { GetLastError() };
        return (
            ReservationReport {
                name,
                requested,
                reserved_at: None,
                occupied: occupied(start),
                os_error: Some(error),
                released: false,
            },
            None,
        );
    }
    (
        ReservationReport {
            name,
            requested,
            reserved_at: Some(address as u64),
            occupied: None,
            os_error: None,
            released: false,
        },
        Some(Reservation { address }),
    )
}

pub fn probe() -> Result<Vec<ReservationReport>, ProbeError> {
    let targets = [
        ("ps4-low", PS4_LOW_BASE),
        ("ps4-high", PS4_HIGH_BASE),
        ("ps5-eboot", PS5_EBOOT_BASE),
    ];
    let (mut reports, mut reservations): (Vec<_>, Vec<_>) = targets
        .into_iter()
        .map(|(name, start)| reserve(name, start))
        .unzip();
    for (report, reservation) in reports.iter_mut().zip(&mut reservations) {
        if let Some(reservation) = reservation {
            report.released = reservation.release();
            if !report.released {
                // SAFETY: reads the calling thread's last-error value.
                let error = unsafe { GetLastError() };
                return Err(ProbeError {
                    operation: "fixed-address release",
                    os_error: Some(error),
                    detail: format!("{} at {:#x}", report.name, report.requested.start),
                });
            }
        }
    }
    Ok(reports)
}
