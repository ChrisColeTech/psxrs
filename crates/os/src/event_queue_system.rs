//! Events on a kernel event queue that another family raises: VideoOut's flip and vblank events
//! and the GPU's end-of-pipe event. The queue itself is `startup_event_queues.rs`; these are the
//! records it keeps beside its user events and the three things a family does with them: add,
//! delete and trigger. A display trigger with a hint (the event id in its low byte, the flip
//! argument from bit 16) counts into the event's data (time in bits 0-11, a count saturating at
//! 15 in bits 12-15, the flip argument above); one without a hint (a vblank) only marks the
//! event. Any other filter's trigger stores its data and counts in `fflags`.
//! reference-matched: shadPS4Plus `kernel/equeue.h:60-115` (`SceKernelEvent`, the display data
//! and hint layouts, `Trigger`, `TriggerDisplay`), `equeue.cpp:142-161` (trigger by ident and
//! filter), `equeue.h:29-45` (filter numbers: VideoOut -13; the GPU's GraphicsCore is -14).

use crate::startup_event_queues::{BAD_HANDLE, Queues};
use crate::{RegistryError, services::platform};

pub(crate) const FILTER_VIDEO_OUT: i16 = -13;
const FLAG_ADD: u16 = 0x1;
const COUNT_LIMIT: u64 = 0xf;

pub(crate) struct SystemEvent {
    pub(crate) ident: u64,
    pub(crate) filter: i16,
    pub(crate) fflags: u32,
    pub(crate) data: u64,
    pub(crate) udata: u64,
    pub(crate) triggered: bool,
}

impl SystemEvent {
    /// The 32-byte `SceKernelEvent` the guest receives.
    pub(crate) fn bytes(&self) -> [u8; 32] {
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&self.ident.to_le_bytes());
        bytes[8..10].copy_from_slice(&self.filter.to_le_bytes());
        bytes[10..12].copy_from_slice(&FLAG_ADD.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.fflags.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.data.to_le_bytes());
        bytes[24..].copy_from_slice(&self.udata.to_le_bytes());
        bytes
    }
}

/// Adds (or replaces) the event `ident`/`filter` on queue `handle`; the kernel's EBADF code when
/// the queue does not exist.
pub(crate) fn add(
    queues: &Queues,
    handle: u64,
    ident: u64,
    filter: i16,
    udata: u64,
) -> Result<u64, RegistryError> {
    let Some(queue) = queues.find(handle)? else {
        return Ok(BAD_HANDLE);
    };
    let mut pending = queue.lock()?;
    pending
        .system
        .retain(|event| event.ident != ident || event.filter != filter);
    pending.system.push(SystemEvent {
        ident,
        filter,
        fflags: 0,
        data: 0,
        udata,
        triggered: false,
    });
    Ok(0)
}

/// Sets the data of an event that carries its own ident as data from the moment it is added
/// (the GPU's events).
pub(crate) fn set_data(
    queues: &Queues,
    handle: u64,
    ident: u64,
    filter: i16,
) -> Result<(), RegistryError> {
    if let Some(queue) = queues.find(handle)? {
        for event in queue.lock()?.system.iter_mut() {
            if event.ident == ident && event.filter == filter {
                event.data = ident;
            }
        }
    }
    Ok(())
}

/// Removes the event; false when the queue or the event does not exist.
pub(crate) fn remove(
    queues: &Queues,
    handle: u64,
    ident: u64,
    filter: i16,
) -> Result<bool, RegistryError> {
    let Some(queue) = queues.find(handle)? else {
        return Ok(false);
    };
    let mut pending = queue.lock()?;
    let before = pending.system.len();
    pending
        .system
        .retain(|event| event.ident != ident || event.filter != filter);
    Ok(pending.system.len() != before)
}

/// Triggers the event on queue `handle` and wakes its waiters; a queue that was deleted, or
/// one without the event, is left alone (false).
pub(crate) fn trigger(
    queues: &Queues,
    handle: u64,
    ident: u64,
    filter: i16,
    hint: u64,
) -> Result<bool, RegistryError> {
    let Some(queue) = queues.find(handle)? else {
        return Ok(false);
    };
    let mut pending = queue.lock()?;
    let mut found = false;
    for event in pending
        .system
        .iter_mut()
        .filter(|event| event.ident == ident && event.filter == filter)
    {
        found = true;
        event.triggered = true;
        if filter != FILTER_VIDEO_OUT {
            event.fflags = event.fflags.wrapping_add(1);
            event.data = hint;
        } else if hint != 0 && hint & 0xff == event.ident && event.ident != 0xfe {
            let count = ((event.data >> 12) & COUNT_LIMIT).saturating_add(1);
            event.data = (platform::read_tsc() & 0xfff)
                | (count.min(COUNT_LIMIT) << 12)
                | (hint & 0xffff_ffff_ffff_0000);
        }
    }
    drop(pending);
    queue.wake.notify_all();
    Ok(found)
}
