//! `v_permlane16_b32` and `v_permlanex16_b32` (ISA text; rps5e `translate/vector.rs`): lane
//! `l` of each row of 16 reads lane `select(l)` of its own row, or of the other row of its 32
//! lanes for the `x16` form. The selects are eight 4-bit fields in each of the two scalar
//! sources, lanes 0-7 from the first, 8-15 from the second. A source lane that is off is
//! read as it is with `fi`; otherwise the lane reads 0 with `bound_ctrl`, and keeps its
//! destination without it. The read stays inside 32 lanes (`translate/dpp.rs`, "On the
//! device").

use crate::constants::{BYTE_TO_DWORD_SHIFT, COMPARE_LESS, FIELD_REGISTER, WAVE32_LANES};
use crate::model::{BinaryOp as Op, Control, Domain, Error, Instruction, LaneFlags, ValueType};
use crate::translate::Translator;

const HALF_WAVE: u32 = WAVE32_LANES;
const ROW_LANES: u32 = 16;
const SELECTS_A_WORD: u32 = 8;
/// Four bits per select: the place shifted by two.
const SELECT_SHIFT: u32 = 2;
const SELECT_MASK: u32 = 0xf;

impl Translator<'_> {
    pub(super) fn permlane(
        &mut self,
        instruction: &Instruction,
        cross: bool,
        flags: LaneFlags,
    ) -> Result<(), Error> {
        self.lanes_together(instruction, false)?;
        self.check_effect(instruction)?;
        let source = instruction.sources[0];
        self.check_word(instruction, source)?;
        let value = self.fetch(instruction, source)?;
        if self.program.value(value)?.ty != ValueType::U32 {
            let reason = "the register read from the other lane holds no word";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        let low = self.read(instruction, instruction.sources[1])?;
        let high = self.read(instruction, instruction.sources[2])?;
        let here = self.subgroup_lane()?;
        let mut row = self.with(Op::And, here, !(ROW_LANES - 1))?;
        if cross {
            row = self.with(Op::Xor, row, ROW_LANES)?;
        }
        let place = self.with(Op::And, here, ROW_LANES - 1)?;
        let limit = self.constant(SELECTS_A_WORD)?;
        let first = self.compare_values(Domain::Unsigned, COMPARE_LESS, place, limit)?;
        let selects = self.select(first, low, high)?;
        let field = self.with(Op::And, place, SELECTS_A_WORD - 1)?;
        let shift = self.with(Op::ShiftLeft, field, SELECT_SHIFT)?;
        let picked = self.binary(Op::ShiftRightLogical, selects, shift)?;
        let picked = self.with(Op::And, picked, SELECT_MASK)?;
        let target = self.binary(Op::Or, row, picked)?;
        let mut word = self.shuffle(value, target)?;
        if !flags.fetch_inactive {
            let on = self.lane_on_at(target)?;
            let otherwise = match flags.bound_zero {
                true => self.constant(0)?,
                false => self.fetch(instruction, instruction.destination)?,
            };
            word = self.select(on, word, otherwise)?;
        }
        self.write(instruction, instruction.destination, word)
    }

    /// `ds_bpermute_b32` (rps5e `translate/memory.rs`): each lane reads the data register of
    /// lane `(address + offset) / 4` of its own 32 lanes, a wave of 64 being two such halves;
    /// 0 when that lane is off. No shared memory is touched.
    pub(super) fn backward_permute(&mut self, instruction: &Instruction) -> Result<(), Error> {
        self.lanes_together(instruction, false)?;
        self.check_effect(instruction)?;
        let Control::Immediate(offset) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let address = self.read(instruction, instruction.sources[0])?;
        let source = instruction.sources[1];
        self.check_word(instruction, source)?;
        let value = self.fetch(instruction, source)?;
        if self.program.value(value)?.ty != ValueType::U32 {
            let reason = "the register read from the other lane holds no word";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        let bytes = self.with(Op::Add, address, u32::from(offset))?;
        let index = self.with(Op::ShiftRightLogical, bytes, BYTE_TO_DWORD_SHIFT)?;
        let index = self.with(Op::And, index, HALF_WAVE - 1)?;
        let here = self.subgroup_lane()?;
        let base = self.with(Op::And, here, !(HALF_WAVE - 1))?;
        let target = self.binary(Op::Or, base, index)?;
        let word = self.shuffle(value, target)?;
        let on = self.lane_on_at(target)?;
        let zero = self.constant(0)?;
        let word = self.select(on, word, zero)?;
        self.write(instruction, instruction.destination, word)
    }
}
