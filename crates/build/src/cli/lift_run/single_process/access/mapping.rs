//! The guest's mappings behind `Args`'s `map`/`protect`/… (`GuestMapper`): placed, unmapped and
//! protected in the image, each with the write tracker told (`track.rs`): the range's pages are
//! disarmed and not plain while it changes, and plain again when it ends committed read-write.

use os::{GuestMapper, RegistryError};

use super::{Access, GRANULE, failed};

impl GuestMapper for Access {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        let mapped = self.placed(address, size)?;
        if mapped != address {
            let what = format!("placed at {mapped:#x}");
            return Err(failed("amm map", address, size, &what));
        }
        self.recorded(self.protections.set(address, size, protection))
    }

    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.unmapped((address, size))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.protected((address, size), protection)
    }
}

impl Access {
    /// Runs a change of `range` with the tracker told, or alone when there is none.
    fn changing<T>(&self, range: (u64, u64), work: impl FnOnce() -> T) -> T {
        match &self.track {
            Some(track) => track.changing(range, work),
            None => work(),
        }
    }

    /// The pages of a range that ended committed read-write may be armed.
    fn now_plain(&self, address: u64, size: u64) {
        if let Some(track) = &self.track {
            track.plain(address, size);
        }
    }

    /// A mapping without an address lands at the runner's next free place; one with an address
    /// is committed there, over whatever was (`map_place`), so that range is what changes.
    fn placed(&self, hint: u64, size: u64) -> Result<u64, RegistryError> {
        let known = if hint == 0 { 0 } else { size };
        let placed = self.changing((hint, known), || self.image.map(hint, size, GRANULE));
        self.moved();
        if let Some(placed) = placed {
            self.now_plain(placed, size);
        }
        placed.ok_or_else(|| failed("map", hint, size, "could not be placed"))
    }

    /// `Args::map_memory` (hinted, with the guest's protection bits).
    pub(in super::super) fn map(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
    ) -> Result<u64, RegistryError> {
        super::super::refuse_closed(&self.closed, hint, size)?;
        let placed = self.placed(hint, size)?;
        self.recorded(self.protections.set(placed, size, protection))?;
        print_map("map", hint, size, placed);
        Ok(placed)
    }

    /// `Args::reserve_memory`: address space only, nothing committed.
    pub(in super::super) fn reserve(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        super::super::refuse_closed(&self.closed, hint, size)?;
        let placed = self.image.reserve(hint, size, align, check);
        if let Some(placed) = placed {
            print_map("reserve", hint, size, placed);
        }
        placed.ok_or_else(|| failed("reserve", hint, size, "could not be placed"))
    }

    pub(in super::super) fn unmapped(
        &self,
        (address, size): (u64, u64),
    ) -> Result<(), RegistryError> {
        self.settle()?;
        self.moved();
        print_map("unmap", address, size, address);
        if !self.changing((address, size), || self.image.unmap(address, size)) {
            return Err(failed("unmap", address, size, "could not be unmapped"));
        }
        self.recorded(self.protections.forget(address, size))
    }

    pub(in super::super) fn protected(
        &self,
        (address, size): (u64, u64),
        protection: u32,
    ) -> Result<(), RegistryError> {
        self.settle()?;
        self.moved();
        let access =
            os::Protections::access(protection) & (os::Protections::READ | os::Protections::WRITE);
        let protect = || self.image.protect(address, size, access);
        if !self.changing((address, size), protect) {
            let what = format!("to {protection:#x} could not be protected");
            return Err(failed("protect", address, size, &what));
        }
        if access & os::Protections::WRITE != 0 {
            self.now_plain(address, size);
        }
        self.recorded(self.protections.set(address, size, protection))
    }

    /// After the protections record changed: the device's view of the GPU's memory
    /// (`GuestSections::live`) is read from it, so the generation moves again once it holds
    /// the change.
    fn recorded(&self, done: Result<(), RegistryError>) -> Result<(), RegistryError> {
        self.moved();
        done
    }

    pub(in super::super) fn is_mapped(&self, address: u64, size: u64) -> bool {
        self.image.query(address, size)
    }

    fn settle(&self) -> Result<(), RegistryError> {
        self.settle.get().map_or(Ok(()), |settle| settle())
    }
}

/// `PSXRS_DIAG_MAPS`: every placed mapping, so a title's address space can be read (a pointer
/// above the window is then a mapping that was asked for, or one the caller built itself).
fn print_map(kind: &str, hint: u64, size: u64, placed: u64) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("PSXRS_DIAG_MAPS").is_some()) {
        eprintln!("lift {kind} hint={hint:#x} size={size:#x} at={placed:#x}");
    }
}
