//! Buffer atomics (gfx7's `mubuf` and gfx10's, whose 32-bit numbers agree):
//! an update of a dword of a V#'s memory, under the lane's predicate and the console's range
//! rule for the V#, which the module computes from the V#'s words. The console drops an atomic
//! out of range, and one with `glc` returns 0 there: reference-matched, rps5e
//! `ps5gpu/src/shader/memory.rs:1645-1668` (the atomic runs where the lane is on and
//! `buffer_unit_ok` holds, else 0) and `:1430-1458` (the range rules).
//!
//! The rule computed: with a stride, the record's index (0 without `idxen`) below the record
//! count and the offset's four bytes inside the stride (range check 0); without one, the four
//! bytes at the byte address inside the record count (range check 3). The dispatch's check
//! accepts a V# only where its own range check gives the same (`model/dispatch_updates.rs`).
//! A scalar offset other than 0 has no rule (check 0 doesn't bound it).

// A shared address's adds in lane order (D2's order); `translate/mod.rs` is full.
#[path = "atomic_order.rs"]
mod atomic_order;

use super::built::Descriptor;
use crate::constants::opcodes::mubuf;
use crate::constants::{
    COMPARE_EQUAL as EQUAL, COMPARE_GREATER, COMPARE_LESS as LESS, FIELD_OPERAND,
};
use crate::model::{
    BinaryOp, Control, Domain, DwordUpdate, Error, Generation, Instruction, Operand, Operation,
    TexelAtomic, ValueId, ValueKind,
};
use atomic_order::Atomic;

const NOT_GREATER: u8 = LESS | EQUAL;
const NOT_LESS: u8 = EQUAL | COMPARE_GREATER;
/// The V#'s word with the record count.
const RECORDS_WORD: u32 = 2;
const DWORD: u32 = 4;

/// The update of an atomic's opcode.
fn operation(number: u16) -> Option<TexelAtomic> {
    Some(match number {
        mubuf::BUFFER_ATOMIC_ADD => TexelAtomic::Add,
        mubuf::BUFFER_ATOMIC_SUB => TexelAtomic::Subtract,
        mubuf::BUFFER_ATOMIC_SMIN => TexelAtomic::SignedMin,
        mubuf::BUFFER_ATOMIC_UMIN => TexelAtomic::UnsignedMin,
        mubuf::BUFFER_ATOMIC_SMAX => TexelAtomic::SignedMax,
        mubuf::BUFFER_ATOMIC_UMAX => TexelAtomic::UnsignedMax,
        mubuf::BUFFER_ATOMIC_AND => TexelAtomic::And,
        mubuf::BUFFER_ATOMIC_OR => TexelAtomic::Or,
        mubuf::BUFFER_ATOMIC_XOR => TexelAtomic::Xor,
        mubuf::BUFFER_ATOMIC_SWAP => TexelAtomic::Swap,
        mubuf::BUFFER_ATOMIC_INC => TexelAtomic::Increment,
        mubuf::BUFFER_ATOMIC_DEC => TexelAtomic::Decrement,
        mubuf::BUFFER_ATOMIC_FMIN => TexelAtomic::FloatMin,
        mubuf::BUFFER_ATOMIC_FMAX => TexelAtomic::FloatMax,
        _ => return None,
    })
}

impl super::Translator<'_> {
    pub(super) fn records(&mut self, descriptor: &Descriptor) -> Result<ValueId, Error> {
        match descriptor {
            Descriptor::Words(first) => {
                let location = first.offset(RECORDS_WORD).ok_or_else(|| {
                    Error::InvalidIr(format!("no word {RECORDS_WORD} follows {first}"))
                })?;
                self.draw_value(location)
            }
            Descriptor::Built(words) => Ok(words[RECORDS_WORD as usize]),
        }
    }

    /// Whether the console's range check keeps the dword (the module's doc).
    pub(super) fn kept_dword(
        &mut self,
        descriptor: &Descriptor,
        (index, inside, byte): (Option<ValueId>, ValueId, ValueId),
    ) -> Result<ValueId, Error> {
        // gfx7's V# has no `OOB_SELECT`: the console bounds a buffer access by its whole size
        // (`stride == 0 ? records : stride * records`), the same rule the draw path's
        // `Descriptors::size` gives. reference-matched: shadPS4 `video_core/amdgpu/resource.h:
        // 100-104`. gfx10 names its own check, computed below.
        if self.binary.generation == Generation::Gfx7 {
            let stride = self.stride(descriptor)?;
            let records = self.records(descriptor)?;
            let one = self.constant(1)?;
            let wide = self.compare_values(Domain::Unsigned, NOT_LESS, stride, one)?;
            let unit = self.select(wide, stride, one)?;
            let size = self.binary(BinaryOp::Multiply, unit, records)?;
            let four = self.constant(DWORD)?;
            let end = self.binary(BinaryOp::Add, byte, four)?;
            return self.compare_values(Domain::Unsigned, NOT_GREATER, end, size);
        }
        let (stride, records) = (self.stride(descriptor)?, self.records(descriptor)?);
        let (zero, four) = (self.constant(0)?, self.constant(DWORD)?);
        let compare = |this: &mut Self, mask, left, right| {
            this.compare_values(Domain::Unsigned, mask, left, right)
        };
        let record = match index {
            Some(index) => compare(self, LESS, index, records)?,
            None => compare(self, LESS, zero, records)?,
        };
        let wide = compare(self, NOT_LESS, stride, four)?;
        let last = self.binary(BinaryOp::Subtract, stride, four)?;
        let fits = compare(self, NOT_GREATER, inside, last)?;
        let fits = self.and(wide, fits)?;
        let structured = self.and(record, fits)?;
        let room = compare(self, NOT_LESS, records, four)?;
        let last = self.binary(BinaryOp::Subtract, records, four)?;
        let fits = compare(self, NOT_GREATER, byte, last)?;
        let raw = self.and(room, fits)?;
        let unstrided = compare(self, EQUAL, stride, zero)?;
        self.select(unstrided, raw, structured)
    }

    pub(super) fn buffer_atomic(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let (Control::Buffer(control), Operand::Vgpr(data), Operand::Vgpr(address)) = (
            instruction.control,
            instruction.destination,
            instruction.sources[0],
        ) else {
            return Err(self.untranslated(instruction));
        };
        let op = match number {
            mubuf::BUFFER_ATOMIC_CMPSWAP => TexelAtomic::CompareSwap {
                compare: self.read(instruction, Operand::Vgpr(data.wrapping_add(1)))?,
            },
            _ => operation(number).ok_or_else(|| self.untranslated(instruction))?,
        };
        if instruction.sources[2] != Operand::Constant(0) {
            let reason = "an atomic with a scalar offset has no rule";
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        }
        let (buffer, descriptor) = self.any_buffer(instruction, instruction.sources[1])?;
        let byte = self.address(instruction, control, &descriptor)?;
        let index = match control.index_enable {
            true => Some(self.read(instruction, Operand::Vgpr(address))?),
            false => None,
        };
        let mut inside = self.constant(u32::from(control.offset))?;
        if control.offset_enable {
            let register = address.wrapping_add(u8::from(control.index_enable));
            let offset = self.read(instruction, Operand::Vgpr(register))?;
            inside = self.binary(BinaryOp::Add, inside, offset)?;
        }
        let range = self.kept_dword(&descriptor, (index, inside, byte))?;
        let value = self.read(instruction, Operand::Vgpr(data))?;
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let guard = self.and(lane, range)?;
        let result = match control.globally_coherent {
            true => Some(self.word(ValueKind::UpdateResult)?),
            false => None,
        };
        let update = DwordUpdate {
            op,
            result,
            inside,
            indexed: index.is_some(),
        };
        let atomic = Atomic {
            resource: buffer,
            byte,
            value,
            guard,
            update,
        };
        if self.atomic_in_order(&atomic)? {
            let found = self.ordered_atomic(instruction, atomic)?;
            return self.write(instruction, Operand::Vgpr(data), found);
        }
        self.program.block.push(Operation::StoreDword {
            resource: buffer,
            byte_offset: byte,
            value,
            guard: (self.known(guard) != Some(true)).then_some(guard),
            update: Some(update),
        });
        if let Some(result) = result {
            self.write(instruction, Operand::Vgpr(data), result)?;
        }
        Ok(())
    }
}
