//! End-of-pipe writes put off until the draws before them are done, so the renderer needn't
//! wait for those draws at the packet (`docs/waves/BATCH.md`, "Flush rules").
//!
//! **Exactness.** A write is applied only after every draw before its packet is done, and the
//! writes are applied in packet order. Every access the stream makes to guest memory goes
//! through `Ordered`: one that touches a byte a queued write will change first waits for the
//! draws and applies the queue, so the stream reads and writes memory as if each write had
//! been made at its packet. The queue is applied whenever the executor's draws are finished
//! (a wait, an end-of-shader packet, the end of every command buffer), so the guest's CPU sees
//! a write later than its packet, before the submit returns, and never before its draws are
//! done.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use os::{GuestAccess, RegistryError, watch};

use super::DrawsDone;
use super::memory::store;
use crate::constants::opcodes::GPU_CORE_CLOCK_HZ;

/// What an end-of-pipe packet writes, taken when it is applied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Value {
    Word(u32),
    Double(u64),
    /// The clock in nanoseconds.
    Nanoseconds,
    /// Cycles of the GPU's core clock.
    Cycles,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Write {
    pub address: u64,
    pub value: Value,
}

impl Write {
    fn length(&self) -> u64 {
        match self.value {
            Value::Word(_) => 4,
            _ => 8,
        }
    }

    fn overlaps(&self, address: u64, length: u64) -> bool {
        address < self.address.saturating_add(self.length())
            && self.address < address.saturating_add(length)
    }

    fn apply(&self, memory: &dyn GuestAccess) -> Result<(), String> {
        let clock = |cycles: bool| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let nanoseconds = now.map_err(|error| error.to_string())?.as_nanos();
            let value = match cycles {
                false => nanoseconds,
                true => nanoseconds * GPU_CORE_CLOCK_HZ / 1_000_000_000,
            };
            Ok::<_, String>((value as u64).to_le_bytes())
        };
        match self.value {
            Value::Word(word) => store(memory, self.address, &word.to_le_bytes()),
            Value::Double(double) => store(memory, self.address, &double.to_le_bytes()),
            Value::Nanoseconds => store(memory, self.address, &clock(false)?),
            Value::Cycles => store(memory, self.address, &clock(true)?),
        }
    }
}

/// The writes put off, in packet order, and what waits for the draws before them.
#[derive(Default)]
pub(super) struct Deferred {
    queue: Mutex<Vec<Write>>,
    drawing: Mutex<Option<Arc<dyn DrawsDone>>>,
}

fn poisoned() -> String {
    "the deferred writes' lock is poisoned".to_owned()
}

impl Deferred {
    fn queue(&self) -> Result<MutexGuard<'_, Vec<Write>>, String> {
        self.queue.lock().map_err(|_| poisoned())
    }

    /// The renderer's, for the run that starts.
    pub fn draws_with(&self, drawing: Option<Arc<dyn DrawsDone>>) -> Result<(), String> {
        *self.drawing.lock().map_err(|_| poisoned())? = drawing;
        Ok(())
    }

    /// Queues a write whose draws were sent. When none is left running, it is made now.
    pub fn push(&self, write: Write, memory: &dyn GuestAccess) -> Result<(), String> {
        self.queue()?.push(write);
        let drawing = self.drawing.lock().map_err(|_| poisoned())?.clone();
        match drawing {
            Some(drawing) if !drawing.idle() => Ok(()),
            _ => self.settle(memory),
        }
    }

    /// Applies the queue, in order. **The draws before every queued write are done.**
    pub fn settle(&self, memory: &dyn GuestAccess) -> Result<(), String> {
        let queued = std::mem::take(&mut *self.queue()?);
        queued.iter().try_for_each(|write| write.apply(memory))
    }

    /// Drops the queue unmade: its draws can't be finished.
    pub fn forget(&self) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.clear();
        }
    }

    /// Before an access to `length` bytes at `address`: when a queued write changes one of
    /// them, waits for the draws and applies the queue.
    fn before(&self, address: u64, length: u64, memory: &dyn GuestAccess) -> Result<(), String> {
        let queue = self.queue()?;
        if !queue.iter().any(|write| write.overlaps(address, length)) {
            return Ok(());
        }
        drop(queue);
        let drawing = self.drawing.lock().map_err(|_| poisoned())?.clone();
        if let Some(drawing) = drawing {
            drawing.wait().map_err(|error| error.to_string())?;
        }
        self.settle(memory)
    }
}

/// Guest memory as the stream sees it: each access after the queued writes it touches.
pub(super) struct Ordered<'a> {
    pub memory: &'a dyn GuestAccess,
    pub deferred: Arc<Deferred>,
}

impl Ordered<'_> {
    fn before(&self, address: u64, length: usize) -> Result<(), RegistryError> {
        let length = length as u64;
        let ordered = self.deferred.before(address, length, self.memory);
        ordered.map_err(|detail| RegistryError::new("gpu", "deferred write", detail))
    }
}

impl GuestAccess for Ordered<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len())?;
        self.memory.read(address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len())?;
        self.memory.write(address, bytes)
    }

    fn watch(&self, address: u64, length: u64, since: Option<watch::Stamp>) -> watch::Watched {
        match self.before(address, length as usize) {
            Ok(()) => self.memory.watch(address, length, since),
            // A look that can't be ordered vouches for nothing.
            Err(_) => watch::Watched::unknown(),
        }
    }
}
