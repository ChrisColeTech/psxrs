//! The put-off writes, shared by the executor's runs and the thread that lands each one when
//! its batch is done on the device (`executor/lander.rs`, docs/waves/FPS2-FL.md step 2). One
//! lock orders them: a write lands once, in the packets' order, whichever thread lands it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use os::GuestAccess;

use super::super::DeviceWrites;
use super::{Entry, memory};
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::Done;

#[derive(Default)]
pub(in crate::services::executor) struct Shared {
    entries: Mutex<VecDeque<Entry>>,
    /// Whether any write is put off, for a look that takes no lock.
    pending: AtomicBool,
    /// The next write's serial: they count up in the packets' order.
    serials: AtomicU64,
    /// A write was put off, or the landing thread is to stop.
    changed: Condvar,
    stopped: AtomicBool,
    /// The device work in flight a landing waits for, as the last run had it.
    device: Mutex<Option<Arc<dyn DeviceWrites>>>,
    /// A lander failure cannot be lost to a later successful retry of an older label.
    release_fault: std::sync::OnceLock<String>,
}

fn poisoned() -> Error {
    Error::Driver(words::DEFERRED.into())
}

impl Shared {
    pub(super) fn check_release(&self) -> Result<(), Error> {
        match self.release_fault.get() {
            Some(error) => Err(Error::Driver(error.clone())),
            None => Ok(()),
        }
    }

    /// Snapshot only. A landing may own the queue; never wait for it for diagnostics.
    pub(super) fn snapshot(&self, address: u64, bytes: u64) -> &'static str {
        let Ok(entries) = self.entries.try_lock() else {
            return "busy";
        };
        if entries.is_empty() {
            return "empty";
        }
        let hits = entries.iter().any(|e| {
            e.length != 0
                && bytes != 0
                && e.address < address.saturating_add(bytes)
                && address < e.address.saturating_add(e.length)
        });
        if hits { "overlap" } else { "apart" }
    }

    pub fn entries(&self) -> Result<MutexGuard<'_, VecDeque<Entry>>, Error> {
        self.entries.lock().map_err(|_| poisoned())
    }

    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }

    /// After `entries` changed, with its lock still held.
    pub fn changed(&self, entries: &VecDeque<Entry>) {
        self.pending.store(!entries.is_empty(), Ordering::Release);
    }

    /// Puts a write off, after those put off before it; answers its serial.
    pub fn push(&self, mut entry: Entry) -> Result<u64, Error> {
        let mut entries = self.entries()?;
        entry.serial = self.serials.fetch_add(1, Ordering::Relaxed);
        let serial = entry.serial;
        entries.push_back(entry);
        self.pending.store(true, Ordering::Release);
        drop(entries);
        self.changed.notify_all();
        Ok(serial)
    }

    pub fn waiting_for(&self, device: Option<Arc<dyn DeviceWrites>>) {
        if let Ok(mut held) = self.device.lock() {
            *held = device;
        }
    }

    /// A landing thread is to serve from here on.
    pub fn start(&self) {
        self.stopped.store(false, Ordering::Release);
    }

    /// The landing thread is to end; it does within one look at a proof.
    pub fn stop(&self) {
        let held = self.entries.lock();
        self.stopped.store(true, Ordering::Release);
        drop(held);
        self.changed.notify_all();
    }

    /// For the landing thread: the oldest put-off write's serial and proof, waited for until
    /// there is one. None once the thread is to end.
    pub fn oldest(&self) -> Option<(u64, Done)> {
        let mut entries = self.entries.lock().ok()?;
        loop {
            if self.stopped.load(Ordering::Acquire) {
                return None;
            }
            let front = entries.front();
            if let Some(found) = front.and_then(|it| Some((it.serial, it.done.clone()?))) {
                return Some(found);
            }
            entries = self.changed.wait(entries).ok()?;
        }
    }

    /// Whether the landing thread should go on looking at `serial`'s proof: it is still the
    /// oldest put-off write, and the thread is not to end.
    pub fn still_oldest(&self, serial: u64) -> bool {
        let Ok(entries) = self.entries.lock() else {
            return false;
        };
        let oldest = entries.front().is_some_and(|it| it.serial == serial);
        oldest && !self.stopped.load(Ordering::Acquire)
    }

    /// Lands the write `serial` if it is still the oldest and its batch is done: `Some` with
    /// whether it raises an interrupt, `None` when a run landed it first or it is not done.
    pub fn land_oldest(
        &self,
        serial: u64,
        memory: &dyn GuestAccess,
    ) -> Result<Option<bool>, Error> {
        let mut entries = self.entries()?;
        let Some(entry) = entries.front().filter(|it| it.serial == serial) else {
            return Ok(None);
        };
        if let Some(done) = &entry.done {
            if !done.is_done() {
                return Ok(None);
            }
            // Done, or failed: the wait returns at once, and says which.
            done.wait().inspect_err(|error| {
                self.release_fault.get_or_init(|| error.to_string());
            })?;
        }
        let device = self.device.lock().map_err(|_| poisoned())?.clone();
        let interrupt = land(entry, memory, device.as_ref()).inspect_err(|error| {
            self.release_fault.get_or_init(|| error.to_string());
        })?;
        entries.pop_front();
        self.changed(&entries);
        Ok(Some(interrupt))
    }
}

/// Writes one put-off write to `memory`; answers whether it raises an interrupt. One with a
/// proof has waited for it: its batch and the dispatches sent before it have ended
/// (`Ordered::push`), so of the device work still in flight, sent after it, the write waits
/// only for what uses its own bytes, as any host write does. One with no proof comes after
/// every dispatch before it: all those in flight end first.
pub(super) fn land(
    entry: &Entry,
    memory: &dyn GuestAccess,
    device: Option<&Arc<dyn DeviceWrites>>,
) -> Result<bool, Error> {
    // One the device's queue wrote too holds the same words already: the work in flight
    // that reads them sees no change, so nothing is waited for.
    let (address, length) = match entry.done {
        Some(_) if entry.queued => (0, 0),
        Some(_) => (entry.address, entry.length),
        None => (0, u64::MAX),
    };
    if let Some(device) = device.filter(|_| length != 0) {
        crate::services::platform::because("label landing");
        device.before_host(address, length, true)?;
    }
    memory::end_of_pipe(&entry.body, memory).map_err(|reason| Error::command(0, reason))
}
