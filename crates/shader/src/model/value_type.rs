//! A value's number in a program's arena, and its type.

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ValueId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueType {
    /// A 32-bit register word; the consuming operation decides how the bits are read.
    U32,
    /// One lane's bit of a 64-lane mask (VCC, EXEC, a saved mask), or SCC.
    Bool,
    /// Four floats, the result of an image sample.
    Vector4,
    Buffer,
    Image,
    Sampler,
}
