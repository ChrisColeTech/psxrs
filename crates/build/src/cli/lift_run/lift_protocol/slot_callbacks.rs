//! A library's call back into the title (`GuestCall::Function`), made as the console makes it:
//! on the thread whose import asked for it, so the function sees that thread's registers,
//! stack, fs and thread-local data. The thread is waiting in its slot, so the host hands it the
//! function there (`Slots::call`), serves the imports the function makes through the same slot
//! while it runs, and takes its result from the thread's `words::RESULT` post.

use std::sync::Arc;
use std::time::Duration;

use os::RegistryError;

use super::super::context::Callbacks;
use super::{Shared, handle};
use crate::constants::slots as words;
use crate::services::platform::Slots;

#[derive(Clone)]
pub(super) struct SlotCallbacks {
    slots: Arc<Slots>,
    shared: Arc<Shared>,
    slot: usize,
}

impl SlotCallbacks {
    pub(super) fn new(slots: &Arc<Slots>, shared: &Arc<Shared>, slot: usize) -> Self {
        Self {
            slots: Arc::clone(slots),
            shared: Arc::clone(shared),
            slot,
        }
    }
}

impl Callbacks for SlotCallbacks {
    fn function(&self, entry: u64, arguments: [u64; 4]) -> Result<u64, RegistryError> {
        let failed = |detail: &str| {
            let detail = format!("the guest function {entry:#x} {detail}");
            RegistryError::new("lift protocol", "guest function", detail)
        };
        let spin = Duration::from_micros(words::SPIN_MICROS);
        self.slots.call(self.slot, entry, arguments);
        let link: Arc<dyn Callbacks> = Arc::new(self.clone());
        loop {
            let Some(request) = self.slots.next_request(self.slot, spin) else {
                return Err(failed("ended with the run"));
            };
            if request.index != words::RESULT {
                // An import the function makes, through its thread's slot.
                handle(&self.slots, &self.shared, self.slot, &request, &link);
                continue;
            }
            return match request.integers[1] {
                0 => Ok(request.integers[0]),
                _ => Err(failed("halted")),
            };
        }
    }
}
