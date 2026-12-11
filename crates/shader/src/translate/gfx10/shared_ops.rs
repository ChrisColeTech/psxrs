//! The data-share rows: loads, stores and updates of the group's shared memory
//! (`translate/shared.rs` has the order). An address is in bytes; an access of a dword or more
//! takes the dword its address falls in and those after it, which is the console's own answer
//! for an address that is a multiple of four.

use super::shared_rows::{PAIRS, UPDATES, WHOLE, register, stores};
use crate::constants::gfx10_opcodes::ds;
use crate::model::{
    BinaryOp as Op, Error, Instruction, Operand, ShaderStage, SharedOp, ValueId, ValueKind,
};
use crate::translate::Translator;
use crate::translate::shared::Access;

impl Translator<'_> {
    /// The byte address: the address register plus `offset` bytes.
    pub(super) fn shared_address(
        &mut self,
        instruction: &Instruction,
        offset: u32,
    ) -> Result<ValueId, Error> {
        let address = self.read(instruction, instruction.sources[0])?;
        match offset {
            0 => Ok(address),
            _ => self.with(Op::Add, address, offset),
        }
    }

    pub(in crate::translate) fn data_share_row(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let offsets = match instruction.control {
            crate::model::Control::Immediate(offsets) => offsets,
            _ => 0,
        };
        if let Some((_, op, returns)) = UPDATES.iter().find(|row| row.0 == number) {
            self.before_shared(instruction, Access::Write(*op))?;
            let bytes = self.shared_address(instruction, u32::from(offsets))?;
            let dword = self.shared_dword(bytes)?;
            let value = self.read(instruction, instruction.sources[1])?;
            let found = self.shared_update(instruction, *op, dword, value, *returns, false)?;
            if let Some(found) = found {
                self.write(instruction, instruction.destination, found)?;
            }
            return Ok(());
        }
        if number == ds::DS_CMPST_RTN_B32 {
            // `tmp = MEM[addr]; MEM[addr] = tmp == DATA ? DATA2 : tmp; return tmp`: the first
            // data register is the comparand, the second the value.
            self.before_shared(instruction, Access::Write(SharedOp::CompareSwap))?;
            let bytes = self.shared_address(instruction, u32::from(offsets))?;
            let dword = self.shared_dword(bytes)?;
            let compare = self.read(instruction, instruction.sources[1])?;
            let value = self.read(instruction, instruction.sources[2])?;
            let update = (dword, value, Some(compare));
            let found =
                self.shared_update_with(instruction, SharedOp::CompareSwap, update, (true, false))?;
            if let Some(found) = found {
                self.write(instruction, instruction.destination, found)?;
            }
            return Ok(());
        }
        if let Some((_, dwords, unit)) = PAIRS.iter().find(|row| row.0 == number) {
            let [first, second] = [offsets & 0xff, offsets >> 8].map(|o| u32::from(o) * unit);
            return self.shared_pair(instruction, stores(number), *dwords, [first, second]);
        }
        if let Some((_, dwords)) = WHOLE.iter().find(|row| row.0 == number) {
            let access = match stores(number) {
                true => Access::Write(SharedOp::Store),
                false => Access::Read,
            };
            self.before_shared(instruction, access)?;
            let bytes = self.shared_address(instruction, u32::from(offsets))?;
            let dword = self.shared_dword(bytes)?;
            return self.shared_dwords_at(instruction, access, dword, *dwords, 1, 0);
        }
        match number {
            ds::DS_READ_ADDTID_B32 | ds::DS_WRITE_ADDTID_B32 => {
                self.shared_addtid(instruction, number, offsets)
            }
            _ => self.shared_narrow(instruction, number, offsets),
        }
    }

    /// `ds_read2*`, `ds_write2*`: `dwords` at each of two addresses. A store to the same place
    /// twice is refused: which data stays there isn't known.
    fn shared_pair(
        &mut self,
        instruction: &Instruction,
        store: bool,
        dwords: u8,
        offsets: [u32; 2],
    ) -> Result<(), Error> {
        if store && offsets[0] == offsets[1] {
            let reason = "two stores to one place in one instruction have no rule";
            return Err(self.error(instruction, crate::constants::gfx10::FIELD_SHARED, reason));
        }
        let access = match store {
            true => Access::Write(SharedOp::Store),
            false => Access::Read,
        };
        self.before_shared(instruction, access)?;
        // Both addresses before any register is written: the destination may be the address.
        let mut places = Vec::new();
        for offset in offsets {
            let bytes = self.shared_address(instruction, offset)?;
            places.push(self.shared_dword(bytes)?);
        }
        for (index, dword) in places.into_iter().enumerate() {
            let step = index as u8 * dwords;
            self.shared_dwords_at(instruction, access, dword, dwords, 1 + index, step)?;
        }
        Ok(())
    }

    /// Loads `dwords` from `dword` on into the destination from register `step` on, or
    /// stores them from data source `source` (its register `step` on).
    pub(super) fn shared_dwords_at(
        &mut self,
        instruction: &Instruction,
        access: Access,
        dword: ValueId,
        dwords: u8,
        source: usize,
        step: u8,
    ) -> Result<(), Error> {
        let mut loaded = Vec::new();
        for index in 0..dwords {
            let place = match index {
                0 => dword,
                _ => self.with(Op::Add, dword, u32::from(index))?,
            };
            if access == Access::Read {
                loaded.push(self.shared_load(instruction, place)?);
                continue;
            }
            let data = register(instruction.sources[source], index);
            let value = self.read(instruction, data)?;
            self.shared_store(instruction, place, value)?;
        }
        for (index, value) in loaded.into_iter().enumerate() {
            let target = register(instruction.destination, step + index as u8);
            self.write(instruction, target, value)?;
        }
        Ok(())
    }

    /// `ds_*_addtid_b32`: the dword at M0's low 16 bits, plus the offset, plus four bytes for
    /// each lane before this one in its wave (reference-matched: rps5e
    /// `translate/memory.rs:311`, AnyPS5 `SharedMemoryInstructions.cpp:302`).
    fn shared_addtid(
        &mut self,
        instruction: &Instruction,
        number: u16,
        offset: u16,
    ) -> Result<(), Error> {
        let store = number == ds::DS_WRITE_ADDTID_B32;
        if self.binary.stage == ShaderStage::Pixel && self.shared_dwords() == 0 {
            return self.lane_spill(instruction, store, offset);
        }
        let access = match store {
            true => Access::Write(SharedOp::Store),
            false => Access::Read,
        };
        self.before_shared(instruction, access)?;
        let m0 = self.read(instruction, Operand::M0)?;
        let known = match self.program.value(m0)?.kind {
            ValueKind::Constant(m0) => Some((m0 & 0xffff) + u32::from(offset)),
            _ => None,
        };
        self.shared
            .note_base(known, self.binary.registers.wave_size);
        let low = self.with(Op::And, m0, 0xffff)?;
        let base = self.with(Op::Add, low, u32::from(offset))?;
        let place = self.lane_place(instruction)?;
        let lane = self.with(Op::ShiftLeft, place, 2)?;
        let bytes = self.binary(Op::Add, base, lane)?;
        let dword = self.shared_dword(bytes)?;
        // The store's data is its only source.
        self.shared_dwords_at(instruction, access, dword, 1, 0, 0)
    }
}
