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

/// `v_interp_p1ll_f16`, `v_interp_p2_f16`: the attribute, its channel and which of its two
/// 16-bit floats, and (p2) which half of the destination the result goes to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HalfInterpolation {
    pub attribute: u8,
    pub channel: u8,
    pub high: bool,
    pub high_result: bool,
}

impl Packed {
    pub fn bit(field: u8, index: usize) -> bool {
        field >> index & 1 != 0
    }
}
