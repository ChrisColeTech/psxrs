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

    fn thread_pointer(&self) -> Option<u64> {
        None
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
