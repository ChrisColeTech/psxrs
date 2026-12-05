use std::sync::Arc;

use os::RegistryError as Error;
use os::{Args, GuestAccess, GuestCall, GuestCallResult, RegistryError};

use super::channel::Channel;
use super::guest_access::Access;
use super::guest_call::{encode, parse_result};
use super::protect::{map, protect, query, reserve, unmap};

/// Calls a guest function on the thread whose import is being answered (`slot_workers`).
pub(super) trait Callbacks: Send + Sync {
    fn function(&self, entry: u64, arguments: [u64; 4]) -> Result<u64, RegistryError>;
}

pub(super) struct Context {
    callbacks: Option<Arc<dyn Callbacks>>,
    request: u64,
    thread: u64,
    index: usize,
    caller: u64,
    integers: [u64; 6],
    xmm: [u128; 8],
    stack: [u64; 4],
    thread_pointer: u64,
    channel: Channel,
    memory: Arc<Access>,
}

impl Context {
    pub(super) fn parse(line: &str, channel: Channel, memory: Arc<Access>) -> Result<Self, String> {
        let values: Vec<_> = line.split_ascii_whitespace().collect();
        if values.len() != 25 || values.first() != Some(&"REQ") || values.get(3) != Some(&"CALL") {
            return Err(format!("malformed lift import context: {line}"));
        }
        let mut integers = [0; 6];
        let mut xmm = [0; 8];
        let mut stack = [0; 4];
        for (output, value) in integers.iter_mut().zip(&values[6..12]) {
            *output = hex(value)?;
        }
        for (output, value) in xmm.iter_mut().zip(&values[12..20]) {
            *output = u128::from_str_radix(value, 16).map_err(|error| error.to_string())?;
        }
        for (output, value) in stack.iter_mut().zip(&values[20..24]) {
            *output = hex(value)?;
        }
        Ok(Self {
            callbacks: None,
            request: hex(values[1])?,
            thread: hex(values[2])?,
            index: values[4].parse().map_err(|error| format!("{error}"))?,
            caller: hex(values[5])?,
            integers,
            xmm,
            stack,
            thread_pointer: hex(values[24])?,
            channel,
            memory,
        })
    }

    /// A slot's call: its callbacks run on its own thread.
    #[cfg(windows)]
    pub(super) fn from_slot(
        call: &crate::services::platform::SlotRequest,
        (channel, memory): (Channel, &Arc<Access>),
        callbacks: Arc<dyn Callbacks>,
    ) -> Self {
        Self {
            callbacks: Some(callbacks),
            request: call.request,
            thread: call.thread,
            index: call.index as usize,
            caller: call.caller,
            integers: call.integers,
            xmm: call.xmm,
            stack: call.stack,
            thread_pointer: call.thread_pointer,
            channel,
            memory: Arc::clone(memory),
        }
    }

    pub(super) fn request(&self) -> u64 {
        self.request
    }

    pub(super) fn thread(&self) -> u64 {
        self.thread
    }

    pub(super) fn index(&self) -> usize {
        self.index
    }

    pub(super) fn caller(&self) -> u64 {
        self.caller
    }
}

impl Args for Context {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.xmm.get(index).copied()
    }

    fn trace_xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.memory.read(address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        protection: u32,
        _flags: u64,
        _physical: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        let caller = (&self.channel, self.thread);
        map(caller, &self.memory, (hint, size, alignment), protection)
    }

    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), RegistryError> {
        let caller = (&self.channel, self.thread);
        protect(caller, &self.memory, (start, size), bits)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        self.memory.protections.reported(address)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        unmap((&self.channel, self.thread), &self.memory, (address, size))
    }

    fn reserve_memory(&self, hint: u64, size: u64, align: u64, check: bool) -> Result<u64, Error> {
        reserve(
            (&self.channel, self.thread),
            &self.memory,
            (hint, size, align),
            check,
        )
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        query((&self.channel, self.thread), (address, size))
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(self.thread_pointer)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        if matches!(call, GuestCall::Current) {
            return Ok(GuestCallResult {
                thread: self.thread,
                value: 0,
            });
        }
        super::closed::check_call(&self.memory.closed, &call)?;
        if let (GuestCall::Function { entry, arguments }, Some(link)) = (&call, &self.callbacks) {
            let value = link.function(*entry, *arguments)?;
            return Ok(GuestCallResult { thread: 0, value });
        }
        let command = encode(call);
        let line = self
            .channel
            .transact(self.thread, &command)
            .map_err(|error| protocol_error("guest call", error))?;
        parse_result(&line)
    }
}

fn hex(value: &str) -> Result<u64, String> {
    u64::from_str_radix(value, 16).map_err(|error| error.to_string())
}

fn protocol_error(import: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("lift protocol", import, detail)
}
