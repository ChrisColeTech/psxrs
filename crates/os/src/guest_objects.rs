//! Kernel objects whose handle the guest dereferences live in guest memory. A `ScePthreadMutex` is
//! a pointer to the kernel's `pthread_mutex`, and PS4 libc writes into it (its `_malloc_init` sets
//! `PMUTEX_FLAG_PRIVATE` in `m_flags` at +0x20 of the malloc mutex). A host address there is
//! outside the lift backend's guest memory and, on the identity-mapped native backend, a write
//! into the host heap, so each object is a zeroed slot from guest pages this arena maps; the HLE
//! keeps its own state keyed by the slot address. Slots are reused after destroy.

use std::sync::Mutex;

use crate::{Args, RegistryError};

/// Bytes per object: FreeBSD libthr's `pthread_mutex` (a 0x20-byte `umutex`, `m_flags`, owner,
/// counts, queue links) fits with room to spare. reference-matched: shadPS4Plus
/// `src/core/libraries/kernel/threads/pthread.h:27-58` (the field order the guest relies on).
pub(crate) const OBJECT_SIZE: u64 = 0x80;
const CHUNK: u64 = 0x1_0000;
const PAGE: u64 = 0x4000;
const READ_WRITE: u32 = 3;

#[derive(Default)]
struct Arena {
    next: u64,
    end: u64,
    free: Vec<u64>,
}

#[derive(Default)]
pub(crate) struct GuestObjects {
    arena: Mutex<Arena>,
}

impl GuestObjects {
    /// A zeroed object slot in guest memory.
    pub(crate) fn allocate(&self, args: &dyn Args, name: &str) -> Result<u64, RegistryError> {
        let mut arena = self
            .arena
            .lock()
            .map_err(|_| RegistryError::new("guest objects", name, "lock poisoned"))?;
        let address = if let Some(address) = arena.free.pop() {
            address
        } else {
            if arena.next == arena.end {
                let chunk = args.map_memory(0, CHUNK, READ_WRITE, 0, u64::MAX, PAGE)?;
                arena.next = chunk;
                arena.end = chunk + CHUNK;
            }
            let address = arena.next;
            arena.next += OBJECT_SIZE;
            address
        };
        args.write_memory(address, &[0; OBJECT_SIZE as usize])?;
        Ok(address)
    }

    /// Returns a destroyed object's slot for reuse.
    pub(crate) fn release(&self, address: u64, name: &str) -> Result<(), RegistryError> {
        self.arena
            .lock()
            .map_err(|_| RegistryError::new("guest objects", name, "lock poisoned"))?
            .free
            .push(address);
        Ok(())
    }
}
