//! The gfx7 binary64 operations (`v_*_f64`) as the lane path translates them on a device with
//! `shaderFloat64` (`ValueKind::Double`, docs/waves/FLWIN-STALL.md item 1). Every one is the
//! IEEE 754 round-to-nearest-even operation the wave model's software binary64 computes
//! (`wave/emit/binary64*.rs`, docs/waves/M7.md §18.2), so a program gives the same bits on
//! either path.

/// One binary64 operation; a 64-bit source or result is a VGPR pair, low word first.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DoubleOp {
    /// `v_add_f64`: a + b.
    Add,
    /// `v_mul_f64`: a * b.
    Multiply,
    /// `v_fma_f64`: a * b + c with one rounding.
    FusedMultiplyAdd,
    /// `v_rcp_f64`: 1 / a.
    Reciprocal,
    /// `v_cvt_f64_i32`: a signed word, exactly.
    FromSigned,
    /// `v_cvt_f64_u32`: an unsigned word, exactly.
    FromUnsigned,
    /// `v_cvt_f64_f32`: a float, exactly.
    FromFloat,
    /// `v_cvt_f32_f64`: to a float, rounded to nearest even; one word.
    ToFloat,
}

impl DoubleOp {
    /// How many source words the operation reads.
    pub fn words(self) -> usize {
        match self {
            Self::FusedMultiplyAdd => 6,
            Self::Add | Self::Multiply => 4,
            Self::Reciprocal | Self::ToFloat => 2,
            Self::FromSigned | Self::FromUnsigned | Self::FromFloat => 1,
        }
    }

    /// Whether the sources are binary64 pairs (the conversions from a word read one word).
    pub fn takes_pairs(self) -> bool {
        !matches!(
            self,
            Self::FromSigned | Self::FromUnsigned | Self::FromFloat
        )
    }

    /// Whether the result is a binary64 pair (`ToFloat` gives one float word).
    pub fn gives_pair(self) -> bool {
        self != Self::ToFloat
    }

    /// The result's bits as the host's own binary64 computes them, for checking a module: the
    /// low word, or the high one when `high`.
    pub fn evaluate(self, words: [u32; 6], high: bool) -> u32 {
        let pair =
            |at: usize| f64::from_bits(u64::from(words[at + 1]) << 32 | u64::from(words[at]));
        let value = match self {
            Self::Add => pair(0) + pair(2),
            Self::Multiply => pair(0) * pair(2),
            Self::FusedMultiplyAdd => pair(0).mul_add(pair(2), pair(4)),
            Self::Reciprocal => 1.0 / pair(0),
            Self::FromSigned => f64::from(words[0].cast_signed()),
            Self::FromUnsigned => f64::from(words[0]),
            Self::FromFloat => f64::from(f32::from_bits(words[0])),
            Self::ToFloat => return (pair(0) as f32).to_bits(),
        };
        let bits = value.to_bits();
        if high {
            (bits >> 32) as u32
        } else {
            bits as u32
        }
    }
}
