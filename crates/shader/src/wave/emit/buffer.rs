//! MUBUF and MTBUF: a lane's bytes in a buffer V# (Sea Islands ISA, chapter 8): the V#'s base
//! plus `soffset`, plus the instruction's offset, the lane's `voffset` (`offen`) and its
//! index times the V#'s stride (`idxen`, plus the lane when `add_tid_enable`). A dword at or
//! past the buffer's size (`stride * num_records`, or `num_records` bytes when the stride is
//! 0; `soffset` not counted) reads 0 and isn't written. A swizzled V# is reported by name.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::guest::Address;
use crate::constants::wave::{BASE_HIGH_MASK, FLAG_SWIZZLED};
use crate::model::{BufferControl, Control, Error};

/// A lane's place in a buffer.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// The guest address of byte 0 of the lane's element.
    pub address: Address,
    /// The element's offset in the buffer, and the buffer's size, in bytes.
    pub offset: Word,
    pub size: Word,
    /// The V#'s fourth word (formats, swizzle selects).
    pub word3: Word,
}

impl Emitter<'_> {
    fn buffer_control(&self) -> Result<BufferControl, Error> {
        match self.instruction().control {
            Control::Buffer(control) => Ok(control),
            _ => Err(self.refusal("a buffer instruction without its fields")),
        }
    }

    /// The lane's place, from the instruction's fields and its V#.
    pub(super) fn place(&mut self) -> Result<Place, Error> {
        let control = self.buffer_control()?;
        if control.address64 {
            return Err(self.refusal("addr64 has no rule in the wave model"));
        }
        let [vaddr, resource, soffset] = [0, 1, 2].map(|at| self.instruction().sources[at]);
        let descriptor = self.read_descriptor(resource)?;
        let high_mask = self.u(BASE_HIGH_MASK);
        let high = self.uop(Op::BitwiseAnd, descriptor[1], high_mask)?;
        let (sixteen, fourteen) = (self.u(16), self.u(14));
        let ty = self.ty.u32;
        let stride = self.op(
            Op::BitFieldUExtract,
            ty,
            &[descriptor[1], sixteen, fourteen],
        )?;
        let swizzled = self.u(1 << 31);
        let swizzled = self.uop(Op::BitwiseAnd, descriptor[1], swizzled)?;
        let swizzled = self.nonzero(swizzled)?;
        let mut offset = self.u(u32::from(control.offset));
        let mut next = 0;
        if control.index_enable {
            let mut index = self.read(self.next_operand(vaddr, 0)?)?;
            let (bit, one) = (self.u(23), self.u(1));
            let add_tid = self.op(Op::BitFieldUExtract, ty, &[descriptor[3], bit, one])?;
            let add_tid = self.nonzero(add_tid)?;
            let zero = self.u(0);
            let lane = self.select(add_tid, self.lane.lane, zero)?;
            index = self.uop(Op::IAdd, index, lane)?;
            let element = self.uop(Op::IMul, index, stride)?;
            offset = self.uop(Op::IAdd, offset, element)?;
            next = 1;
        }
        if control.offset_enable {
            let voffset = self.read(self.next_operand(vaddr, next)?)?;
            offset = self.uop(Op::IAdd, offset, voffset)?;
        }
        let zero = self.u(0);
        let raw = self.test(Op::IEqual, stride, zero)?;
        let structured = self.uop(Op::IMul, stride, descriptor[2])?;
        let size = self.select(raw, descriptor[2], structured)?;
        let soffset = self.read(soffset)?;
        let start = self.add_to_address((descriptor[0], high), soffset)?;
        let address = self.add_to_address(start, offset)?;
        let active = self.active()?;
        let report = self.test(Op::LogicalAnd, active, swizzled)?;
        self.when(report, |emitter| emitter.report(FLAG_SWIZZLED, address))?;
        let word3 = descriptor[3];
        Ok(Place {
            address,
            offset,
            size,
            word3,
        })
    }

    /// Whether byte `at` of the lane's element is inside the buffer, for an active lane.
    pub(super) fn inside(&mut self, place: &Place, at: u32) -> Result<Word, Error> {
        let at = self.u(at);
        let offset = self.uop(Op::IAdd, place.offset, at)?;
        let inside = self.test(Op::ULessThan, offset, place.size)?;
        let active = self.active()?;
        self.test(Op::LogicalAnd, active, inside)
    }

    pub(super) fn buffer(&mut self) -> Result<(), Error> {
        let name = self.name().to_owned();
        if name.contains("_format_") || name.contains("byte") || name.contains("short") {
            return self.formatted(&name);
        }
        if crate::wave::plan::whole_wave_add(&name, self.facts.words[self.at]) {
            return self.whole_wave_add_push();
        }
        if let Some(op) = name.strip_prefix("buffer_atomic_") {
            return self.buffer_atomic(op);
        }
        let dwords = match name.rsplit_once("dword").map(|(_, it)| it) {
            Some("") => 1,
            Some("x2") => 2,
            Some("x3") => 3,
            Some("x4") => 4,
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        let place = self.place()?;
        let data = self.instruction().destination;
        if name.starts_with("buffer_load") {
            for index in 0..dwords {
                let inside = self.inside(&place, index * 4)?;
                let address = self.add_bytes(place.address, index * 4)?;
                let value = self.guest_load(address, inside)?;
                let active = self.active()?;
                self.write_lane(self.next_operand(data, index as u8)?, value, active)?;
            }
            return Ok(());
        }
        if !name.starts_with("buffer_store") {
            return Err(self.refusal("has no rule in the wave model"));
        }
        let values = (0..dwords)
            .map(|index| self.read(self.next_operand(data, index as u8)?))
            .collect::<Result<Vec<_>, _>>()?;
        let active = self.active()?;
        self.ordered(place.address.0, dwords * 4, active, |emitter, keep| {
            for (index, value) in (0..).zip(values) {
                let inside = emitter.inside(&place, index * 4)?;
                let writes = emitter.test(Op::LogicalAnd, keep, inside)?;
                let address = emitter.add_bytes(place.address, index * 4)?;
                emitter.guest_store(address, value, writes)?;
            }
            Ok(())
        })
    }

    pub fn add_bytes(&mut self, address: Address, bytes: u32) -> Result<Address, Error> {
        let bytes = self.u(bytes);
        self.add_to_address(address, bytes)
    }

    /// `buffer_atomic_*`: one dword; with `glc` the old value goes back to the data VGPR.
    fn buffer_atomic(&mut self, op: &str) -> Result<(), Error> {
        let spirv = match op {
            "swap" => Op::AtomicExchange,
            "cmpswap" => Op::AtomicCompareExchange,
            "add" => Op::AtomicIAdd,
            "sub" => Op::AtomicISub,
            "smin" => Op::AtomicSMin,
            "umin" => Op::AtomicUMin,
            "smax" => Op::AtomicSMax,
            "umax" => Op::AtomicUMax,
            "and" => Op::AtomicAnd,
            "or" => Op::AtomicOr,
            "xor" => Op::AtomicXor,
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        let control = self.buffer_control()?;
        let place = self.place()?;
        let data = self.instruction().destination;
        let value = self.read(data)?;
        let compare = match spirv {
            Op::AtomicCompareExchange => Some(self.read(self.next_operand(data, 1)?)?),
            _ => None,
        };
        let inside = self.inside(&place, 0)?;
        let old = self.guest_atomic(spirv, place.address, (value, compare), inside)?;
        if control.globally_coherent {
            let active = self.active()?;
            self.write_lane(data, old, active)?;
        }
        Ok(())
    }
}
