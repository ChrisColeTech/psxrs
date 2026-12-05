//! libSceNet's own errno: `sceNetErrnoLoc` answers a per-thread `int` in guest memory, and
//! every failing libSceNet call stores its BSD errno there before returning
//! `SCE_NET_ERROR_*` (the base plus that errno). reference-matched: rps5e `ps5hle/net.rs`
//! (`net_errno_address`, `set_net_error`: a per-thread guest slot, written on each failure).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::{Answer, Fail};
use crate::guest_objects::GuestObjects;
use crate::{Args, RegistryError, Value};

/// `SCE_NET_ERROR_*` is this base plus the BSD errno.
pub(crate) const BASE: u64 = 0x8041_0100;

#[derive(Clone, Default)]
pub(crate) struct Slots {
    objects: Arc<GuestObjects>,
    by_thread: Arc<Mutex<BTreeMap<u64, u64>>>,
}

impl Slots {
    /// The calling thread's slot, made (zeroed) at its first use.
    pub(crate) fn address(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let thread = args.thread_pointer().ok_or_else(|| {
            RegistryError::new("sceNetErrnoLoc", "thread", "thread pointer not initialized")
        })?;
        let mut slots = self
            .by_thread
            .lock()
            .map_err(|_| RegistryError::new("sceNetErrnoLoc", "slots", "lock poisoned"))?;
        if let Some(&address) = slots.get(&thread) {
            return Ok(address);
        }
        let address = self.objects.allocate(args, "sceNetErrnoLoc")?;
        slots.insert(thread, address);
        Ok(address)
    }

    /// The libSceNet form of an answer: the value, or the error code with the thread's errno
    /// stored.
    pub(crate) fn answer(&self, args: &dyn Args, answer: Answer) -> Result<Value, RegistryError> {
        match answer {
            Ok(value) => Ok(Value::Integer(value)),
            Err(Fail::Errno(errno)) => {
                let address = self.address(args)?;
                args.write_memory(address, &(errno as u32).to_le_bytes())?;
                Ok(Value::Integer(BASE + errno))
            }
            Err(Fail::Stop(error)) => Err(error),
        }
    }
}
