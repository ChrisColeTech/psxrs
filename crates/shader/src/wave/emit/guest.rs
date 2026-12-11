//! Guest memory by address: a 40-bit guest address is found through the page table
//! (`constants::wave`: a directory word per GiB, then a slot per 16 KiB page holding the
//! device address of the page's first byte), and read or written as a physical storage
//! buffer dword. An address no mapping holds is not touched: a read gives 0, and the status
//! word records `FLAG_UNMAPPED` and the address, which the dispatch reports by name.

use rspirv::dr::Operand;
use rspirv::spirv::{MemoryAccess, Op, Scope, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::{
    FLAG_UNMAPPED, GIB_SHIFT, PAGE_SHIFT, PAGES_PER_GIB, SLOTS, STATUS_ADDRESS, STATUS_FLAGS,
};
use crate::model::Error;

/// A guest address as its two words.
pub(super) type Address = (Word, Word);

impl Emitter<'_> {
    fn map_word(&mut self, index: Word) -> Result<Word, Error> {
        let pointer = self.storage_word(self.io.map, index)?;
        self.load(pointer)
    }

    /// A physical pointer to the dword at `address`, and whether a mapping holds it.
    fn guest_pointer(&mut self, (low, high): Address) -> Result<(Word, Word), Error> {
        let (two, gib_shift, limit) = (self.u(32 - GIB_SHIFT), self.u(GIB_SHIFT), self.u(256));
        let upper = self.uop(Op::ShiftLeftLogical, high, two)?;
        let lower = self.uop(Op::ShiftRightLogical, low, gib_shift)?;
        let gib = self.uop(Op::BitwiseOr, upper, lower)?;
        let inside = self.test(Op::ULessThan, high, limit)?;
        let zero = self.u(0);
        let gib = self.select(inside, gib, zero)?;
        let entry = self.map_word(gib)?;
        let listed = self.nonzero(entry)?;
        let listed = self.test(Op::LogicalAnd, listed, inside)?;
        let (page_shift, pages) = (self.u(PAGE_SHIFT), self.u(PAGES_PER_GIB - 1));
        let page = self.uop(Op::ShiftRightLogical, low, page_shift)?;
        let page = self.uop(Op::BitwiseAnd, page, pages)?;
        let one = self.u(1);
        let first = self.uop(Op::ISub, entry, one)?;
        let slot = self.uop(Op::IAdd, first, page)?;
        let slot = self.select(listed, slot, zero)?;
        let (slots, two_words) = (self.u(SLOTS), self.u(2));
        let at = self.uop(Op::IMul, slot, two_words)?;
        let at = self.uop(Op::IAdd, slots, at)?;
        let device_low = self.map_word(at)?;
        let at = self.uop(Op::IAdd, at, one)?;
        let device_high = self.map_word(at)?;
        let either = self.uop(Op::BitwiseOr, device_low, device_high)?;
        let present = self.nonzero(either)?;
        let mapped = self.test(Op::LogicalAnd, listed, present)?;
        let inside_page = self.u((1 << PAGE_SHIFT) - 4);
        let offset = self.uop(Op::BitwiseAnd, low, inside_page)?;
        let (sum, carry) = self.add_carry(device_low, offset)?;
        let sum_high = self.uop(Op::IAdd, device_high, carry)?;
        let vector = self.ty.uvec2;
        let address = self.op(Op::CompositeConstruct, vector, &[sum, sum_high])?;
        let ty = self.ty.physical_u32;
        let pointer = self.op(Op::Bitcast, ty, &[address])?;
        Ok((pointer, mapped))
    }

    /// Records `flag` and the address in the status words.
    pub fn report(&mut self, flag: u32, (low, high): Address) -> Result<(), Error> {
        let (device, relaxed) = (self.u(Scope::Device as u32), self.u(0));
        let (flags, flag) = (self.u(STATUS_FLAGS), self.u(flag));
        let ty = self.ty.u32;
        let pointer = self.storage_word(self.io.status, flags)?;
        (self.b.atomic_or(ty, None, pointer, device, relaxed, flag)).map_err(spirv_error)?;
        for (index, word) in [(STATUS_ADDRESS, low), (STATUS_ADDRESS + 1, high)] {
            let at = self.u(index);
            let pointer = self.storage_word(self.io.status, at)?;
            let b = &mut self.b;
            (b.atomic_exchange(ty, None, pointer, device, relaxed, word)).map_err(spirv_error)?;
        }
        Ok(())
    }

    /// Reports an unmapped access where `condition` holds and the address isn't mapped.
    fn report_unmapped(
        &mut self,
        condition: Word,
        mapped: Word,
        address: Address,
    ) -> Result<(), Error> {
        let missing = self.not(mapped)?;
        let missing = self.test(Op::LogicalAnd, condition, missing)?;
        self.when(missing, |emitter| emitter.report(FLAG_UNMAPPED, address))
    }

    /// The dword at `address` where `condition` holds, else 0 (the body of `guest_calls.rs`'s
    /// function).
    pub(super) fn load_inline(&mut self, address: Address, condition: Word) -> Result<Word, Error> {
        let (pointer, mapped) = self.guest_pointer(address)?;
        self.report_unmapped(condition, mapped, address)?;
        let reads = self.test(Op::LogicalAnd, condition, mapped)?;
        let zero = self.u(0);
        let value = self.when_value(reads, Some(zero), |emitter| {
            let ty = emitter.ty.u32;
            let aligned = [Operand::LiteralBit32(4)];
            let access = Some(MemoryAccess::ALIGNED);
            let value = emitter.b.load(ty, None, pointer, access, aligned);
            value.map(Some).map_err(spirv_error)
        })?;
        value.ok_or_else(|| self.refusal("a guarded load without a value"))
    }

    /// Writes `value` at `address` where `condition` holds.
    pub(super) fn store_inline(
        &mut self,
        address: Address,
        value: Word,
        condition: Word,
    ) -> Result<(), Error> {
        let (pointer, mapped) = self.guest_pointer(address)?;
        self.report_unmapped(condition, mapped, address)?;
        let writes = self.test(Op::LogicalAnd, condition, mapped)?;
        self.when(writes, |emitter| {
            let aligned = [Operand::LiteralBit32(4)];
            let access = Some(MemoryAccess::ALIGNED);
            let b = &mut emitter.b;
            b.store(pointer, value, access, aligned)
                .map_err(spirv_error)?;
            emitter.log_written(address)
        })
    }

    /// An atomic `op` on the dword at `address` where `condition` holds; the old value there,
    /// else 0. `compare` is the comparand of a compare-exchange.
    pub(super) fn atomic_inline(
        &mut self,
        op: Op,
        address: Address,
        (value, compare): (Word, Option<Word>),
        condition: Word,
    ) -> Result<Word, Error> {
        let (pointer, mapped) = self.guest_pointer(address)?;
        self.report_unmapped(condition, mapped, address)?;
        let writes = self.test(Op::LogicalAnd, condition, mapped)?;
        let zero = self.u(0);
        let found = self.when_value(writes, Some(zero), |emitter| {
            let found = emitter.atomic(op, pointer, value, compare)?;
            emitter.log_written(address).map(|()| Some(found))
        })?;
        found.ok_or_else(|| self.refusal("a guarded atomic without a value"))
    }

    /// An atomic on any pointer to a word, at device scope, relaxed.
    pub fn atomic(
        &mut self,
        op: Op,
        pointer: Word,
        value: Word,
        compare: Option<Word>,
    ) -> Result<Word, Error> {
        let (device, relaxed) = (self.u(Scope::Device as u32), self.u(0));
        let ty = self.ty.u32;
        match (op, compare) {
            (Op::AtomicCompareExchange, Some(compare)) => {
                let args = [pointer, device, relaxed, relaxed, value, compare];
                self.op(op, ty, &args)
            }
            (Op::AtomicIIncrement | Op::AtomicIDecrement, _) => {
                self.op(op, ty, &[pointer, device, relaxed])
            }
            _ => self.op(op, ty, &[pointer, device, relaxed, value]),
        }
    }
}
