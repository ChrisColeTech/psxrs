//! A DPP16 instruction around its operation (`dpp.rs` has the rules): the operation runs on
//! the word read from the other lane, from an `Operand::Selected` slot only it uses, and its
//! result goes to the destination in the lanes that write.

use super::Translator;
use super::access::transient;
use super::registers::Slot;
use crate::constants::COMPARE_NOT_EQUAL;
use crate::constants::gfx10::{DPP_QUAD_LAST, FIELD_DPP};
use crate::model::{BinaryOp as Op, Domain, Dpp, Error, Instruction, Operand, ValueId, ValueType};

/// The slot of the word read from the other lane, and of the result before it is written.
const READ: u8 = 0;
const RESULT: u8 = 2;
/// Every row and bank writes.
const ALL_PARTS: u8 = 0xf;
const ROW_SHIFT: u32 = 4;
const BANK_SHIFT: u32 = 2;
const PART_MASK: u32 = 3;

impl Translator<'_> {
    pub(super) fn dpp(&mut self, instruction: &Instruction, dpp: Dpp) -> Result<(), Error> {
        let lanes = dpp.lanes;
        self.lanes_together(instruction, lanes.pattern <= DPP_QUAD_LAST)?;
        self.check_effect(instruction)?;
        let source = instruction.sources[0];
        self.check_word(instruction, source)?;
        let value = self.fetch(instruction, source)?;
        let held = self.program.value(value)?;
        if held.ty != ValueType::U32 || transient(&held.kind) {
            let reason = "the register read from the other lane holds no word";
            return Err(self.error(instruction, FIELD_DPP, reason));
        }
        let (target, inside) = self.dpp_target(lanes.pattern)?;
        let read = self.shuffle(value, target)?;
        let mut valid = inside;
        if !lanes.fetch_inactive {
            let on = self.lane_on_at(target)?;
            valid = Some(match valid {
                Some(inside) => self.and(inside, on)?,
                None => on,
            });
        }
        let read = match (valid, lanes.bound_zero) {
            (Some(valid), true) => {
                let zero = self.constant(0)?;
                self.select(valid, read, zero)?
            }
            _ => read,
        };
        let mut writes = if lanes.bound_zero { None } else { valid };
        if (lanes.row_mask, lanes.bank_mask) != (ALL_PARTS, ALL_PARTS) {
            let parts = self.dpp_parts(instruction, lanes.row_mask, lanes.bank_mask)?;
            writes = Some(match writes {
                Some(writes) => self.and(writes, parts)?,
                None => parts,
            });
        }
        self.dpp_operation(instruction, dpp, read, writes)
    }

    /// Whether this lane's row and bank (its place in the wave) are in the masks.
    fn dpp_parts(
        &mut self,
        instruction: &Instruction,
        rows: u8,
        banks: u8,
    ) -> Result<ValueId, Error> {
        let place = self.lane_place(instruction)?;
        let mut on = None;
        for (mask, shift) in [(rows, ROW_SHIFT), (banks, BANK_SHIFT)] {
            let part = self.with(Op::ShiftRightLogical, place, shift)?;
            let part = self.with(Op::And, part, PART_MASK)?;
            let mask = self.constant(u32::from(mask))?;
            let bit = self.binary(Op::ShiftRightLogical, mask, part)?;
            let bit = self.with(Op::And, bit, 1)?;
            let zero = self.constant(0)?;
            let set = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, bit, zero)?;
            on = Some(match on {
                Some(other) => self.and(other, set)?,
                None => set,
            });
        }
        on.ok_or_else(|| Error::InvalidIr("no DPP mask".into()))
    }

    /// Runs the operation on `read`; writes its result where `writes` holds (everywhere when
    /// `None`), and the destination's own word elsewhere.
    fn dpp_operation(
        &mut self,
        instruction: &Instruction,
        dpp: Dpp,
        read: ValueId,
        writes: Option<ValueId>,
    ) -> Result<(), Error> {
        // A carry is written by the operation itself, in every lane that is on.
        if writes.is_some() && instruction.sources[3] != Operand::None {
            let reason = "a carry out where some lanes don't write";
            return Err(self.error(instruction, FIELD_DPP, reason));
        }
        let mut operation = *instruction;
        operation.control = dpp.operation();
        self.registers.selected[usize::from(READ)] = Slot::Value(read);
        operation.sources[0] = Operand::Selected(READ);
        // The operation writes its whole result here; a multiply-add reads the old word.
        let old = self.registers.slot(instruction.destination).cloned();
        self.registers.selected[usize::from(RESULT)] = old.unwrap_or(Slot::Undefined);
        operation.destination = Operand::Selected(RESULT);
        let outcome = self.operation(&operation).and_then(|()| {
            let result = self.fetch(instruction, Operand::Selected(RESULT))?;
            let word = match writes {
                None => result,
                Some(writes) => {
                    let old = self.fetch(instruction, instruction.destination)?;
                    self.select(writes, result, old)?
                }
            };
            self.write(instruction, instruction.destination, word)
        });
        for index in [READ, RESULT] {
            self.forget(Operand::Selected(index));
        }
        outcome
    }
}
