/// A gfx10 VOP3P instruction's selects and negations, one bit per source in each field
/// (`translate/gfx10/packed.rs`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Packed {
    /// The half the low result reads; for a mixed source, the half it reads.
    pub op_sel: u8,
    /// The half the high result reads; for a mixed source, whether it is a 16-bit float.
    pub op_sel_hi: u8,
    pub neg_lo: u8,
    /// The high half's negation; for a mixed source, its absolute value.
    pub neg_hi: u8,
    pub clamp: bool,
}

/// A gfx10 16-bit float operation outside SDWA (`translate/gfx10/half_ops.rs`): the VOP3
/// modifiers, one bit per source, and `halves` (`op_sel`): bits 0 to 2 read a source's high
/// half, bit 3 writes the destination's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Half {
    pub absolute: u8,
    pub negate: u8,
    pub clamp: bool,
    pub output: u8,
    pub halves: u8,
}

impl Packed {
    pub fn bit(field: u8, index: usize) -> bool {
        field >> index & 1 != 0
    }
}
