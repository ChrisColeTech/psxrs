//! Guest memory for the single-process run (single_process.rs): in-process reads and writes
//! through the image's guarded copies (a guest-window fault becomes a named error, never a host
//! crash), the guest mappings behind `Args`'s `map`/`protect`/…, and the window as
//! `os::GuestSections` so the device reads guest memory by address. There is no second process,
//! so no mirror; the write watch is page protection in this process (`track.rs`).

#[path = "access/gfx.rs"]
mod gfx;
#[path = "access/mapping.rs"]
mod mapping;
#[path = "access/sections.rs"]
mod sections;
#[path = "access/track.rs"]
pub(super) mod track;
#[path = "access/track_clean.rs"]
mod track_clean;
#[path = "access/track_pages.rs"]
mod track_pages;
#[path = "access/track_setup.rs"]
pub(super) mod track_setup;

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, OnceLock};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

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
    /// The write watch, unless the run has none (`PSXRS_LIFT_TRACK=off`).
    pub(super) track: Option<Arc<track::Tracker>>,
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

    /// The write watch by page protection (`track.rs`); without it, a look doesn't know.
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        match &self.track {
            Some(track) => track.watch(address, length, since),
            None => Watched::unknown(),
        }
    }

    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        match &self.track {
            Some(track) => track.watch_many(looks),
            None => vec![Watched::unknown(); looks.len()],
        }
    }

    fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        self.track.as_ref()?.written_since(address, length, since)
    }

    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        Some(self)
    }
}
