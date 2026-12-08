mod protections;

pub use protections::Protections;

use crate::RegistryError;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Integer(u64),
    Float(f64),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReturnValue {
    pub integer: u64,
    pub vector: u128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuestThreadContext {
    pub entry: u64,
    pub argument: u64,
    pub stack_size: u64,
    pub detached: bool,
    pub priority: i32,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GuestCall {
    Current,
    Spawn(GuestThreadContext),
    Join {
        thread: u64,
    },
    Detach {
        thread: u64,
    },
    Exit {
        value: u64,
    },
    Invoke {
        entry: u64,
        argument: u64,
    },
    /// A guest function called with four integer arguments (a library calling back into the
    /// title: its allocators, its file reader, its event handler); the result is what it
    /// returns.
    Function {
        entry: u64,
        arguments: [u64; 4],
    },
    /// The guest function every guest thread calls, on itself, as it finishes
    /// (`_sceKernelSetThreadDtors`).
    ThreadExitHook {
        entry: u64,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GuestCallResult {
    pub thread: u64,
    pub value: u64,
}

impl ReturnValue {
    pub fn write(&mut self, value: Value) {
        match value {
            Value::Integer(value) => self.integer = value,
            Value::Float(value) => self.vector = value.to_bits() as u128,
        }
    }
}

pub trait Args {
    fn integer(&self, index: usize) -> Option<u64>;
    fn xmm(&self, index: usize) -> Option<u128>;
    fn stack(&self, index: usize) -> Option<u64>;

    fn trace_xmm(&self, index: usize) -> Option<u128> {
        self.xmm(index)
    }

    fn read_memory(&self, _address: u64, _bytes: &mut [u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "read",
            "backend does not expose memory",
        ))
    }

    fn write_memory(&self, _address: u64, _bytes: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "write",
            "backend does not expose memory",
        ))
    }

    fn map_memory(
        &self,
        _hint: u64,
        _size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "map",
            "backend does not expose mappings",
        ))
    }

    /// Address space without memory: at a hint (0 over a committed page if `check`), or anywhere.
    fn reserve_memory(&self, _: u64, _: u64, _: u64, _check: bool) -> Result<u64, RegistryError> {
        Err(RegistryError::new("guest memory", "reserve", "not offered"))
    }

    /// Takes `[address, address + size)` out of the guest's mapped memory.
    fn unmap_memory(&self, _address: u64, _size: u64) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "unmap",
            "backend does not expose unmapping",
        ))
    }

    /// Gives every mapped page of `[address, address + size)` the access a guest `protection`
    /// means (`Protections::access`) and records it. Pages that are not mapped are skipped.
    fn protect_memory(&self, _: u64, _: u64, _protection: u32) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "protect",
            "backend does not expose protection",
        ))
    }

    /// The protection a query reports for `address` (`Protections::reported`).
    fn memory_protection(&self, _address: u64) -> Result<Option<u32>, RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "protection",
            "backend does not expose protection",
        ))
    }

    /// The recorded range that holds `address` (`Protections::region`), or `None`.
    fn memory_region(&self, _address: u64) -> Result<Option<(u64, u64, u32)>, RegistryError> {
        Ok(None)
    }

    /// Whether every page of `[address, address + size)` is mapped (committed) guest memory.
    fn is_mapped(&self, _address: u64, _size: u64) -> Result<bool, RegistryError> {
        Err(RegistryError::new(
            "guest memory",
            "query",
            "backend does not expose mapping queries",
        ))
    }

    fn thread_pointer(&self) -> Option<u64> {
        None
    }

    fn guest_call(&self, _call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        Err(RegistryError::new(
            "guest call",
            "lifecycle",
            "backend does not expose guest calls",
        ))
    }

    fn describe_integer(&self, _index: usize, value: u64) -> String {
        format!("{value:#x}")
    }
}

pub trait Callback: Send + Sync {
    fn call(&self, address: u64, args: &dyn Args) -> Result<Value, RegistryError>;
}

pub(crate) fn summary(args: &dyn Args, argument_count: usize) -> String {
    let integers = (0..argument_count.min(6)).filter_map(|index| {
        args.integer(index)
            .map(|value| format!("i{index}={}", args.describe_integer(index, value)))
    });
    let vectors = (0..8).filter_map(|index| {
        args.trace_xmm(index)
            .map(|value| format!("x{index}={value:#x}"))
    });
    let stack = (0..argument_count.saturating_sub(6).min(4)).filter_map(|index| {
        args.stack(index)
            .map(|value| format!("s{index}={value:#x}"))
    });
    integers
        .chain(vectors)
        .chain(stack)
        .collect::<Vec<_>>()
        .join(",")
}
