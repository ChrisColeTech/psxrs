//! The library's state and its calls into the title: every byte it owns beyond its own data
//! page comes from the title's `MemAllocator`, called through that object's vtable, as the
//! console's library does (AnyPS5 `libSceJson2/Export.cpp:218-245`).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use super::guest::word;
use super::layout::{
    OUT_OF_MEMORY, SLOT_ALLOCATE, SLOT_DEALLOCATE, SLOT_NOTIFY_ERROR, STATIC_EMPTY_STRING,
    STATIC_ZERO, STATICS_SIZE,
};
use crate::{Args, GuestCall, RegistryError};

const READ_WRITE: u32 = 3;

#[derive(Default)]
pub(super) struct State {
    /// The allocator and user data `Initializer::initialize` was given; none before it and
    /// after `terminate`.
    pub(super) allocator: Option<(u64, u64)>,
    /// A root `Value`'s null access callback and its context, by the `Value`'s address.
    pub(super) callbacks: HashMap<u64, (u64, u64)>,
    statics: u64,
}

#[derive(Default)]
pub(super) struct Library {
    state: Mutex<State>,
}

pub(super) fn failed(what: &str, detail: String) -> RegistryError {
    RegistryError::new("libSceJson2", what, detail)
}

impl Library {
    /// The state is whole under any panic: every change is one assignment. It is never held
    /// while the title's code runs.
    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// The library's data page, mapped at its first use.
    pub(super) fn statics(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.state();
        if state.statics == 0 {
            let page = args.map_memory(0, STATICS_SIZE, READ_WRITE, 0, u64::MAX, STATICS_SIZE)?;
            args.write_memory(page, &[0; 0x80])?;
            let empty = (page + STATIC_ZERO).to_le_bytes();
            args.write_memory(page + STATIC_EMPTY_STRING, &empty)?;
            state.statics = page;
        }
        Ok(state.statics)
    }

    /// `size` bytes from the title's allocator, or 0 when it has none to give (it is then
    /// told so through `notifyError`).
    pub(super) fn allocate(&self, args: &dyn Args, size: u64) -> Result<u64, RegistryError> {
        let (allocator, user) = self.allocator("allocate")?;
        let memory = call(args, allocator, SLOT_ALLOCATE, [allocator, size, user, 0])?;
        if memory == 0 {
            let arguments = [allocator, OUT_OF_MEMORY, size, user];
            call(args, allocator, SLOT_NOTIFY_ERROR, arguments)?;
        }
        Ok(memory)
    }

    pub(super) fn release(&self, args: &dyn Args, memory: u64) -> Result<(), RegistryError> {
        let (allocator, user) = self.allocator("deallocate")?;
        call(
            args,
            allocator,
            SLOT_DEALLOCATE,
            [allocator, memory, user, 0],
        )
        .map(|_| ())
    }

    fn allocator(&self, what: &str) -> Result<(u64, u64), RegistryError> {
        let allocator = self.state().allocator;
        allocator.ok_or_else(|| failed(what, "the library is not initialized".to_owned()))
    }
}

/// Calls the virtual function in `slot` of the allocator's own vtable.
fn call(
    args: &dyn Args,
    allocator: u64,
    slot: u64,
    arguments: [u64; 4],
) -> Result<u64, RegistryError> {
    let table = word(args, allocator)?;
    let entry = word(args, table + slot * 8)?;
    if entry == 0 {
        let detail = format!("the allocator at {allocator:#x} has no function in slot {slot}");
        return Err(failed("MemAllocator", detail));
    }
    let result = args.guest_call(GuestCall::Function { entry, arguments })?;
    Ok(result.value)
}
