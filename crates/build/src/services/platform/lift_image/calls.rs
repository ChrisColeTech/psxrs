//! The image's guest operations as safe calls: guarded memory copies (a guest-window fault is the
//! faulting address, never a host crash), guest threads and calls, and guest mappings. Each is
//! one `lx_*` export of `lift::runner_macos_c`; its contract is in that C.

use super::LiftImage;

impl LiftImage {
    /// Copies guest memory at `address` into `bytes`; `Err` is the address that faulted.
    pub fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), u64> {
        let mut fault = 0u64;
        // SAFETY: `bytes` is writable for its length; `lx_host_mem_read` guards the copy.
        let done = unsafe { (self.read)(address, bytes.as_mut_ptr(), bytes.len(), &mut fault) };
        if done == 0 { Err(fault) } else { Ok(()) }
    }

    /// Copies `bytes` into guest memory at `address`; `Err` is the address that faulted.
    pub fn write(&self, address: u64, bytes: &[u8]) -> Result<(), u64> {
        let mut fault = 0u64;
        // SAFETY: `bytes` is readable for its length; `lx_host_mem_write` guards the copy.
        let done = unsafe { (self.write)(address, bytes.as_ptr(), bytes.len(), &mut fault) };
        if done == 0 { Err(fault) } else { Ok(()) }
    }

    /// Starts a guest thread at `entry` with `argument`; its id, or `None` with no free thread.
    pub fn spawn(&self, entry: u64, argument: u64, stack: u64, detached: bool) -> Option<u64> {
        let mut thread = 0u64;
        // SAFETY: no extra arguments (null); the image writes the id into `thread`.
        let done = unsafe {
            (self.spawn)(
                entry,
                argument,
                std::ptr::null(),
                stack,
                i32::from(detached),
                &mut thread,
            )
        };
        (done != 0).then_some(thread)
    }

    /// Waits for a joinable guest thread; its result, or `None` if it cannot be joined.
    pub fn join(&self, thread: u64) -> Option<u64> {
        let (mut value, mut halted) = (0u64, 0i32);
        // SAFETY: both out-pointers are locals the image writes before returning.
        let done = unsafe { (self.join)(thread, &mut value, &mut halted) };
        (done != 0).then_some(value)
    }

    /// Detaches a guest thread; false if it is not joinable.
    pub fn detach(&self, thread: u64) -> bool {
        // SAFETY: an id only; the image checks it.
        unsafe { (self.detach)(thread) != 0 }
    }

    /// The guest function every finishing guest thread runs.
    pub fn set_exit_hook(&self, entry: u64) {
        // SAFETY: an address only; the image stores it.
        unsafe { (self.set_exit_hook)(entry) }
    }

    /// Ends the calling guest thread; it returns only off a guest thread.
    pub fn exit_thread(&self) {
        // SAFETY: on a guest thread this ends the thread; elsewhere it does nothing.
        unsafe { (self.exit)() }
    }

    /// Runs the guest function at `entry` on the calling guest thread; `None` if it halted.
    pub fn call_function(&self, entry: u64, arguments: &[u64; 4]) -> Option<u64> {
        let mut value = 0u64;
        // SAFETY: four argument words and one out-word, alive for the call.
        let done = unsafe { (self.call_function)(entry, arguments.as_ptr(), &mut value) };
        (done != 0).then_some(value)
    }

    /// Maps and commits `size` bytes at `hint` (or the next free place); where, if anywhere.
    pub fn map(&self, hint: u64, size: u64, align: u64) -> Option<u64> {
        // SAFETY: plain values; the image checks the range.
        let placed = unsafe { (self.map)(hint, size, align) };
        (placed != 0).then_some(placed)
    }

    /// Reserves address space only; where, if anywhere.
    pub fn reserve(&self, hint: u64, size: u64, align: u64, check: bool) -> Option<u64> {
        // SAFETY: plain values; the image checks the range.
        let placed = unsafe { (self.reserve)(hint, size, align, i32::from(check)) };
        (placed != 0).then_some(placed)
    }

    /// Decommits a range; its pages come back zero.
    pub fn unmap(&self, address: u64, size: u64) -> bool {
        // SAFETY: plain values; the image checks the range.
        unsafe { (self.unmap)(address, size) != 0 }
    }

    /// Gives every committed page of a range `access` (1 read, 2 write).
    pub fn protect(&self, address: u64, size: u64, access: u32) -> bool {
        // SAFETY: plain values; the image checks the range.
        unsafe { (self.protect)(address, size, access) != 0 }
    }

    /// Whether every page of a range is committed.
    pub fn query(&self, address: u64, size: u64) -> bool {
        // SAFETY: plain values; the image checks the range.
        unsafe { (self.query)(address, size) != 0 }
    }
}
