//! Guest memory for the single-process run (single_process.rs): in-process reads and writes
//! through the image's guarded copies (a guest-window fault becomes a named error, never a host
//! crash), the guest mappings behind `Args`'s `map`/`protect`/…, and the window as
//! `os::GuestSections` so the device reads guest memory by address. There is no second process,
//! so no mirror and no cross-process watch.

#[path = "access/gfx.rs"]
mod gfx;
#[path = "access/sections.rs"]
mod sections;

use std::sync::OnceLock;
use std::sync::atomic::AtomicU64;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, GuestMapper, RegistryError};

use crate::services::platform::LiftImage;

/// The guest's mapping granule (`MAP_PAGE`), the alignment of a placed mapping.
const GRANULE: u64 = 0x4000;
const OUTSIDE: &str = "outside the guest's memory";
const NOT_MAPPED: &str = "is not mapped or does not allow the access";

pub(super) struct Access {
    pub(super) image: LiftImage,
    pub(super) protections: os::Protections,
    /// Where nothing may be mapped (`closed`).
    pub(super) closed: std::ops::Range<u64>,
    /// Waits for the GPU work queued so far; run before memory is unmapped or protected.
    pub(super) settle: OnceLock<Settle>,
    /// Moves on every map, unmap and protect (`GuestSections::generation`).
    pub(super) generation: AtomicU64,
}

pub(super) type Settle = Box<dyn Fn() -> Result<(), RegistryError> + Send + Sync>;

fn refused(kind: &'static str, address: u64, length: usize, reason: &str) -> RegistryError {
    RegistryError::new(
        "guest memory",
        kind,
        format!("{address:#x}+{length:#x}: {reason}"),
    )
}

fn failed(kind: &'static str, address: u64, size: u64, what: &str) -> RegistryError {
    RegistryError::new(
        "guest memory",
        kind,
        format!("{address:#x}+{size:#x} {what}"),
    )
}

impl Access {
    fn inside(&self, kind: &'static str, address: u64, length: usize) -> Result<(), RegistryError> {
        let end = address.checked_add(length as u64);
        if end.is_some_and(|end| end <= self.image.bound) {
            return Ok(());
        }
        Err(refused(kind, address, length, OUTSIDE))
    }
}

impl GuestAccess for Access {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.inside("read", address, bytes.len())?;
        if bytes.is_empty() {
            return Ok(());
        }
        let length = bytes.len();
        self.image
            .read(address, bytes)
            .map_err(|fault| refused("read", address, length, &format!("{fault:#x} {NOT_MAPPED}")))
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.inside("write", address, bytes.len())?;
        if bytes.is_empty() {
            return Ok(());
        }
        self.image.write(address, bytes).map_err(|fault| {
            refused(
                "write",
                address,
                bytes.len(),
                &format!("{fault:#x} {NOT_MAPPED}"),
            )
        })
    }

    /// The write-watch has no macOS arm yet (docs/waves/M5b.md §4): a look says it does not know.
    fn watch(&self, _address: u64, _length: u64, _since: Option<Stamp>) -> Watched {
        Watched::unknown()
    }

    fn written_since(&self, _: u64, _: u64, _: Stamp) -> Option<Vec<(u64, u64)>> {
        None
    }

    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        Some(self)
    }
}

impl GuestMapper for Access {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        let mapped = self.placed(address, size)?;
        if mapped != address {
            let what = format!("placed at {mapped:#x}");
            return Err(failed("amm map", address, size, &what));
        }
        self.protections.set(address, size, protection)
    }

    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.unmapped((address, size))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.protected((address, size), protection)
    }
}

impl Access {
    /// A mapping without an address lands at the runner's next free place.
    fn placed(&self, hint: u64, size: u64) -> Result<u64, RegistryError> {
        let placed = self.image.map(hint, size, GRANULE);
        self.moved();
        placed.ok_or_else(|| failed("map", hint, size, "could not be placed"))
    }

    /// `Args::map_memory` (hinted, with the guest's protection bits).
    pub(super) fn map(&self, hint: u64, size: u64, protection: u32) -> Result<u64, RegistryError> {
        super::refuse_closed(&self.closed, hint, size)?;
        let placed = self.placed(hint, size)?;
        self.protections.set(placed, size, protection)?;
        print_map("map", hint, size, placed);
        Ok(placed)
    }

    /// `Args::reserve_memory`: address space only, nothing committed.
    pub(super) fn reserve(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        super::refuse_closed(&self.closed, hint, size)?;
        let placed = self.image.reserve(hint, size, align, check);
        if let Some(placed) = placed {
            print_map("reserve", hint, size, placed);
        }
        placed.ok_or_else(|| failed("reserve", hint, size, "could not be placed"))
    }

    pub(super) fn unmapped(&self, (address, size): (u64, u64)) -> Result<(), RegistryError> {
        self.settle()?;
        self.moved();
        print_map("unmap", address, size, address);
        if !self.image.unmap(address, size) {
            return Err(failed("unmap", address, size, "could not be unmapped"));
        }
        self.protections.forget(address, size)
    }

    pub(super) fn protected(
        &self,
        (address, size): (u64, u64),
        protection: u32,
    ) -> Result<(), RegistryError> {
        self.settle()?;
        self.moved();
        let access =
            os::Protections::access(protection) & (os::Protections::READ | os::Protections::WRITE);
        if !self.image.protect(address, size, access) {
            let what = format!("to {protection:#x} could not be protected");
            return Err(failed("protect", address, size, &what));
        }
        self.protections.set(address, size, protection)
    }

    pub(super) fn is_mapped(&self, address: u64, size: u64) -> bool {
        self.image.query(address, size)
    }

    fn settle(&self) -> Result<(), RegistryError> {
        self.settle.get().map_or(Ok(()), |settle| settle())
    }
}

/// `PSXRS_DIAG_MAPS`: every placed mapping, so a title's address space can be read (a pointer
/// above the window is then a mapping that was asked for, or one the caller built itself).
fn print_map(kind: &str, hint: u64, size: u64, placed: u64) {
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("PSXRS_DIAG_MAPS").is_some()) {
        eprintln!("lift {kind} hint={hint:#x} size={size:#x} at={placed:#x}");
    }
}
