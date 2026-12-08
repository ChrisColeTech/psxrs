//! DS: the workgroup's LDS, and the GDS counters `ds_append`/`ds_consume` use. A byte address
//! at or past the LDS's size or `M0` reads 0 and isn't written (Sea Islands ISA, DS: `M0`
//! clamps LDS addresses). A write marks the superstep `dirty`, so a later LDS read first
//! meets the group at a barrier (`plan.rs`). The wave-wide DS instructions are in
//! `lds_wave.rs`.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::{Control, Error};

impl Emitter<'_> {
    pub(super) fn ds_offset(&self) -> u32 {
        match self.instruction().control {
            Control::Immediate(value) => u32::from(value),
            _ => 0,
        }
    }

    /// The LDS word at byte `address`, and whether the address is inside the LDS and `M0`.
    pub(super) fn lds_word(&mut self, address: Word) -> Result<(Word, Word), Error> {
        let lds = self
            .io
            .lds
            .ok_or_else(|| self.refusal("an LDS access with no LDS"))?;
        let bytes = self.u(self.entry.lds_bytes);
        let m0 = self.load(self.var.m0)?;
        let below_size = self.test(Op::ULessThan, address, bytes)?;
        let below_m0 = self.test(Op::ULessThan, address, m0)?;
        let inside = self.test(Op::LogicalAnd, below_size, below_m0)?;
        let two = self.u(2);
        let index = self.uop(Op::ShiftRightLogical, address, two)?;
        let zero = self.u(0);
        let index = self.select(inside, index, zero)?;
        Ok((self.shared_word(lds, index)?, inside))
    }

    pub(super) fn mark_dirty(&mut self) -> Result<(), Error> {
        let one = self.u(1);
        self.store(self.var.dirty, one)
    }

    pub(super) fn lds(&mut self) -> Result<(), Error> {
        let name = self.name().to_owned();
        match name.as_str() {
            "ds_nop" => return Ok(()),
            "ds_append" | "ds_consume" => return self.append(&name),
            "ds_swizzle_b32" => return self.swizzle(),
            _ => {}
        }
        let instruction = self.instruction();
        let base = self.read(instruction.sources[0])?;
        let offset = self.ds_offset();
        let (first, second) = (offset & 0xff, offset >> 8);
        let (dwords, addresses) = match name.as_str() {
            "ds_read_b32" | "ds_write_b32" => (1, vec![offset]),
            "ds_read_b64" | "ds_write_b64" => (2, vec![offset]),
            "ds_read_b96" | "ds_write_b96" => (3, vec![offset]),
            "ds_read_b128" | "ds_write_b128" => (4, vec![offset]),
            "ds_read2_b32" | "ds_write2_b32" => (1, vec![first * 4, second * 4]),
            "ds_read2st64_b32" | "ds_write2st64_b32" => (1, vec![first * 256, second * 256]),
            "ds_read2_b64" | "ds_write2_b64" => (2, vec![first * 8, second * 8]),
            "ds_read2st64_b64" | "ds_write2st64_b64" => (2, vec![first * 512, second * 512]),
            _ => return self.lds_atomic(&name, base, offset),
        };
        let active = self.active()?;
        let mut words = Vec::new();
        for (part, at) in addresses.iter().enumerate() {
            for dword in 0..dwords {
                let at = self.u(at + dword * 4);
                let address = self.uop(Op::IAdd, base, at)?;
                words.push((part, dword, address));
            }
        }
        if name.starts_with("ds_read") {
            let destination = instruction.destination;
            for (index, (_, _, address)) in words.into_iter().enumerate() {
                let (pointer, inside) = self.lds_word(address)?;
                let value = self.load(pointer)?;
                let zero = self.u(0);
                let value = self.select(inside, value, zero)?;
                let register = self.next_operand(destination, index as u8)?;
                self.write_lane(register, value, active)?;
            }
            return Ok(());
        }
        let mut values = Vec::new();
        for (part, dword, address) in words {
            let register = self.next_operand(instruction.sources[1 + part], dword as u8)?;
            values.push((self.read(register)?, address));
        }
        for (value, address) in values {
            let (pointer, inside) = self.lds_word(address)?;
            let writes = self.test(Op::LogicalAnd, active, inside)?;
            self.ordered(address, 4, writes, |emitter, keep| {
                emitter.when(keep, |emitter| emitter.store(pointer, value))
            })?;
        }
        self.mark_dirty()
    }

    fn lds_atomic(&mut self, name: &str, base: Word, offset: u32) -> Result<(), Error> {
        let returns = name.contains("_rtn_");
        let op = match name.replace("_rtn", "").as_str() {
            "ds_add_u32" => Op::AtomicIAdd,
            "ds_sub_u32" => Op::AtomicISub,
            "ds_min_i32" => Op::AtomicSMin,
            "ds_max_i32" => Op::AtomicSMax,
            "ds_min_u32" => Op::AtomicUMin,
            "ds_max_u32" => Op::AtomicUMax,
            "ds_and_b32" => Op::AtomicAnd,
            "ds_or_b32" => Op::AtomicOr,
            "ds_xor_b32" => Op::AtomicXor,
            "ds_wrxchg_b32" => Op::AtomicExchange,
            "ds_cmpst_b32" => Op::AtomicCompareExchange,
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        let instruction = self.instruction();
        let at = self.u(offset);
        let address = self.uop(Op::IAdd, base, at)?;
        let (pointer, inside) = self.lds_word(address)?;
        let data = self.read(instruction.sources[1])?;
        // `ds_cmpst_b32`: the word becomes DATA1 where it equals DATA0.
        let (value, compare) = match op {
            Op::AtomicCompareExchange => (self.read(instruction.sources[2])?, Some(data)),
            _ => (data, None),
        };
        let active = self.active()?;
        let does = self.test(Op::LogicalAnd, active, inside)?;
        let zero = self.u(0);
        let old = self.when_value(does, Some(zero), |emitter| {
            emitter.atomic(op, pointer, value, compare).map(Some)
        })?;
        let old = old.ok_or_else(|| self.refusal("an LDS atomic without a value"))?;
        if returns {
            self.write_lane(instruction.destination, old, active)?;
        }
        self.mark_dirty()
    }
}
