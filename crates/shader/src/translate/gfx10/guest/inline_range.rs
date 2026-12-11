//! A dword access through a draw's V# whose address is made of more than the dispatch's words
//! and the thread's numbers (a value another thread stored, a word of shared memory: GTA VI's
//! `c7982181` loads and stores at addresses it reads from shared memory). The dispatch's check
//! can't place such an access, so the module places it: the V#'s range rule is worked out here
//! at run time, from the V#'s own words, and an access outside it reads 0 or is dropped, as the
//! console does. The binding is the V#'s whole memory, so nothing outside it can be touched.
//!
//! Reference-matched, as `buffer_vector.rs` (rps5e `interp/buffer.rs` `buffer_in_bounds`): the
//! rule is `OOB_SELECT`'s (`in_range_at`). **Assumption (ours):** an access the V# rule calls in
//! range but whose address passes the V#'s memory (its scalar offset made it so) is dropped too:
//! the binding can't hold it. No title is known to make one.

use super::buffer_vector::Access;
use crate::constants::gfx10::{V_RANGE_SHIFT, V_TWO_BITS};
use crate::constants::{COMPARE_NOT_EQUAL, DWORD_BYTES};
use crate::model::{
    BinaryOp as Op, BufferControl, Domain, Error, Generation, Instruction, Operand, ShaderStage,
    ValueId, ValueKind,
};
use crate::translate::Translator;
use crate::translate::built::Descriptor;

const DWORD: u32 = DWORD_BYTES as u32;
/// The range check that counts bytes whatever the stride.
const BYTES: u32 = 3;

impl Translator<'_> {
    /// The V# range rule of a dword access at `byte` (and `step` bytes on), as a value, when the
    /// access is in a gfx10 dispatch and its address can't be placed by the dispatch's check;
    /// `None` when it can, and the check proves it.
    pub(in crate::translate) fn inline_inside(
        &mut self,
        instruction: &Instruction,
        control: BufferControl,
        (descriptor, byte): (&Descriptor, ValueId),
        step: u32,
    ) -> Result<Option<ValueId>, Error> {
        let dispatch = self.binary.stage == ShaderStage::Compute;
        if !dispatch || self.binary.generation != Generation::Gfx10 {
            return Ok(None);
        }
        if !self.is_data(byte) {
            return Ok(None);
        }
        let words = self.descriptor_words(descriptor)?;
        let zero = self.constant(0)?;
        let Operand::Vgpr(mut register) = instruction.sources[0] else {
            return Err(self.untranslated(instruction));
        };
        let mut index = zero;
        if control.index_enable {
            index = self.read(instruction, Operand::Vgpr(register))?;
            register = register.wrapping_add(1);
        }
        let mut offset = self.constant(u32::from(control.offset))?;
        if control.offset_enable {
            let vgpr = self.read(instruction, Operand::Vgpr(register))?;
            offset = self.binary(Op::Add, vgpr, offset)?;
        }
        let soffset = match instruction.sources[2] {
            Operand::Constant(0) => zero,
            other => self.read(instruction, other)?,
        };
        let [_, high, records, control_word] = words;
        let stride = self.stride_of(high)?;
        let select = self.with(Op::ShiftRightLogical, control_word, V_RANGE_SHIFT)?;
        let select = self.with(Op::And, select, V_TWO_BITS)?;
        let access = Access {
            words,
            index,
            stride,
            records,
            soffset,
            select,
            offset,
            relative: zero,
            base: (zero, zero),
        };
        let at = self.with(Op::Add, offset, step)?;
        let rule = self.in_range_at(&access, at, DWORD)?;
        let size = self.binding_size(&access)?;
        let held = self.fits_size(byte, size)?;
        self.and(rule, held).map(Some)
    }

    /// Dword `dword` of `buffer` where `inside`, else 0, read from the binding's first dword
    /// out of range, as `scalar_word` does; with no `inside` (`inline_inside`), where the lane
    /// runs (`guarded_word`).
    pub(in crate::translate) fn range_checked_word(
        &mut self,
        buffer: ValueId,
        dword: ValueId,
        inside: Option<ValueId>,
    ) -> Result<ValueId, Error> {
        let Some(inside) = inside else {
            return self.guarded_word(ValueKind::BufferWord { buffer, dword });
        };
        let zero = self.constant(0)?;
        let read = self.select(inside, dword, zero)?;
        self.program.range_checked.push(read);
        let word = self.word(ValueKind::BufferWord {
            buffer,
            dword: read,
        })?;
        self.select(inside, word, zero)
    }

    /// The V#'s four words as values, which the draw knows.
    fn descriptor_words(&mut self, descriptor: &Descriptor) -> Result<[ValueId; 4], Error> {
        match descriptor {
            Descriptor::Words(first) => {
                let mut words = [ValueId(0); 4];
                for (index, word) in (0..).zip(&mut words) {
                    let path = first.offset(index);
                    let path = path.ok_or_else(|| Error::InvalidIr(format!("no word {index}")))?;
                    *word = self.draw_value(path)?;
                }
                Ok(words)
            }
            Descriptor::Built(words) => Ok(*words),
        }
    }

    /// The V#'s memory in bytes: stride x records (a stride of 0 counts 1), or the records for
    /// range check 3. Its low word, and whether it has more than 32 bits.
    fn binding_size(&mut self, access: &Access) -> Result<(ValueId, ValueId), Error> {
        let (zero, one) = (self.constant(0)?, self.constant(1)?);
        let none = self.compare_values(
            Domain::Unsigned,
            super::super::COMPARE_EQUAL,
            access.stride,
            zero,
        )?;
        let strided = self.select(none, one, access.stride)?;
        let bytes = self.constant(BYTES)?;
        let counts = self.compare_values(
            Domain::Unsigned,
            super::super::COMPARE_EQUAL,
            access.select,
            bytes,
        )?;
        let unit = self.select(counts, one, strided)?;
        let low = self.binary(Op::Multiply, access.records, unit)?;
        let high = self.binary(Op::MultiplyHighUnsigned, access.records, unit)?;
        let wide = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, high, zero)?;
        Ok((low, wide))
    }

    /// Whether a dword at `byte` is inside `size`.
    fn fits_size(
        &mut self,
        byte: ValueId,
        (low, wide): (ValueId, ValueId),
    ) -> Result<ValueId, Error> {
        let fits = self.fits(byte, low)?;
        // With more than 32 bits of memory only the address's own wrap can leave it.
        let last = self.constant(u32::MAX - DWORD + 1)?;
        let before =
            self.compare_values(Domain::Unsigned, crate::constants::COMPARE_LESS, byte, last)?;
        let before = self.and(wide, before)?;
        self.or(fits, before)
    }
}
