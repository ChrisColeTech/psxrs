//! Calls to the two handlers of a title's allocator (`allocator.rs` has what they are given).
//! They are the title's code, which may call this library. So they are called with nothing
//! locked, and the information is in a slot that no other call is using.

use std::sync::{Arc, Mutex, MutexGuard};

use super::control::refuse;
use super::layout::{ALLOCATOR_BYTES, BUFFER_INFO_BYTES, BUFFER_SIZE, BUFFER_USER_DATA, u64_at};
use super::model::{Allocated, Engine};
use crate::{Args, GuestCall, RegistryError};

/// A guest page of slots for the handlers' information.
const PAGE: u64 = 0x4000;
const READ_WRITE: u32 = 3;

type Info = [u8; BUFFER_INFO_BYTES];

/// The graph, and the free slots of the pages mapped so far.
#[derive(Clone, Default)]
pub(super) struct Shared {
    pub engine: Arc<Mutex<Engine>>,
    slots: Arc<Mutex<Vec<u64>>>,
}

pub(super) fn lock<T>(shared: &Mutex<T>) -> Result<MutexGuard<'_, T>, RegistryError> {
    let poisoned = |_| RegistryError::new("libSceNgs2", "state", "lock poisoned");
    shared.lock().map_err(poisoned)
}

/// Calls a handler with the information in `slot`: its answer, and the information afterwards.
fn call_with(
    args: &dyn Args,
    entry: u64,
    slot: u64,
    info: &Info,
) -> Result<(u32, Info), RegistryError> {
    args.write_memory(slot, info)?;
    let arguments = [slot, 0, 0, 0];
    let answer = args.guest_call(GuestCall::Function { entry, arguments })?;
    let mut after = [0; BUFFER_INFO_BYTES];
    args.read_memory(slot, &mut after)?;
    Ok((answer.value as u32, after))
}

impl Shared {
    /// Calls one of the title's handlers in a slot of its own.
    pub fn call(
        &self,
        args: &dyn Args,
        entry: u64,
        info: &Info,
    ) -> Result<(u32, Info), RegistryError> {
        let free = lock(&self.slots)?.pop();
        let slot = match free {
            Some(slot) => slot,
            None => {
                let page = args.map_memory(0, PAGE, READ_WRITE, 0, u64::MAX, PAGE)?;
                let rest = (1..PAGE / BUFFER_INFO_BYTES as u64).rev();
                let rest = rest.map(|index| page + index * BUFFER_INFO_BYTES as u64);
                lock(&self.slots)?.extend(rest);
                page
            }
        };
        let answer = call_with(args, entry, slot, info);
        // Whether or not the call worked: nothing here decides that a failure ends the run.
        lock(&self.slots)?.push(slot);
        answer
    }

    /// `bytes` from the allocator at `allocator`: the buffer, and how to free it.
    pub fn allocate(
        &self,
        args: &dyn Args,
        allocator: u64,
        bytes: u64,
        name: &str,
    ) -> Result<(u64, Allocated), RegistryError> {
        let mut raw = [0; ALLOCATOR_BYTES];
        if allocator != 0 {
            args.read_memory(allocator, &mut raw)?;
        }
        let [allocate, free, user_data] = [0, 8, 16].map(|at| u64_at(&raw, at));
        if allocate == 0 || free == 0 {
            return Err(refuse(format!("{name}: an allocator without its handlers")));
        }
        let mut info = [0; BUFFER_INFO_BYTES];
        info[BUFFER_SIZE..BUFFER_SIZE + 8].copy_from_slice(&bytes.to_le_bytes());
        info[BUFFER_USER_DATA..].copy_from_slice(&user_data.to_le_bytes());
        match self.call(args, allocate, &info)? {
            (0, info) if u64_at(&info, 0) != 0 => Ok((u64_at(&info, 0), Allocated { info, free })),
            (0, _) => Err(refuse(format!("{name}: the allocator gave no buffer"))),
            (code, _) => Err(refuse(format!("{name}: the allocator answered {code:#x}"))),
        }
    }
}
