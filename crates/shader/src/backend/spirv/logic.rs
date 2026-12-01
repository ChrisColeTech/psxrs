//! Lane bits: compares, boolean logic and selects.

use rspirv::dr::{InsertPoint, Instruction, Operand};
use rspirv::spirv::{Op, Word};

use super::{Emitter, backend_error};
use crate::constants::COMPARE_UNORDERED_BIT;
use crate::model::{Domain, Error, LogicOp, ValueId};

/// The float compare for each outcome mask (bit 0 less, bit 1 equal, bit 2 greater, bit 3
/// unordered). Masks 0, 7, 8 and 15 have no single instruction.
const FLOAT: [Option<Op>; 16] = [
    None,
    Some(Op::FOrdLessThan),
    Some(Op::FOrdEqual),
    Some(Op::FOrdLessThanEqual),
    Some(Op::FOrdGreaterThan),
    Some(Op::FOrdNotEqual),
    Some(Op::FOrdGreaterThanEqual),
    None,
    None,
    Some(Op::FUnordLessThan),
    Some(Op::FUnordEqual),
    Some(Op::FUnordLessThanEqual),
    Some(Op::FUnordGreaterThan),
    Some(Op::FUnordNotEqual),
    Some(Op::FUnordGreaterThanEqual),
    None,
];
const SIGNED: [Option<Op>; 8] = [
    None,
    Some(Op::SLessThan),
    Some(Op::IEqual),
    Some(Op::SLessThanEqual),
    Some(Op::SGreaterThan),
    Some(Op::INotEqual),
    Some(Op::SGreaterThanEqual),
    None,
];
const UNSIGNED: [Option<Op>; 8] = [
    None,
    Some(Op::ULessThan),
    Some(Op::IEqual),
    Some(Op::ULessThanEqual),
    Some(Op::UGreaterThan),
    Some(Op::INotEqual),
    Some(Op::UGreaterThanEqual),
    None,
];
const ORDERED: u8 = 0b0111;

impl Emitter<'_> {
    /// One instruction with id operands and a result of type `ty`.
    pub(super) fn instruction(
        &mut self,
        op: Op,
        ty: Word,
        operands: &[Word],
    ) -> Result<Word, Error> {
        let id = self.builder.id();
        let operands = operands.iter().map(|id| Operand::IdRef(*id)).collect();
        let instruction = Instruction::new(op, Some(ty), Some(id), operands);
        self.builder
            .insert_into_block(InsertPoint::End, instruction)
            .map_err(backend_error)?;
        Ok(id)
    }

    pub(super) fn flag(&mut self, value: bool) -> Word {
        let boolean = self.boolean();
        if value {
            self.builder.constant_true(boolean)
        } else {
            self.builder.constant_false(boolean)
        }
    }

    /// "Either operand is a NaN", or its negation.
    fn unordered(&mut self, left: Word, right: Word, negate: bool) -> Result<Word, Error> {
        let boolean = self.boolean();
        let left = self.instruction(Op::IsNan, boolean, &[left])?;
        let right = self.instruction(Op::IsNan, boolean, &[right])?;
        let either = self.instruction(Op::LogicalOr, boolean, &[left, right])?;
        if negate {
            self.instruction(Op::LogicalNot, boolean, &[either])
        } else {
            Ok(either)
        }
    }

    pub(super) fn compare(
        &mut self,
        domain: Domain,
        mask: u8,
        left: ValueId,
        right: ValueId,
    ) -> Result<Word, Error> {
        let boolean = self.boolean();
        let (table, operands): (&[Option<Op>], _) = match domain {
            Domain::Float => (&FLOAT, [self.float(left)?, self.float(right)?]),
            Domain::Unsigned => (&UNSIGNED, [self.id(left)?, self.id(right)?]),
            Domain::Signed => {
                let int = self.types.int;
                let (left, right) = (self.id(left)?, self.id(right)?);
                let left = self.instruction(Op::Bitcast, int, &[left])?;
                let right = self.instruction(Op::Bitcast, int, &[right])?;
                (&SIGNED, [left, right])
            }
        };
        match table.get(usize::from(mask)).copied().flatten() {
            Some(op) => self.instruction(op, boolean, &operands),
            None if mask == 0 => Ok(self.flag(false)),
            None if domain == Domain::Float && mask == ORDERED => {
                self.unordered(operands[0], operands[1], true)
            }
            None if domain == Domain::Float && mask == COMPARE_UNORDERED_BIT => {
                self.unordered(operands[0], operands[1], false)
            }
            // Every outcome the domain has is selected.
            None => Ok(self.flag(true)),
        }
    }

    pub(super) fn logic(
        &mut self,
        op: LogicOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<Word, Error> {
        let op = match op {
            LogicOp::And => Op::LogicalAnd,
            LogicOp::Or => Op::LogicalOr,
            LogicOp::Xor => Op::LogicalNotEqual,
        };
        let operands = [self.id(left)?, self.id(right)?];
        let boolean = self.boolean();
        self.instruction(op, boolean, &operands)
    }

    pub(super) fn logic_not(&mut self, value: ValueId) -> Result<Word, Error> {
        let (operand, boolean) = (self.id(value)?, self.boolean());
        self.instruction(Op::LogicalNot, boolean, &[operand])
    }

    /// Both arms are words or both are lane bits; the result has their type.
    pub(super) fn select(
        &mut self,
        ty: Word,
        condition: ValueId,
        if_true: ValueId,
        if_false: ValueId,
    ) -> Result<Word, Error> {
        let operands = [self.id(condition)?, self.id(if_true)?, self.id(if_false)?];
        self.instruction(Op::Select, ty, &operands)
    }
}
