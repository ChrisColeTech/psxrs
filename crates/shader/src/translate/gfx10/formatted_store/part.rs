//! A formatted store of an element under a dword (formats 1-19: 8, 16 and 8_8 bits): the
//! element's bytes inside the dword that holds them, which other threads' elements share. Two
//! atomic updates of that dword, run in the thread's own order: `And` with the inverted element
//! mask, then `Or` with the element placed at its byte. A thread that stores other bytes of the
//! dword in between is not disturbed (each update touches only its own bytes); two threads that
//! store the same byte are (the dispatch's check refuses them: `dispatch_parts.rs`).
//!
//! The element is at byte `address`, and the dispatch's check proves it aligned to its width
//! (inside one dword), inside its binding and by the V#'s record rule, as it does a dword
//! store's: the updates carry no range rule of the module's. The element is the format's
//! components packed from bit 0 (`pack.rs`), at most `2^(8 * bytes) - 1`.

use crate::model::{
    BinaryOp as Op, Control, DwordUpdate, Error, Instruction, Operation, TexelAtomic, ValueId,
};
use crate::translate::Translator;

impl Translator<'_> {
    /// Stores the `bytes`-wide `element` at the address of `instruction`.
    pub(super) fn store_part(
        &mut self,
        instruction: &Instruction,
        element: ValueId,
        bytes: u8,
    ) -> Result<(), Error> {
        let Control::Buffer(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let (buffer, descriptor) = self.any_buffer(instruction, instruction.sources[1])?;
        let address = self.address(instruction, control, &descriptor)?;
        let record = self.record(instruction, control)?;
        let step = self.note_record(record, address, 0)?;
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let lane = self.slot_guard(&descriptor, (step, address), lane)?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        // The element's bits in its dword: the byte inside it, times 8.
        let inside = self.with(Op::And, address, 3)?;
        let shift = self.with(Op::ShiftLeft, inside, 3)?;
        let width = (1u32 << (u32::from(bytes) * u8::BITS)) - 1;
        let mask = self.constant(width)?;
        let mask = self.binary(Op::ShiftLeft, mask, shift)?;
        let kept = self.with(Op::Xor, mask, u32::MAX)?;
        let placed = self.binary(Op::ShiftLeft, element, shift)?;
        for (op, value) in [(TexelAtomic::And, kept), (TexelAtomic::Or, placed)] {
            self.program.block.push(Operation::StoreDword {
                resource: buffer,
                byte_offset: address,
                value,
                guard,
                update: Some(DwordUpdate {
                    op,
                    result: None,
                    inside: address,
                    indexed: control.index_enable,
                    part: Some(bytes),
                }),
            });
        }
        Ok(())
    }
}
