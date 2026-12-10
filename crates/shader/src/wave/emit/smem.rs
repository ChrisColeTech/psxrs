//! SMRD: scalar loads of guest memory. `s_load_dword*` reads at a 64-bit base in an SGPR
//! pair; `s_buffer_load_dword*` at a buffer V#'s base, and a dword past the buffer's size
//! (`stride * num_records`, or `num_records` bytes when the stride is 0) reads 0. The
//! immediate offset counts dwords, an SGPR offset bytes (Sea Islands ISA, SMRD). Every
//! invocation of the wave loads the same words.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::constants::wave::BASE_HIGH_MASK;
use crate::model::{Error, Operand};
use crate::wave::facts_uses::smrd_count;

impl Emitter<'_> {
    pub(super) fn scalar_memory(&mut self) -> Result<(), Error> {
        let instruction = self.instruction();
        let name = self.name().to_owned();
        if name.starts_with("s_dcache_inv") {
            return Ok(());
        }
        let buffer = name.starts_with("s_buffer_load_dword");
        if !buffer && !name.starts_with("s_load_dword") {
            return Err(self.refusal("has no rule in the wave model"));
        }
        let offset = match instruction.sources[1] {
            Operand::Constant(dwords) => self.u(dwords * 4),
            Operand::Sgpr(_) | Operand::M0 | Operand::VccLo | Operand::VccHi => {
                self.read(instruction.sources[1])?
            }
            _ => return Err(self.refusal("an SMRD offset with no rule")),
        };
        let base_operand = instruction.sources[0];
        let (base, records) = match buffer {
            true => {
                let descriptor = self.read_descriptor(base_operand)?;
                let high = self.u(BASE_HIGH_MASK);
                let high = self.uop(Op::BitwiseAnd, descriptor[1], high)?;
                // The whole buffer, as `buffer.rs` bounds a vector access (W1c.md §4 W-2).
                let (sixteen, fourteen) = (self.u(16), self.u(14));
                let ty = self.ty.u32;
                let fields = [descriptor[1], sixteen, fourteen];
                let stride = self.op(Op::BitFieldUExtract, ty, &fields)?;
                let zero = self.u(0);
                let raw = self.test(Op::IEqual, stride, zero)?;
                let structured = self.uop(Op::IMul, stride, descriptor[2])?;
                let size = self.select(raw, descriptor[2], structured)?;
                ((descriptor[0], high), Some(size))
            }
            false => (self.read_pair(base_operand)?, None),
        };
        let always = self.truth(true);
        for index in 0..smrd_count(&name) {
            let step = self.u(index * 4);
            let at = self.uop(Op::IAdd, offset, step)?;
            let inside = match records {
                Some(records) => self.test(Op::ULessThan, at, records)?,
                None => always,
            };
            let address = self.add_to_address(base, at)?;
            let value = self.guest_load(address, inside)?;
            let destination = self.next_operand(instruction.destination, index as u8)?;
            self.write(destination, value)?;
        }
        Ok(())
    }

    /// The four words of a V# (or T#) starting at `operand`.
    pub fn read_descriptor(&mut self, operand: Operand) -> Result<[Word; 4], Error> {
        let mut words = [0; 4];
        for (index, word) in words.iter_mut().enumerate() {
            let at = self.next_operand(operand, index as u8)?;
            *word = self.read(at)?;
        }
        Ok(words)
    }

    /// `base + offset`, `offset` an unsigned word.
    pub fn add_to_address(
        &mut self,
        (low, high): (Word, Word),
        offset: Word,
    ) -> Result<(Word, Word), Error> {
        let (sum, carry) = self.add_carry(low, offset)?;
        let high = self.uop(Op::IAdd, high, carry)?;
        Ok((sum, high))
    }
}
