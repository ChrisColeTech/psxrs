//! Reading and writing operands: registers are Function variables, a constant is a word, and
//! a vector write is kept only in an active lane (`EXEC` masking).

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::constants::wave::SGPRS;
use crate::model::{Error, Generation, Instruction, Operand};

/// VGPRs past the highest one named, for a memory instruction's data run.
const VGPR_RUN: u32 = 16;
const VGPR_LIMIT: u32 = 256;

/// The VGPR variables a program needs.
pub(super) fn vgpr_count(instructions: &[Instruction]) -> u32 {
    let highest = instructions
        .iter()
        .flat_map(|it| std::iter::once(it.destination).chain(it.sources))
        .filter_map(|operand| match operand {
            Operand::Vgpr(number) => Some(u32::from(number)),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    (highest + VGPR_RUN).clamp(3, VGPR_LIMIT)
}

impl Emitter<'_> {
    /// A refusal naming the instruction being emitted.
    pub fn refusal(&self, reason: &str) -> Error {
        let (name, offset) = match self.instructions.get(self.at) {
            Some(found) => (self.facts.names[self.at].as_str(), found.offset),
            None => ("the program", 0),
        };
        let text = format!("{name} at byte 0x{offset:x}: {reason}");
        Error::decode(Generation::Gfx7, offset, "wave model", text)
    }

    pub fn instruction(&self) -> Instruction {
        self.instructions[self.at]
    }

    pub fn name(&self) -> &str {
        self.facts.names[self.at].as_str()
    }

    /// The variable behind a scalar register operand.
    pub fn scalar_variable(&self, operand: Operand) -> Result<Word, Error> {
        match operand {
            Operand::Sgpr(number) if u32::from(number) < SGPRS => {
                Ok(self.var.sgpr[usize::from(number)])
            }
            Operand::VccLo => Ok(self.var.vcc[0]),
            Operand::VccHi => Ok(self.var.vcc[1]),
            Operand::ExecLo => Ok(self.var.exec[0]),
            Operand::ExecHi => Ok(self.var.exec[1]),
            Operand::M0 => Ok(self.var.m0),
            other => Err(self.refusal(&format!("operand {other:?} is not a scalar register"))),
        }
    }

    /// The operand `count` words on from `operand` (the high half of a pair).
    pub fn next_operand(&self, operand: Operand, count: u8) -> Result<Operand, Error> {
        Ok(match operand {
            Operand::Sgpr(number) => match number.checked_add(count) {
                Some(106) => Operand::VccLo,
                Some(107) => Operand::VccHi,
                Some(126) => Operand::ExecLo,
                Some(127) => Operand::ExecHi,
                Some(number) => Operand::Sgpr(number),
                None => return Err(self.refusal("an SGPR run past the registers")),
            },
            Operand::Vgpr(number) => match number.checked_add(count) {
                Some(number) => Operand::Vgpr(number),
                None => return Err(self.refusal("a VGPR run past the registers")),
            },
            Operand::VccLo if count == 1 => Operand::VccHi,
            Operand::ExecLo if count == 1 => Operand::ExecHi,
            other if count == 0 => other,
            other => return Err(self.refusal(&format!("{other:?} has no next register"))),
        })
    }

    pub fn vgpr_variable(&self, number: u8) -> Result<Word, Error> {
        let found = self.var.vgpr.get(usize::from(number)).copied();
        found.ok_or_else(|| self.refusal(&format!("v{number} is past the VGPRs")))
    }

    /// An operand's word.
    pub fn read(&mut self, operand: Operand) -> Result<Word, Error> {
        match operand {
            Operand::Constant(value) => Ok(self.u(value)),
            Operand::Vgpr(number) => {
                let variable = self.vgpr_variable(number)?;
                self.load(variable)
            }
            Operand::Scc => self.load(self.var.scc),
            Operand::Vccz | Operand::Execz => {
                let pair = match operand {
                    Operand::Vccz => self.var.vcc,
                    _ => self.var.exec,
                };
                let (low, high) = (self.load(pair[0])?, self.load(pair[1])?);
                let either = self.uop(Op::BitwiseOr, low, high)?;
                let zero = self.u(0);
                let empty = self.test(Op::IEqual, either, zero)?;
                self.bit_of(empty)
            }
            other => {
                let variable = self.scalar_variable(other)?;
                self.load(variable)
            }
        }
    }

    /// A 64-bit operand's two words. An inline negative constant is sign-extended.
    pub fn read_pair(&mut self, operand: Operand) -> Result<(Word, Word), Error> {
        if let Operand::Constant(value) = operand {
            let high = if (value as i32) < 0 && (value as i32) >= -16 {
                u32::MAX
            } else {
                0
            };
            return Ok((self.u(value), self.u(high)));
        }
        let high = self.next_operand(operand, 1)?;
        Ok((self.read(operand)?, self.read(high)?))
    }

    /// Writes a scalar register (or a VGPR, unmasked).
    pub fn write(&mut self, operand: Operand, value: Word) -> Result<(), Error> {
        let variable = match operand {
            Operand::Vgpr(number) => self.vgpr_variable(number)?,
            other => self.scalar_variable(other)?,
        };
        self.store(variable, value)
    }

    pub fn write_pair(&mut self, operand: Operand, (low, high): (Word, Word)) -> Result<(), Error> {
        let next = self.next_operand(operand, 1)?;
        self.write(operand, low)?;
        self.write(next, high)
    }

    pub fn set_scc(&mut self, condition: Word) -> Result<(), Error> {
        let bit = self.bit_of(condition)?;
        self.store(self.var.scc, bit)
    }

    /// This lane's word of a 64-bit lane mask.
    pub fn own_word(&mut self, (low, high): (Word, Word)) -> Result<Word, Error> {
        self.op(Op::Select, self.ty.u32, &[self.lane.upper, high, low])
    }

    /// Whether this lane's bit of a lane mask is set.
    pub fn lane_bit(&mut self, mask: (Word, Word)) -> Result<Word, Error> {
        let word = self.own_word(mask)?;
        let set = self.uop(Op::BitwiseAnd, word, self.lane.bit)?;
        self.nonzero(set)
    }

    /// Whether this lane is active (`EXEC`).
    pub fn active(&mut self) -> Result<Word, Error> {
        if let Some(active) = self.active_now {
            return Ok(active);
        }
        let exec = (self.load(self.var.exec[0])?, self.load(self.var.exec[1])?);
        let active = self.lane_bit(exec)?;
        if self.depth == 0 {
            self.active_now = Some(active);
        }
        Ok(active)
    }

    /// Forgets the cached `active`: a new block that the last one need not dominate.
    pub fn forget_active(&mut self) {
        self.active_now = None;
    }

    /// Writes VGPR `operand` where `active` holds.
    pub fn write_lane(&mut self, operand: Operand, value: Word, active: Word) -> Result<(), Error> {
        let Operand::Vgpr(number) = operand else {
            return Err(self.refusal(&format!("{operand:?} is not a VGPR")));
        };
        let variable = self.vgpr_variable(number)?;
        let old = self.load(variable)?;
        let kept = self.select(active, value, old)?;
        self.store(variable, kept)
    }
}
