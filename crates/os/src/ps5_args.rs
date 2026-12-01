//! Arguments of a PS5 form presented as the arguments of the PS4 call that does the same work:
//! the integer arguments are replaced, everything else (guest memory, mappings, the calling
//! thread) is the caller's.

use crate::{Args, GuestCall, GuestCallResult, RegistryError};

pub(crate) struct Rearranged<'a> {
    pub(crate) caller: &'a dyn Args,
    pub(crate) integers: [u64; 6],
}

impl Args for Rearranged<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.caller.xmm(index)
    }

    /// The rearranged call takes all its arguments in registers.
    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.caller.read_memory(address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.caller.write_memory(address, bytes)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        flags: u64,
        physical: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        self.caller
            .map_memory(hint, size, protection, flags, physical, alignment)
    }

    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), RegistryError> {
        self.caller.protect_memory(start, size, bits)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        self.caller.memory_protection(address)
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        self.caller.is_mapped(address, size)
    }

    fn thread_pointer(&self) -> Option<u64> {
        self.caller.thread_pointer()
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        self.caller.guest_call(call)
    }
}
