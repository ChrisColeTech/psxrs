use std::sync::Arc;

use os::{Args, GuestAccess, GuestCall, GuestCallResult, RegistryError};

use super::channel::Channel;
use super::guest_access::Access;
use super::guest_call::{encode, parse_result};
use super::protect::protect;

pub(super) struct Context {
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
        let request = hex(values[1])?;
        let thread = hex(values[2])?;
        let index = values[4]
            .parse::<usize>()
            .map_err(|error| error.to_string())?;
        let caller = hex(values[5])?;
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
        let thread_pointer = hex(values[24])?;
        Ok(Self {
            request,
            thread,
            index,
            caller,
            integers,
            xmm,
            stack,
            thread_pointer,
            channel,
            memory,
        })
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
        super::closed::check(&self.memory.closed, hint, size)?;
        let line = self
            .channel
            .transact(
                self.thread,
                &format!("MAP {hint:x} {size:x} {protection:x} {alignment:x}"),
            )
            .map_err(|error| protocol_error("map", error))?;
        let mapped = line
            .strip_prefix("MAPPED ")
            .ok_or_else(|| protocol_error("map", line.clone()))
            .and_then(|value| hex(value).map_err(|error| protocol_error("map", error)))?;
        let given = if mapped == 0 { 0 } else { size };
        self.memory.protections.set(mapped, given, protection)?;
        Ok(mapped)
    }

    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), RegistryError> {
        let caller = (&self.channel, self.thread);
        protect(caller, &self.memory.protections, (start, size), bits)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        self.memory.protections.reported(address)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        let line = self
            .channel
            .transact(self.thread, &format!("UNMAP {address:x} {size:x}"))
            .map_err(|error| protocol_error("unmap", error))?;
        if line != "OK" {
            return Err(protocol_error("unmap", line));
        }
        self.memory.protections.forget(address, size)
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        let line = self
            .channel
            .transact(self.thread, &format!("QUERY {address:x} {size:x}"))
            .map_err(|error| protocol_error("query", error))?;
        match line.as_str() {
            "MAPPED 1" => Ok(true),
            "MAPPED 0" => Ok(false),
            _ => Err(protocol_error("query", line)),
        }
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

pub(super) fn decode(value: &str, output: &mut [u8]) -> Result<(), RegistryError> {
    if value.len() != output.len() * 2 {
        return Err(protocol_error("read", "wrong byte count"));
    }
    for (index, byte) in output.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|error| protocol_error("read", error.to_string()))?;
    }
    Ok(())
}

fn protocol_error(import: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("lift protocol", import, detail)
}
