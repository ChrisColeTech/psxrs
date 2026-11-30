#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};

pub(crate) struct QueryArgs {
    pub integers: Vec<u64>,
    pub memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for QueryArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        let memory = self.memory.lock().expect("query memory");
        let source = memory
            .get(start..start + output.len())
            .ok_or_else(|| RegistryError::new("test memory", "read", "outside fixture"))?;
        output.copy_from_slice(source);
        Ok(())
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        let mut memory = self.memory.lock().expect("query memory");
        let output = memory
            .get_mut(start..start + input.len())
            .ok_or_else(|| RegistryError::new("test memory", "write", "outside fixture"))?;
        output.copy_from_slice(input);
        Ok(())
    }

    /// Mappings land at the hint, or at 0x20_0000 without one.
    fn map_memory(
        &self,
        hint: u64,
        _size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        Ok(if hint == 0 { 0x20_0000 } else { hint })
    }

    /// The fixture memory (from 0x1000) is the only mapped range.
    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        let length = self.memory.lock().expect("query memory").len() as u64;
        Ok(address >= 0x1000 && address + size <= 0x1000 + length)
    }

    /// Queries run as guest thread 1.
    fn guest_call(&self, call: os::GuestCall) -> Result<os::GuestCallResult, RegistryError> {
        match call {
            os::GuestCall::Current => Ok(os::GuestCallResult {
                thread: 1,
                value: 0,
            }),
            _ => Err(RegistryError::new(
                "test guest call",
                "operation",
                "invalid",
            )),
        }
    }
}

pub(crate) fn fixture_registry() -> Registry {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    registry
}

pub(crate) fn fixture_memory(size: usize) -> Arc<Mutex<Vec<u8>>> {
    Arc::new(Mutex::new(vec![0; size]))
}

pub(crate) fn query(
    registry: &Registry,
    module: &str,
    nid: &str,
    integers: Vec<u64>,
    memory: &Arc<Mutex<Vec<u8>>>,
) -> u64 {
    let args = QueryArgs {
        integers,
        memory: Arc::clone(memory),
    };
    match registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        })
        .expect("query call")
    {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}
