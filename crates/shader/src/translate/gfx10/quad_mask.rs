//! `s_wqm_b32` and `s_quadmask_b32`/`_b64`, from the ISA text: a quad is four lanes, bits
//! `4q` to `4q + 3`. `s_wqm` sets all four bits of a quad that has one; `s_quadmask` sets bit
//! `q` of the result for it (8 quads in 32 bits, 16 in 64, the rest of the result 0). SCC is
//! "the result is not zero".
//!
//! **On a word** (a register that holds no lane mask) both are integer operations, done here
//! bit for bit. **On a lane mask**, `s_wqm_b32` (a wave of 32, or a write of EXEC) is gfx7's
//! `s_wqm_b64` rule on the lane's bit (`doubts.rs`). `s_quadmask` of a lane mask is a word
//! of the whole wave's quads (`ValueKind::WaveQuads`): it is never emitted, so a program
//! translates only while nothing it computes uses it. GTA VI's pixel programs shift it into
//! a descriptor word they then load again.

use crate::constants::gfx10_opcodes::sop1;
use crate::constants::{COMPARE_NOT_EQUAL, FIELD_REGISTER};
use crate::model::{BinaryOp as Op, Domain, Error, Instruction, Operand, ValueId, ValueKind};
use crate::translate::Translator;

/// Bit 0 of every quad, and the masks that gather them into the low byte.
const QUAD_FIRST_BITS: u32 = 0x1111_1111;
const GATHER: [(u32, u32); 3] = [(3, 0x0303_0303), (6, 0x000f_000f), (12, 0x0000_00ff)];
const QUAD_ALL: u32 = 0xf;
const QUADS_IN_WORD: u32 = 8;

/// The next register of a 64-bit operand.
fn high(operand: Operand) -> Option<Operand> {
    match operand {
        Operand::Sgpr(number) => Some(Operand::Sgpr(number.checked_add(1)?)),
        Operand::VccLo => Some(Operand::VccHi),
        _ => None,
    }
}

impl Translator<'_> {
    /// Bit 0 of each quad of `word` set when a bit of the quad is.
    fn quads_any(&mut self, word: ValueId) -> Result<ValueId, Error> {
        let mut any = word;
        for shift in 1..4 {
            let moved = self.with(Op::ShiftRightLogical, word, shift)?;
            any = self.binary(Op::Or, any, moved)?;
        }
        self.with(Op::And, any, QUAD_FIRST_BITS)
    }

    /// `s_quadmask` of one word: the eight quads' bits in the low byte.
    fn quad_bits(&mut self, word: ValueId) -> Result<ValueId, Error> {
        let mut gathered = self.quads_any(word)?;
        for (shift, keep) in GATHER {
            let moved = self.with(Op::ShiftRightLogical, gathered, shift)?;
            let both = self.binary(Op::Or, gathered, moved)?;
            gathered = self.with(Op::And, both, keep)?;
        }
        Ok(gathered)
    }

    /// `s_wqm_b32`.
    pub(super) fn whole_quads32(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if self.on_masks(instruction, 1) {
            let value = self.mask(instruction, instruction.sources[0])?;
            self.whole_quads(value)?;
            self.write_mask(instruction, instruction.destination, value)?;
            return self.set_scc(instruction, value);
        }
        let word = self.read(instruction, instruction.sources[0])?;
        let any = self.quads_any(word)?;
        let value = self.with(Op::Multiply, any, QUAD_ALL)?;
        self.write(instruction, instruction.destination, value)?;
        self.set_nonzero(instruction, value)
    }

    /// `s_quadmask_b32` and `s_quadmask_b64`.
    pub(super) fn quad_mask(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let (source, destination) = (instruction.sources[0], instruction.destination);
        let wide = number == sop1::S_QUADMASK_B64;
        let refuse =
            |this: &Self, reason: &str| Err(this.error(instruction, FIELD_REGISTER, reason));
        if destination == Operand::ExecLo {
            return refuse(self, "s_quadmask into EXEC has no rule");
        }
        let value = if source == Operand::ExecLo || self.holds_mask(source) {
            let mask = self.mask(instruction, source)?;
            self.word(ValueKind::WaveQuads { mask })?
        } else {
            let low = self.read(instruction, source)?;
            let mut value = self.quad_bits(low)?;
            if wide {
                let Some(next) = high(source) else {
                    return refuse(self, "the source's second register has no rule");
                };
                let upper = self.read(instruction, next)?;
                let upper = self.quad_bits(upper)?;
                let upper = self.with(Op::ShiftLeft, upper, QUADS_IN_WORD)?;
                value = self.binary(Op::Or, value, upper)?;
            }
            value
        };
        self.write(instruction, destination, value)?;
        if wide {
            let Some(next) = high(destination) else {
                return refuse(self, "the destination's second register has no rule");
            };
            let zero = self.constant(0)?;
            self.write(instruction, next, zero)?;
        }
        let zero = self.constant(0)?;
        let any = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, value, zero)?;
        self.set_scc(instruction, any)
    }
}
