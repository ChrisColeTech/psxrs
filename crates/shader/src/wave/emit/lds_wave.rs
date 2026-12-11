//! The DS instructions that act for the whole wave: `ds_append`/`ds_consume` add the wave's
//! active lanes to a counter once, and every active lane gets the counter as it was
//! (`lanes.rs` pulls it); `ds_swizzle_b32` moves words within a half of 32 lanes, as the
//! hardware's groups are.

use rspirv::spirv::{Op, Scope, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::{DS_GDS_BIT as GDS_BIT, EXCHANGE_VALUE as VALUE_SLOT, GDS_BYTES};
use crate::model::{Error, Operand};

impl Emitter<'_> {
    /// The GDS word at byte `address`, and whether it is inside the GDS.
    fn gds_word(&mut self, address: Word) -> Result<(Word, Word), Error> {
        let Some(buffer) = self.io.gds else {
            return Err(self.refusal("a GDS counter with no GDS"));
        };
        let limit = self.u(GDS_BYTES);
        let inside = self.test(Op::ULessThan, address, limit)?;
        let two = self.u(2);
        let index = self.uop(Op::ShiftRightLogical, address, two)?;
        let zero = self.u(0);
        let index = self.select(inside, index, zero)?;
        Ok((self.storage_word(buffer, index)?, inside))
    }

    /// `ds_append`/`ds_consume`: lane 0 of the wave moves the counter by the active lanes.
    pub(super) fn append(&mut self, name: &str) -> Result<(), Error> {
        let gds = self.facts.words[self.at] & GDS_BIT != 0;
        let m0 = self.load(self.var.m0)?;
        let (low16, offset) = (self.u(0xffff), self.u(self.ds_offset()));
        let base = self.uop(Op::BitwiseAnd, m0, low16)?;
        let address = self.uop(Op::IAdd, base, offset)?;
        let (pointer, inside) = if gds {
            self.gds_word(address)?
        } else {
            self.lds_word(address)?
        };
        let ty = self.ty.u32;
        let (low, high) = (self.load(self.var.exec[0])?, self.load(self.var.exec[1])?);
        let (low, high) = (
            self.op(Op::BitCount, ty, &[low])?,
            self.op(Op::BitCount, ty, &[high])?,
        );
        let count = self.uop(Op::IAdd, low, high)?;
        let op = if name == "ds_append" {
            Op::AtomicIAdd
        } else {
            Op::AtomicISub
        };
        let zero = self.u(0);
        let first = self.test(Op::IEqual, self.lane.lane, zero)?;
        let leader = self.test(Op::LogicalAnd, first, inside)?;
        let slot = self.exchange_word(VALUE_SLOT, false)?;
        self.when(leader, |emitter| {
            let old = emitter.atomic(op, pointer, count, None)?;
            emitter.store(slot, old)
        })?;
        if !gds {
            self.mark_dirty()?;
        }
        Ok(())
    }

    /// `ds_swizzle_b32` in its bit-mask mode: lane `((lane & and) | or) ^ xor` of the half.
    pub(super) fn swizzle(&mut self) -> Result<(), Error> {
        let offset = self.ds_offset();
        if offset & 0x8000 != 0 {
            return Err(self.refusal("ds_swizzle_b32 quad mode has no rule in the wave model"));
        }
        let (and, or, xor) = (offset & 0x1f, (offset >> 5) & 0x1f, (offset >> 10) & 0x1f);
        let value = self.read(self.instruction().sources[0])?;
        let (and, or, xor) = (self.u(and), self.u(or), self.u(xor));
        let from = self.uop(Op::BitwiseAnd, self.lane.sub, and)?;
        let from = self.uop(Op::BitwiseOr, from, or)?;
        let from = self.uop(Op::BitwiseXor, from, xor)?;
        let scope = self.u(Scope::Subgroup as u32);
        let moved = self
            .b
            .group_non_uniform_shuffle(self.ty.u32, None, scope, value, from);
        let moved = moved.map_err(spirv_error)?;
        let active = self.active()?;
        let destination: Operand = self.instruction().destination;
        self.write_lane(destination, moved, active)
    }
}
