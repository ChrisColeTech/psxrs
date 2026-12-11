//! What crosses lanes: `v_readfirstlane_b32` and `v_readlane_b32` (the owning lane writes the
//! exchange word, every invocation reads it back in the `Pull` segment), `v_writelane_b32`,
//! `v_mbcnt_lo/hi_u32_b32` (from the wave's mask word and the lane's place), the carries
//! (`v_add_i32` and its family), and the `Pull` segments themselves.
//!
//! `v_readfirstlane_b32` reads the lowest active lane, lane 0 when `EXEC` is 0 (Sea Islands
//! ISA, VOP1 `V_READFIRSTLANE_B32`).

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::compare::mask_operand;
use crate::constants::wave::EXCHANGE_VALUE as VALUE_SLOT;
use crate::model::{Error, Operand};

impl Emitter<'_> {
    /// The SGPR a VOP1/VOP3 lane read writes (decoded as a VGPR number).
    fn scalar_destination(&self) -> Operand {
        match self.instruction().destination {
            Operand::Vgpr(number) => mask_operand(u32::from(number)),
            other => other,
        }
    }

    pub(super) fn lane_read(&mut self) -> Result<(), Error> {
        let value = self.source(0)?;
        let which = match self.name() {
            "v_readlane_b32" => {
                let lane = self.source(1)?;
                let mask = self.u(63);
                self.uop(Op::BitwiseAnd, lane, mask)?
            }
            _ => self.first_active()?,
        };
        let owner = self.test(Op::IEqual, self.lane.lane, which)?;
        let pointer = self.exchange_word(VALUE_SLOT, false)?;
        self.when(owner, |emitter| emitter.store(pointer, value))
    }

    /// The lowest lane `EXEC` holds, 0 when it holds none.
    fn first_active(&mut self) -> Result<Word, Error> {
        let (low, high) = (self.load(self.var.exec[0])?, self.load(self.var.exec[1])?);
        let ty = self.ty.u32;
        let in_low = self.ext(GLOp::FindILsb, ty, &[low])?;
        let in_high = self.ext(GLOp::FindILsb, ty, &[high])?;
        let thirty_two = self.u(32);
        let in_high = self.uop(Op::IAdd, in_high, thirty_two)?;
        let (any_low, any_high) = (self.nonzero(low)?, self.nonzero(high)?);
        let zero = self.u(0);
        let upper = self.select(any_high, in_high, zero)?;
        self.select(any_low, in_low, upper)
    }

    /// The words exchanged by the instruction at `self.at`, read back into its destinations.
    pub(super) fn pull(&mut self) -> Result<(), Error> {
        let name = self.name().to_owned();
        if ["v_readfirstlane_b32", "v_readlane_b32"].contains(&name.as_str()) {
            let pointer = self.exchange_word(VALUE_SLOT, true)?;
            let value = self.load(pointer)?;
            let destination = self.scalar_destination();
            return self.write(destination, value);
        }
        if name == "buffer_atomic_add" {
            return self.whole_wave_add_pull();
        }
        if ["ds_append", "ds_consume"].contains(&name.as_str()) {
            let pointer = self.exchange_word(VALUE_SLOT, true)?;
            let value = self.load(pointer)?;
            return self.result(value);
        }
        let (low, high) = (self.exchange_word(0, true)?, self.exchange_word(1, true)?);
        let words = (self.load(low)?, self.load(high)?);
        for first in self.facts.masks[self.at].clone() {
            self.write_pair(mask_operand(first), words)?;
        }
        Ok(())
    }

    pub(super) fn lane_write(&mut self) -> Result<(), Error> {
        let (value, lane) = (self.source(0)?, self.source(1)?);
        let mask = self.u(63);
        let lane = self.uop(Op::BitwiseAnd, lane, mask)?;
        let mine = self.test(Op::IEqual, self.lane.lane, lane)?;
        let destination = self.instruction().destination;
        self.write_lane(destination, value, mine)
    }

    /// `v_mbcnt_lo/hi_u32_b32`: the set bits of the mask word below this lane, plus source 1.
    pub(super) fn lanes_below(&mut self, name: &str) -> Result<(), Error> {
        let (mask, added) = (self.source(0)?, self.source(1)?);
        let lane = self.lane.lane;
        let count = match name.contains("_hi_") {
            true => {
                let (thirty_two, zero) = (self.u(32), self.u(0));
                let above = self.test(Op::UGreaterThan, lane, thirty_two)?;
                let over = self.uop(Op::ISub, lane, thirty_two)?;
                self.select(above, over, zero)?
            }
            false => lane,
        };
        let below = self.mask_below(count)?;
        let kept = self.uop(Op::BitwiseAnd, mask, below)?;
        let ty = self.ty.u32;
        let counted = self.op(Op::BitCount, ty, &[kept])?;
        let value = self.uop(Op::IAdd, counted, added)?;
        self.result(value)
    }

    /// The carry family: the result in active lanes, the carry (or borrow) as a lane mask.
    pub(super) fn vector_carry(&mut self, name: &str) -> Result<(), Error> {
        let (left, right) = (self.source(0)?, self.source(1)?);
        let (left, right) = match name.contains("rev") {
            true => (right, left),
            false => (left, right),
        };
        let carry_in = if name.contains("addc") || name.contains("subb") {
            let mask = self.lane_mask_source(2)?;
            let set = self.lane_bit(mask)?;
            Some(self.bit_of(set)?)
        } else {
            None
        };
        let (value, carry) = match name {
            "v_add_i32" | "v_addc_u32" => {
                let (sum, carry) = self.add_carry(left, right)?;
                match carry_in {
                    Some(carry_in) => {
                        let (sum, again) = self.add_carry(sum, carry_in)?;
                        (sum, self.uop(Op::BitwiseOr, carry, again)?)
                    }
                    None => (sum, carry),
                }
            }
            "v_sub_i32" | "v_subrev_i32" | "v_subb_u32" | "v_subbrev_u32" => {
                let (difference, borrow) = self.sub_borrow(left, right)?;
                match carry_in {
                    Some(borrow_in) => {
                        let (difference, again) = self.sub_borrow(difference, borrow_in)?;
                        (difference, self.uop(Op::BitwiseOr, borrow, again)?)
                    }
                    None => (difference, borrow),
                }
            }
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        self.result(value)?;
        let active = self.active()?;
        let carried = self.nonzero(carry)?;
        let bit = self.test(Op::LogicalAnd, active, carried)?;
        self.write_masks(bit)
    }
}
