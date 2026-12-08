//! Guest memory for the single-process runner (single_process.rs): the in-process read/write
//! through the dylib's guarded `lx_guest_read`/`lx_guest_write` (a guest-window fault becomes a
//! named error, never a host crash), the guest mapping and thread operations as `Args`'s
//! `guest_call` and `map`/`protect`/…, and the window as `os::GuestSections` so the device reads
//! guest memory by address. There is no second process, so no mirror and no cross-process watch.

use std::sync::OnceLock;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, GuestCall, GuestCallResult, GuestMapper, RegistryError};

use super::GuestOps;

/// The write-watch has no macOS arm yet (docs/waves/M5b.md §4): a look says it does not know.
const OUTSIDE: &str = "outside the guest's memory";

pub(super) struct Access {
    pub(super) ops: GuestOps,
    pub(super) protections: os::Protections,
    /// Where nothing may be mapped (`closed`).
    pub(super) closed: std::ops::Range<u64>,
    /// Waits for the GPU work queued so far; run before memory is unmapped or protected.
    pub(super) settle: OnceLock<Settle>,
}

pub(super) type Settle = Box<dyn Fn() -> Result<(), RegistryError> + Send + Sync>;

/// The six integer registers, eight vector registers (two words each), four stack words, the
/// thread pointer and the thread's id, as `LxHost::host_import` handed them.
pub(super) struct ImportArgs<'a> {
    pub(super) integers: &'a [u64],
    pub(super) vectors: &'a [u64],
    pub(super) stack: &'a [u64],
    pub(super) fs_base: u64,
    pub(super) thread: u64,
    pub(super) access: &'a Access,
}

fn refused(kind: &'static str, address: u64, length: usize, reason: &str) -> RegistryError {
    RegistryError::new(
        "guest memory",
        kind,
        format!("{address:#x}+{length:#x}: {reason}"),
    )
}

fn inside(
    kind: &'static str,
    address: u64,
    length: usize,
    bound: u64,
) -> Result<(), RegistryError> {
    if address
        .checked_add(length as u64)
        .is_some_and(|end| end <= bound)
    {
        return Ok(());
    }
    Err(refused(kind, address, length, OUTSIDE))
}

impl GuestAccess for Access {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        inside("read", address, bytes.len(), self.ops.bound)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let mut fault = 0u64;
        // SAFETY: `bytes` is writable for its length; the dylib copy is guarded against a
        // guest-window fault so a bad page is a named error, not a crash.
        let ok = unsafe { (self.ops.read)(address, bytes.as_mut_ptr(), bytes.len(), &mut fault) };
        if ok == 0 {
            let reason = format!("{fault:#x} is not mapped or does not allow the access");
            return Err(refused("read", address, bytes.len(), &reason));
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        inside("write", address, bytes.len(), self.ops.bound)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let mut fault = 0u64;
        // SAFETY: `bytes` is readable for its length; as in `read`, a bad page is a named error.
        let ok = unsafe { (self.ops.write)(address, bytes.as_ptr(), bytes.len(), &mut fault) };
        if ok == 0 {
            let reason = format!("{fault:#x} is not mapped or does not allow the access");
            return Err(refused("write", address, bytes.len(), &reason));
        }
        Ok(())
    }

    fn watch(&self, _address: u64, _length: u64, _since: Option<Stamp>) -> Watched {
        Watched::unknown()
    }

    fn written_since(&self, _: u64, _: u64, _: Stamp) -> Option<Vec<(u64, u64)>> {
        None
    }

    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        Some(self)
    }
}

impl os::sections::GuestSections for Access {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<os::sections::GuestSection> {
        vec![os::sections::GuestSection {
            address: 0,
            size: self.ops.bound,
            offset: 0,
            serial: 0,
        }]
    }

    fn open(&self, section: &os::sections::GuestSection) -> Result<u64, String> {
        if section.address >= self.ops.bound {
            return Err(format!("no section at {:#x}", section.address));
        }
        Ok(self.ops.base as u64)
    }
}

impl GuestMapper for Access {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        let mapped = self.map_place(address, size)?;
        if mapped != address {
            return Err(RegistryError::new(
                "guest memory",
                "amm map",
                format!("{address:#x}+{size:#x} placed at {mapped:#x}"),
            ));
        }
        self.protections.set(address, size, protection)
    }

    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.unmapped((address, size))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.protected((address, size), protection)
    }
}

impl Access {
    /// A mapping without an address lands at the runner's next free place; `Args::map_memory`.
    fn map_place(&self, hint: u64, size: u64) -> Result<u64, RegistryError> {
        // SAFETY: `ops` came from the loaded image, which stays mapped; the ABI is `lx_guest_map`.
        let placed = unsafe { (self.ops.map)(hint, size, 0x4000) };
        if placed == 0 {
            return Err(RegistryError::new(
                "guest memory",
                "map",
                format!("{hint:#x}+{size:#x} could not be placed"),
            ));
        }
        Ok(placed)
    }

    /// `Args::map_memory` (hinted, with the guest's protection bits).
    pub(super) fn map(&self, hint: u64, size: u64, protection: u32) -> Result<u64, RegistryError> {
        super::refuse_closed(&self.closed, hint, size)?;
        // SAFETY: `ops` came from the loaded image, which stays mapped; the ABI is `lx_guest_map`.
        let placed = unsafe { (self.ops.map)(hint, size, 0x4000) };
        if placed == 0 {
            return Err(RegistryError::new(
                "guest memory",
                "map",
                format!("{hint:#x}+{size:#x} could not be placed"),
            ));
        }
        self.protections.set(placed, size, protection)?;
        Ok(placed)
    }

    /// `Args::reserve_memory`: address space only, nothing committed.
    pub(super) fn reserve(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        super::refuse_closed(&self.closed, hint, size)?;
        // SAFETY: `ops` came from the loaded image; the ABI is `lx_guest_reserve`.
        let placed = unsafe { (self.ops.reserve)(hint, size, align, check as i32) };
        if placed == 0 {
            return Err(RegistryError::new(
                "guest memory",
                "reserve",
                format!("{hint:#x}+{size:#x} could not be placed"),
            ));
        }
        Ok(placed)
    }

    pub(super) fn unmapped(&self, (address, size): (u64, u64)) -> Result<(), RegistryError> {
        self.settle()?;
        // SAFETY: `ops` came from the loaded image; the ABI is `lx_guest_unmap`.
        if unsafe { (self.ops.unmap)(address, size) } == 0 {
            return Err(RegistryError::new(
                "guest memory",
                "unmap",
                format!("{address:#x}+{size:#x} could not be unmapped"),
            ));
        }
        self.protections.forget(address, size)
    }

    pub(super) fn protected(
        &self,
        (address, size): (u64, u64),
        protection: u32,
    ) -> Result<(), RegistryError> {
        self.settle()?;
        let access =
            os::Protections::access(protection) & (os::Protections::READ | os::Protections::WRITE);
        // SAFETY: `ops` came from the loaded image; the ABI is `lx_guest_protect`.
        if unsafe { (self.ops.protect)(address, size, access) } == 0 {
            return Err(RegistryError::new(
                "guest memory",
                "protect",
                format!("{address:#x}+{size:#x} to {protection:#x} could not be protected"),
            ));
        }
        self.protections.set(address, size, protection)
    }

    fn settle(&self) -> Result<(), RegistryError> {
        self.settle.get().map_or(Ok(()), |settle| settle())
    }

    /// `Args::guest_call`, on the calling guest thread.
    pub(super) fn guest_call(
        &self,
        thread: u64,
        call: GuestCall,
    ) -> Result<GuestCallResult, RegistryError> {
        if matches!(call, GuestCall::Current) {
            return Ok(GuestCallResult { thread, value: 0 });
        }
        super::refuse_call(&self.closed, &call)?;
        let gate = &self.ops;
        match call {
            GuestCall::Current => unreachable!(),
            GuestCall::Spawn(context) => {
                let mut spawned = 0u64;
                // SAFETY: the runner admits the thread and writes its id into `spawned`.
                if unsafe {
                    (gate.spawn)(
                        context.entry,
                        context.argument,
                        std::ptr::null(),
                        context.stack_size,
                        context.detached as i32,
                        &mut spawned,
                    )
                } == 0
                {
                    return Err(RegistryError::new("guest call", "spawn", "no free thread"));
                }
                Ok(GuestCallResult {
                    thread: spawned,
                    value: 0,
                })
            }
            GuestCall::Join { thread } => {
                let (mut value, mut halted) = (0u64, 0i32);
                // SAFETY: a joined thread writes into the locals before returning.
                if unsafe { (gate.join)(thread, &mut value, &mut halted) } == 0 {
                    return Err(RegistryError::new(
                        "guest call",
                        "join",
                        format!("thread {thread}"),
                    ));
                }
                Ok(GuestCallResult { thread, value })
            }
            GuestCall::Detach { thread } => {
                // SAFETY: a detach marks the thread and frees its slot when it is done.
                if unsafe { (gate.detach)(thread) } == 0 {
                    return Err(RegistryError::new(
                        "guest call",
                        "detach",
                        format!("thread {thread}"),
                    ));
                }
                Ok(GuestCallResult { thread, value: 0 })
            }
            GuestCall::Exit { .. } => {
                // SAFETY: ends the calling thread; it does not return.
                unsafe { (gate.exit)() };
                Err(RegistryError::new(
                    "guest call",
                    "exit",
                    "the thread returned from its exit",
                ))
            }
            GuestCall::Invoke { entry, argument } => self.invoke(entry, argument),
            GuestCall::Function { entry, arguments } => {
                let mut value = 0u64;
                // SAFETY: the runner runs the guest function on this thread and writes `value`.
                if unsafe { (gate.call_function)(entry, arguments.as_ptr(), &mut value) } == 0 {
                    return Err(RegistryError::new(
                        "guest call",
                        "function",
                        format!("{entry:#x} halted"),
                    ));
                }
                Ok(GuestCallResult { thread: 0, value })
            }
            GuestCall::ThreadExitHook { entry } => {
                // SAFETY: records the hook for every finishing guest thread.
                unsafe { (gate.set_exit_hook)(entry) };
                Ok(GuestCallResult {
                    thread: 0,
                    value: 0,
                })
            }
        }
    }

    /// `scePthreadOnce`'s run-and-join: a fresh thread, waited for here.
    fn invoke(&self, entry: u64, argument: u64) -> Result<GuestCallResult, RegistryError> {
        let gate = &self.ops;
        let mut spawned = 0u64;
        // SAFETY: as `GuestCall::Spawn`.
        if unsafe { (gate.spawn)(entry, argument, std::ptr::null(), 1 << 20, 0, &mut spawned) } == 0
        {
            return Err(RegistryError::new("guest call", "invoke", "no free thread"));
        }
        let (mut value, mut halted) = (0u64, 0i32);
        // SAFETY: as `GuestCall::Join`.
        if unsafe { (gate.join)(spawned, &mut value, &mut halted) } == 0 {
            return Err(RegistryError::new(
                "guest call",
                "invoke",
                format!("thread {spawned}"),
            ));
        }
        Ok(GuestCallResult {
            thread: spawned,
            value,
        })
    }
}

impl<'a> os::Args for ImportArgs<'a> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        let lo = *self.vectors.get(2 * index)?;
        let hi = *self.vectors.get(2 * index + 1)?;
        Some((u128::from(hi) << 64) | u128::from(lo))
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        GuestAccess::read(self.access, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        GuestAccess::write(self.access, address, bytes)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        self.access.map(hint, size, protection)
    }

    fn reserve_memory(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        self.access.reserve(hint, size, align, check)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.access.unmapped((address, size))
    }

    fn protect_memory(
        &self,
        address: u64,
        size: u64,
        protection: u32,
    ) -> Result<(), RegistryError> {
        self.access.protected((address, size), protection)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        self.access.protections.reported(address)
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        // SAFETY: `ops` came from the loaded image, which stays mapped; the ABI is `lx_guest_query`.
        let mapped = unsafe { (self.access.ops.query)(address, size) } != 0;
        Ok(mapped)
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(self.fs_base)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        self.access.guest_call(self.thread, call)
    }
}
