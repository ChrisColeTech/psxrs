//! `Ordered` as guest memory (`deferred.rs`): every read, write and look first lands the
//! put-off writes that reach its range and waits for the device work in flight that may write
//! it (`before`), then goes to the memory underneath.

use os::{GuestAccess, RegistryError, watch};

use super::{Ordered, Ranges};

impl GuestAccess for Ordered<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len() as u64, false)?;
        self.memory.read(address, bytes)
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len() as u64, true)?;
        self.memory.write(address, bytes)
    }
    fn watch(&self, address: u64, length: u64, since: Option<watch::Stamp>) -> watch::Watched {
        match self.before(address, length, false) {
            Ok(()) => self.memory.watch(address, length, since),
            Err(_) => watch::Watched::unknown(),
        }
    }

    /// A range this memory refuses can't say: it is read whole, and refused as before.
    fn written_since(&self, address: u64, length: u64, since: watch::Stamp) -> Option<Ranges> {
        let allowed = self.before(address, length, false).is_ok();
        allowed.then(|| self.memory.written_since(address, length, since))?
    }

    /// One report for the looks this memory allows (S7c-1); a refused one is unknown.
    fn watch_many(&self, looks: &[(u64, u64, Option<watch::Stamp>)]) -> Vec<watch::Watched> {
        let allowed = |&(address, length, _): &(u64, u64, Option<watch::Stamp>)| {
            self.before(address, length, false).is_ok()
        };
        crate::services::watch_many::forward(looks, allowed, |kept| self.memory.watch_many(kept))
    }

    /// As a look's: what reaches the range lands, and the device work that may write it ends,
    /// first; so an unchanged value also says nothing put off or in flight was to write it.
    fn armed_writes(&self, address: u64, length: u64) -> Option<watch::Armed> {
        self.before(address, length, false).ok()?;
        self.memory.armed_writes(address, length)
    }

    /// A read by address may reach any range: every deferred write lands first.
    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        self.through(None).ok()?;
        self.memory.sections()
    }

    /// As `sections`, landing only the put-off writes that reach the range.
    fn sections_for(&self, address: u64, length: u64) -> Option<&dyn os::sections::GuestSections> {
        self.landed(address, length).ok()?;
        self.memory.sections()
    }
    fn queue_pending(&self, at: u64, bytes: u64, queue: &mut dyn FnMut(u64, u32) -> bool) -> bool {
        self.queue_words((at, bytes), queue)
    }
}
