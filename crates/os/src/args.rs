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
}

pub trait Callback: Send + Sync {
    fn call(&self, address: u64, args: &dyn Args) -> Result<Value, RegistryError>;
}

pub(crate) fn summary(args: &dyn Args) -> String {
    let integers = (0..6).filter_map(|index| {
        args.integer(index)
            .map(|value| format!("i{index}={value:#x}"))
    });
    let vectors =
        (0..8).filter_map(|index| args.xmm(index).map(|value| format!("x{index}={value:#x}")));
    let stack = (0..4).filter_map(|index| {
        args.stack(index)
            .map(|value| format!("s{index}={value:#x}"))
    });
    integers
        .chain(vectors)
        .chain(stack)
        .collect::<Vec<_>>()
        .join(",")
}
