//! `v_movreld_b32 d, s`: VGPR `d + M0` gets `s`, in the lanes that are on (RDNA ISA, "VGPR
//! indexing"; the write of the pair of `v_movrels_b32`, `relative.rs`).
//!
//! An index known when translating names its register. Otherwise every register from `d` to
//! the largest the index can reach (`index_limit`) is written as a choice: `s` where M0 names
//! it, what it held where not. A register nothing wrote holds 0 for that (as the read takes it:
//! a program can't rely on what an earlier wave left), and a register that holds anything but a
//! word is refused. An index that can't be bounded, or one past the register file, writes
//! nothing there (assumption: the console drops it; no measurement).

use super::super::COMPARE_EQUAL;
use crate::constants::{FIELD_OPERAND, VGPR_COUNT};
use crate::model::{BinaryOp, Domain, Error, Instruction, Operand, ValueId, ValueKind};
use crate::translate::Translator;
use crate::translate::registers::Slot;

/// How deep `index_limit` follows an index's operands.
const DEPTH: u32 = 12;

impl Translator<'_> {
    pub(in crate::translate) fn relative_move(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        match instruction.mnemonic().as_str() {
            "v_movreld_b32" => self.relative_write(instruction),
            _ => self.relative_read(instruction),
        }
    }

    fn relative_write(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Operand::Vgpr(base) = instruction.destination else {
            let reason = "a relative write to a scalar register has no rule";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let value = self.read(instruction, instruction.sources[0])?;
        let index = self.read(instruction, Operand::M0)?;
        if let ValueKind::Constant(distance) = self.program.value(index)?.kind {
            let register = u32::from(base).saturating_add(distance);
            return match u8::try_from(register) {
                Ok(register) => self.write(instruction, Operand::Vgpr(register), value),
                Err(_) => Ok(()),
            };
        }
        let Some(limit) = self.index_limit(index, DEPTH)? else {
            let kind = &self.program.value(index)?.kind;
            let reason =
                format!("a relative write at an index with no known largest value ({kind:?})");
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        };
        let last = usize::from(base)
            .saturating_add(limit as usize)
            .min(VGPR_COUNT - 1);
        let zero = self.constant(0)?;
        for register in usize::from(base)..=last {
            let Ok(number) = u8::try_from(register) else {
                break;
            };
            let old = match self.registers.vgpr.get(register) {
                Some(Slot::Undefined | Slot::Missing(_)) => zero,
                _ if self.holds_word(register)? => self.read(instruction, Operand::Vgpr(number))?,
                _ => {
                    let reason = "a relative write over a register that holds no word";
                    return Err(self.error(instruction, FIELD_OPERAND, reason));
                }
            };
            let distance = self.constant(u32::from(number - base))?;
            let named = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, index, distance)?;
            let written = self.select(named, value, old)?;
            self.write(instruction, Operand::Vgpr(number), written)?;
        }
        Ok(())
    }

    /// The value of a constant, or of a few operations of constants (a field's mask).
    fn exact(&self, id: ValueId, depth: u32) -> Result<Option<u32>, Error> {
        let Some(depth) = depth.checked_sub(1) else {
            return Ok(None);
        };
        Ok(match self.program.value(id)?.kind {
            ValueKind::Constant(value) => Some(value),
            ValueKind::Binary { op, left, right } => {
                let (a, b) = (self.exact(left, depth)?, self.exact(right, depth)?);
                a.zip(b).and_then(|(a, b)| match op {
                    BinaryOp::Subtract => Some(a.wrapping_sub(b)),
                    BinaryOp::Add => Some(a.wrapping_add(b)),
                    BinaryOp::ShiftLeft => Some(a.wrapping_shl(b)),
                    BinaryOp::ShiftRightLogical => Some(a.wrapping_shr(b)),
                    BinaryOp::Multiply => Some(a.wrapping_mul(b)),
                    BinaryOp::And => Some(a & b),
                    _ => None,
                })
            }
            _ => None,
        })
    }

    /// The largest value `id` can take, when it is made of constants, masks, shifts, sums and
    /// products of such: every thread's value is at most this.
    fn index_limit(&self, id: ValueId, depth: u32) -> Result<Option<u32>, Error> {
        let Some(depth) = depth.checked_sub(1) else {
            return Ok(None);
        };
        if let Some(exact) = self.exact(id, depth)? {
            return Ok(Some(exact));
        }
        let ValueKind::Binary { op, left, right } = self.program.value(id)?.kind else {
            return Ok(match self.program.value(id)?.kind {
                ValueKind::Constant(value) => Some(value),
                // Whichever arm the lane takes: the larger arm's limit holds for both.
                ValueKind::Select {
                    if_true, if_false, ..
                } => {
                    let arms = (
                        self.index_limit(if_true, depth)?,
                        self.index_limit(if_false, depth)?,
                    );
                    arms.0.zip(arms.1).map(|(a, b)| a.max(b))
                }
                _ => None,
            });
        };
        let (a, b) = (
            self.index_limit(left, depth)?,
            self.index_limit(right, depth)?,
        );
        let count = match self.program.value(right)?.kind {
            ValueKind::Constant(count) => Some(count & 31),
            _ => None,
        };
        Ok(match (op, a, b) {
            (BinaryOp::And, Some(a), Some(b)) => Some(a.min(b)),
            (BinaryOp::And, Some(a), None) | (BinaryOp::And, None, Some(a)) => Some(a),
            (BinaryOp::UnsignedMinimum, Some(a), Some(b)) => Some(a.min(b)),
            (BinaryOp::UnsignedMinimum, Some(a), None)
            | (BinaryOp::UnsignedMinimum, None, Some(a)) => Some(a),
            (BinaryOp::Multiply, Some(a), Some(b)) => a.checked_mul(b),
            (BinaryOp::Add, Some(a), Some(b)) => a.checked_add(b),
            (BinaryOp::ShiftRightLogical, a, _) => {
                count.map(|count| a.unwrap_or(u32::MAX) >> count)
            }
            (BinaryOp::ShiftLeft, Some(a), _) => count.and_then(|count| a.checked_mul(1 << count)),
            _ => None,
        })
    }
}
