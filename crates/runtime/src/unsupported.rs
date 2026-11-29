#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum UnsupportedClass {
    Simd = 1,
    X87 = 2,
    Syscall = 3,
    Exception = 4,
    Instruction = 5,
    IndirectTarget = 6,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsupportedRecord {
    pub address: u64,
    pub class: UnsupportedClass,
    pub name: String,
}

impl UnsupportedRecord {
    pub fn new(address: u64, class: UnsupportedClass, name: impl Into<String>) -> Self {
        Self {
            address,
            class,
            name: name.into(),
        }
    }
}
