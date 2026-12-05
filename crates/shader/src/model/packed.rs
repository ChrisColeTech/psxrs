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

impl Packed {
    pub fn bit(field: u8, index: usize) -> bool {
        field >> index & 1 != 0
    }
}
