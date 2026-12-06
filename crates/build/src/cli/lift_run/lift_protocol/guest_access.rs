//! Guest memory: for the import calls (`Context`), and outside one for the GPU and the vblank
//! thread (`os::GuestAccess`). It is read and written straight in the guest process once the
//! runner has answered `BASE` (the host address of guest address 0), without a message and
//! without the thread the runner starts for one. Only an image linked before that request
//! existed, which answers `ERROR`, is still asked over the pipe (`READ`, `WRITE`).
//!
//! An address outside the guest window, or memory there that is not committed or does not allow
//! the access, is an error that names the range.

use std::sync::OnceLock;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, Protections, RegistryError};

use super::channel::Channel;
use super::guest_call::decode;
use crate::constants::guest::WINDOW_SIZE;
use crate::services::platform::ProcessMemory;

/// The requests are not made on behalf of a guest thread.
pub(super) const NO_THREAD: u64 = 0;
/// Bytes per `WRITE` line: the runner reads lines of 16,384 characters.
const WRITE_CHUNK: usize = 4096;
const OUTSIDE: &str = "outside the guest's memory";

pub(super) struct Access {
    pub(super) channel: Channel,
    memory: ProcessMemory,
    base: OnceLock<Option<u64>>,
    pub(super) protections: Protections,
    /// Where nothing may be mapped (`closed`).
    pub(super) closed: std::ops::Range<u64>,
    /// Which pages the guest's write watch has reported written.
    pub(super) watch: write_watch::Tracker,
    /// The mirror of guest memory, when the run keeps it as shared sections (docs/12 F3).
    views: Option<track::View>,
    /// Waits for the GPU work queued so far; run before memory is unmapped or protected.
    pub(super) settle: OnceLock<Settle>,
}

pub(super) type Settle = Box<dyn Fn() -> Result<(), RegistryError> + Send + Sync>;

#[path = "guest_track.rs"]
pub(super) mod track;
#[path = "write_watch.rs"]
mod write_watch;
use track::{Tracking, allowed, attach};

impl Access {
    /// Access to `child`'s guest memory, with nothing to be mapped in `closed`, tracked by
    /// `track` when the run made one (`tracking`).
    pub(super) fn open(
        channel: Channel,
        child: &std::process::Child,
        closed: std::ops::Range<u64>,
        track: Option<Tracking>,
    ) -> Result<Self, String> {
        let (watch, views) = match track {
            Some(block) => {
                let (push, views) = attach(block, child)?;
                (write_watch::Tracker::with_push(push), views)
            }
            None => (write_watch::Tracker::default(), None),
        };
        Ok(Self {
            closed,
            channel,
            memory: ProcessMemory::open(child)?,
            base: OnceLock::new(),
            protections: Protections::default(),
            watch,
            views,
            settle: OnceLock::new(),
        })
    }

    /// The mirror, once the image keeps guest memory as shared sections.
    fn mirror(&self) -> Option<&track::View> {
        let view = self.views.as_ref().filter(|view| view.active());
        if view.is_some() {
            track::announce();
        }
        view
    }

    fn transact(&self, kind: &'static str, command: &str) -> Result<String, RegistryError> {
        self.channel
            .transact(NO_THREAD, command)
            .map_err(|error| RegistryError::new("lift protocol", kind, error))
    }

    /// The guest's host base address, asked once; `None` when the image cannot say.
    fn base(&self) -> Option<u64> {
        *self.base.get_or_init(|| {
            let line = self.transact("base", "BASE").ok()?;
            u64::from_str_radix(line.strip_prefix("BASE ")?, 16).ok()
        })
    }
}

/// Refuses a range that is not wholly inside the guest window or the AMM window: past them is
/// the runner's own memory.
fn inside(kind: &'static str, address: u64, length: usize) -> Result<(), RegistryError> {
    let end = address.checked_add(length as u64);
    let amm = os::mapper::in_amm_window(address, length as u64);
    if amm || end.is_some_and(|end| end <= WINDOW_SIZE) {
        return Ok(());
    }
    Err(refused(kind, address, length, OUTSIDE))
}

fn refused(kind: &'static str, address: u64, length: usize, reason: &str) -> RegistryError {
    let detail = format!("{address:#x}+{length:#x}: {reason}");
    RegistryError::new("guest memory", kind, detail)
}

impl GuestAccess for Access {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        inside("read", address, bytes.len())?;
        if bytes.is_empty() {
            return Ok(());
        }
        if let Some(base) = self.base() {
            let length = bytes.len();
            let read = match self.mirror() {
                Some(view) => allowed(&self.protections, (address, length), Protections::READ)
                    .and_then(|()| view.read(address, bytes)),
                None => self.memory.read(base + address, bytes),
            };
            return read.map_err(|error| refused("read", address, length, &error));
        }
        let line = self.transact("read", &format!("READ {address:x} {:x}", bytes.len()))?;
        decode(&line, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        inside("write", address, bytes.len())?;
        if bytes.is_empty() {
            return Ok(());
        }
        if let Some(base) = self.base() {
            let write = || match self.mirror() {
                Some(view) => allowed(
                    &self.protections,
                    (address, bytes.len()),
                    Protections::WRITE,
                )
                .and_then(|()| view.write(address, bytes)),
                None => self.memory.write(base + address, bytes),
            };
            let pages = write_watch::pages_of(address, bytes.len() as u64);
            let written = match (self.watch.push(), pages) {
                (Some(push), Some(pages)) => push.disarmed(base, pages, write),
                _ => write(),
            };
            return written.map_err(|error| refused("write", address, bytes.len(), &error));
        }
        for (index, chunk) in bytes.chunks(WRITE_CHUNK).enumerate() {
            let at = address + (index * WRITE_CHUNK) as u64;
            let data: String = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
            let line = self.transact("write", &format!("WRITE {at:x} {:x} {data}", chunk.len()))?;
            if line != "OK" {
                return Err(RegistryError::new("lift protocol", "write", line));
            }
        }
        Ok(())
    }

    /// Asked only of an image that answers `BASE`; answered only with the write watch.
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        match self.base() {
            Some(base) => self
                .watch
                .watch(&self.memory, base, (address, length), since),
            None => Watched::unknown(),
        }
    }

    /// One report for each group of nearby looks (`write_watch_many.rs`).
    fn watch_many(&self, looks: &[write_watch::Look]) -> Vec<Watched> {
        match self.base() {
            Some(base) => self.watch.watch_many(&self.memory, base, looks),
            None => vec![Watched::unknown(); looks.len()],
        }
    }

    /// From the tracker's record of which report listed each page (`write_watch_since.rs`).
    fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        self.watch.written_since(address, length, since)
    }

    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        self.mirror()
            .map(|view| view as &dyn os::sections::GuestSections)
    }
}

#[cfg(test)]
#[path = "tests/guest_access.rs"]
pub(super) mod tests;
