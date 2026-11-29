//! Backend-neutral HLE argument and return-value boundary.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Integer(u64),
    Float(f64),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NativeReturn {
    pub rax: u64,
    pub xmm0: u128,
}

impl NativeReturn {
    pub fn write(&mut self, value: Value) {
        match value {
            Value::Integer(value) => self.rax = value,
            Value::Float(value) => self.xmm0 = value.to_bits() as u128,
        }
    }
}

pub trait Args {
    fn integer(&self, index: usize) -> Option<u64>;
    fn xmm(&self, index: usize) -> Option<u128>;
    fn stack(&self, index: usize) -> Option<u64>;
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NativeArgs {
    integers: Vec<u64>,
    xmm: Vec<u128>,
    stack: Vec<u64>,
}

impl NativeArgs {
    pub fn new(integers: Vec<u64>, xmm: Vec<u128>, stack: Vec<u64>) -> Self {
        Self {
            integers,
            xmm,
            stack,
        }
    }
}

impl Args for NativeArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.xmm.get(index).copied()
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SysvCallFrame<'a> {
    pub registers: [u64; 6],
    pub xmm: [u128; 8],
    pub stack: &'a [u64],
}

impl Args for SysvCallFrame<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.registers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.xmm.get(index).copied()
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }
}
