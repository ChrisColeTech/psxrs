//! The D16 forms of `buffer_load_format_*` and `buffer_store_format_*`: one 16-bit value for
//! each channel, two to a register.
//!
//! **A load** converts each channel to 16 bits (`half_channel`) and packs pairs into a
//! register, the first channel low. A channel left over (the only one of `_x`, the third of
//! `_xyz`) is written to one half of its register, the low one, or the high one for `_hi_x`,
//! and the other half keeps what it held. **A store** takes channel `n` from the low half of
//! register `n / 2` (odd channels the high half; `_hi_x` the high half of the first), makes
//! the 32-bit value the format's store converts (`half_word`), and stores it as any store.
//!
//! Reference-matched, none measured by us: the packing and the kept half are rps5e's
//! (`ps5shader translate/memory.rs`, `bufferload`/`store` d16 paths) and AnyPS5's for an odd
//! last channel (`BufferInstructions.cpp`); LLVM's `D16PreservesUnusedBits` says a gfx10 chip
//! (no SRAMECC) keeps the unused half. They disagree on `_x`, which AnyPS5 writes whole: that
//! form is refused. The conversions are those of both references (`SpirvFormatConvert.cpp`
//! `EmitD16FormatComponent`, rps5e `convert.rs` `load_component_d16`), with the rounding they
//! share, to nearest, for the normalized and scaled numbers of up to 11 bits (where a 32-bit
//! quotient rounded once and then to 16 bits is the nearest 16-bit value: the dropped part of
//! the quotient is never near a tie). Wider ones, and a 32-bit float (both references round it
//! toward zero), are refused by name.

use crate::constants::HALF_BITS;
use crate::constants::gfx10::FIELD_BUFFER_SHAPE;
use crate::model::gfx10::{BufferFormat, NumberFormat};
use crate::model::{BinaryOp as Op, Error, Instruction, Operand, UnaryOp, ValueId};
use crate::translate::Translator;

const HALF_MASK: u32 = 0xffff;
/// The widest normalized or scaled component whose 16-bit value is the quotient rounded twice.
const EXACT_BITS: u32 = 11;
/// 1.0 as a 16-bit float.
const HALF_ONE: u32 = 0x3c00;

impl Translator<'_> {
    /// Component `component` of the element as the 16 bits a D16 load gives.
    pub(super) fn half_channel(
        &mut self,
        instruction: &Instruction,
        words: &[ValueId],
        format: BufferFormat,
        component: usize,
    ) -> Result<ValueId, Error> {
        let width = u32::from(format.widths[component]);
        let wide = |this: &Self, what: &str| {
            let reason = format!("a D16 load of a {what} component of {width} bits has no rule");
            Err(this.error(instruction, FIELD_BUFFER_SHAPE, reason))
        };
        match format.number {
            NumberFormat::Uint if width > HALF_BITS => {
                let value = self.component(words, format, component)?;
                self.with(Op::UnsignedMinimum, value, HALF_MASK)
            }
            NumberFormat::Sint if width > HALF_BITS => {
                let value = self.component(words, format, component)?;
                let most = i32::from(i16::MAX).cast_unsigned();
                let least = i32::from(i16::MIN).cast_unsigned();
                let low = self.with(Op::SignedMaximum, value, least)?;
                let held = self.with(Op::SignedMinimum, low, most)?;
                self.with(Op::And, held, HALF_MASK)
            }
            NumberFormat::Uint | NumberFormat::Sint => {
                let value = self.component(words, format, component)?;
                self.with(Op::And, value, HALF_MASK)
            }
            NumberFormat::Float if width == u32::BITS => wide(self, "float"),
            // A 16-bit float is its own bits; an 11- or 10-bit one has the exponent and the
            // top of the fraction of a 16-bit one, so its field moved up is the 16-bit
            // float (infinity and a NaN's fraction included: rps5e `small_float_rtz`).
            NumberFormat::Float => {
                let (first, _) = format.component(component).unwrap_or_default();
                let word = words[(first / u32::BITS) as usize];
                let field = self.field(word, first % u32::BITS, width, false)?;
                match HALF_BITS - width {
                    0 => Ok(field),
                    gap => self.with(Op::ShiftLeft, field, gap - 1),
                }
            }
            _ if width > EXACT_BITS => wide(self, "normalized or scaled"),
            _ => {
                let value = self.component(words, format, component)?;
                self.half_nearest(value, None)
            }
        }
    }

    /// A 16-bit value of a D16 store as the word the store's conversion takes: the integer
    /// extended, or the float it is.
    pub(super) fn half_word(
        &mut self,
        bits: ValueId,
        format: BufferFormat,
    ) -> Result<ValueId, Error> {
        match format.number {
            NumberFormat::Uint => Ok(bits),
            NumberFormat::Sint => {
                let raised = self.with(Op::ShiftLeft, bits, HALF_BITS)?;
                self.with(Op::ShiftRightArithmetic, raised, HALF_BITS)
            }
            _ => self.unary(UnaryOp::HalfToFloat, bits),
        }
    }

    /// Writes a D16 load's 16-bit channels from register `data`: pairs into a register, a
    /// channel left over into one half of its register (the high one when `high`), the other
    /// half as it was.
    pub(super) fn write_halves(
        &mut self,
        instruction: &Instruction,
        data: u8,
        values: &[ValueId],
        high: bool,
    ) -> Result<(), Error> {
        if values.len() == 1 && !high {
            let reason = "buffer_load_format_d16_x: the references disagree on what it leaves \
                          in the upper half (rps5e and LLVM keep it, AnyPS5 clears it)";
            return Err(self.error(instruction, FIELD_BUFFER_SHAPE, reason));
        }
        for (pair, values) in (0..).zip(values.chunks(2)) {
            let register = Operand::Vgpr(data.wrapping_add(pair));
            let word = match values {
                [low, upper] => {
                    let raised = self.with(Op::ShiftLeft, *upper, HALF_BITS)?;
                    self.binary(Op::Or, *low, raised)?
                }
                [only] => {
                    let old = self.read(instruction, register)?;
                    let (kept, moved) = match high {
                        true => (HALF_MASK, self.with(Op::ShiftLeft, *only, HALF_BITS)?),
                        false => (!HALF_MASK, *only),
                    };
                    let old = self.with(Op::And, old, kept)?;
                    self.binary(Op::Or, old, moved)?
                }
                _ => return Err(self.untranslated(instruction)),
            };
            self.write(instruction, register, word)?;
        }
        Ok(())
    }

    /// The words a D16 store converts, one for each channel: channel `n` is the low half of
    /// register `n / 2` for even `n`, the high half for odd `n` (`_hi_x`: the high half).
    pub(super) fn half_values(
        &mut self,
        instruction: &Instruction,
        data: u8,
        channels: u8,
        high: bool,
        format: BufferFormat,
    ) -> Result<Vec<ValueId>, Error> {
        let mut values = Vec::new();
        for channel in 0..channels {
            let register = Operand::Vgpr(data.wrapping_add(channel / 2));
            let word = self.read(instruction, register)?;
            let bits = match high || channel % 2 == 1 {
                true => self.with(Op::ShiftRightLogical, word, HALF_BITS)?,
                false => self.with(Op::And, word, HALF_MASK)?,
            };
            values.push(self.half_word(bits, format)?);
        }
        Ok(values)
    }

    /// What a D16 load's channel is where the V# selects 0 or 1.
    pub(super) fn half_constant(
        &mut self,
        one: bool,
        format: BufferFormat,
    ) -> Result<ValueId, Error> {
        let integer = format.number.is_integer();
        self.constant(match (one, integer) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => HALF_ONE,
        })
    }
}
