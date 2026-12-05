/// What an operand names. A register wider than one dword names its first one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Register {
    Sgpr(u8),
    Vgpr(u8),
    VccLo,
    VccHi,
    M0,
    Null,
    ExecLo,
    ExecHi,
    /// The scalar condition as a source: 0 or 1.
    Scc,
    /// An inline integer, -16 to 64.
    Integer(i8),
    /// An inline float, as its 32 bits; for a 16-bit source, the 16-bit float in the low half.
    Float(u32),
    /// The dword after the instruction.
    Literal(u32),
}

/// One operand with its width and the source modifiers that apply to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Operand {
    pub register: Register,
    pub dwords: u8,
    /// Applied before `negate`.
    pub absolute: bool,
    pub negate: bool,
}

impl Operand {
    pub fn new(register: Register, dwords: u8) -> Self {
        Self {
            register,
            dwords,
            absolute: false,
            negate: false,
        }
    }
}
