//! An import's `os::Args` in the single-process run: the registers and stack words the image
//! handed up (`ImportCall`), and guest memory, mappings and calls through `Access`.

use os::{GuestAccess, GuestCall, GuestCallResult, RegistryError};

use super::access::Access;
use crate::services::platform::ImportCall;

pub(super) struct ImportArgs<'a> {
    pub(super) call: &'a ImportCall<'a>,
    pub(super) access: &'a Access,
    /// The import being served, for a diagnostic that names the writer of a value.
    pub(super) import: (&'a str, &'a str),
}

impl<'a> os::Args for ImportArgs<'a> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.call.integers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        let lo = *self.call.vectors.get(2 * index)?;
        let hi = *self.call.vectors.get(2 * index + 1)?;
        Some((u128::from(hi) << 64) | u128::from(lo))
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.call.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        GuestAccess::read(self.access, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        // `PSXRS_DIAG_TAG=<hex>`: an import that writes a tagged, in-window pointer names
        // itself here, before the guest's own store diagnostic can (`lift_image/serve.rs`).
        if let Some(tag) = tag() {
            static SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            for (at, qword) in bytes.as_chunks::<8>().0.iter().enumerate() {
                let value = u64::from_le_bytes(*qword);
                let prefix = value >> 24 == tag >> 24 && value & 0xff_ffff_ffff < 0x40_0000_0000;
                if prefix && SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 200 {
                    let (library, nid) = self.import;
                    eprintln!(
                        "lift import tag write {library}:{nid} caller={:#x} at={:#x} value={value:#x}",
                        self.call.caller,
                        address + 8 * at as u64
                    );
                }
            }
        }
        watch("writes", self.import, address, bytes.len() as u64);
        GuestAccess::write(self.access, address, bytes)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        let mapped = self.access.map(hint, size, protection)?;
        watch("maps", self.import, mapped, size);
        Ok(mapped)
    }

    fn reserve_memory(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        self.access.reserve(hint, size, align, check)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        watch("unmaps", self.import, address, size);
        self.access.unmapped((address, size))
    }

    fn protect_memory(
        &self,
        address: u64,
        size: u64,
        protection: u32,
    ) -> Result<(), RegistryError> {
        self.access.protected((address, size), protection)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        self.access.protections.reported(address)
    }

    fn memory_region(&self, address: u64) -> Result<Option<(u64, u64, u32)>, RegistryError> {
        self.access.protections.region(address)
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        Ok(self.access.is_mapped(address, size))
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(self.call.fs_base)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        self.access.guest_call(self.call.thread, call)
    }
}

/// `PSXRS_DIAG_WRITE_WATCH=<hex>`: an import's write, map or unmap that covers the address
/// names itself (the GPU stack's own writes print from `gpu::services::write_watch`).
fn watch(what: &str, import: (&str, &str), address: u64, size: u64) {
    static WATCHED: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let watched = WATCHED.get_or_init(|| {
        let text = std::env::var("PSXRS_DIAG_WRITE_WATCH").ok()?;
        u64::from_str_radix(text.trim_start_matches("0x"), 16).ok()
    });
    if let Some(at) = *watched
        && address <= at
        && at < address.saturating_add(size)
    {
        let (library, nid) = import;
        eprintln!("diag write watch {at:#x}: import {library}:{nid} {what} {address:#x}+{size:#x}");
    }
}

/// The tag `PSXRS_DIAG_TAG` names, read once; none without the variable.
fn tag() -> Option<u64> {
    static TAG: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *TAG.get_or_init(|| {
        std::env::var("PSXRS_DIAG_TAG")
            .ok()
            .and_then(|text| u64::from_str_radix(&text, 16).ok())
            .filter(|value| *value != 0)
    })
}
