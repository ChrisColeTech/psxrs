//! `buffer_store_format_*` in a dispatch: one element in the format its V# names. A dispatch
//! knows its user data when it compiles, so a V# there gives the format; the module records
//! the bits it was compiled for (`Program::requires`), and a dispatch whose V# has others gets
//! a module of its own.
//!
//! A format whose components are all 32 bits stores the register's bits as they are, in
//! integers and floats alike: the store is the dword store of as many dwords
//! (`translate/buffers.rs`), with its record checked as any `idxen` store's. Every other
//! format, and a store of other than all of the format's components, is refused by number.

use crate::constants::gfx10::{FIELD_BUFFER, V_FORMAT_MASK, V_FORMAT_SHIFT, V_SWIZZLE};
use crate::constants::opcodes::mubuf;
use crate::model::gfx10::BufferFormat;
use crate::model::{Class, Error, Instruction, Operand, ShaderStage, UserWord, ValueKind};
use crate::translate::Translator;

const WORD_BITS: u8 = 32;
const DWORD_STORES: [u16; 4] = [
    mubuf::BUFFER_STORE_DWORD,
    mubuf::BUFFER_STORE_DWORDX2,
    mubuf::BUFFER_STORE_DWORDX3,
    mubuf::BUFFER_STORE_DWORDX4,
];
/// The V#'s second word (swizzle) and fourth (format, selects, range, type).
const HIGH_WORD: u8 = 1;
const CONTROL_WORD: u8 = 3;

impl Translator<'_> {
    /// The user-data word a descriptor register holds as the dispatch started.
    fn user_word(&self, instruction: &Instruction, register: u8) -> Result<(usize, u32), Error> {
        let index = match self.current(Operand::Sgpr(register)) {
            Some(ValueKind::UserData(index)) => usize::from(*index),
            _ => {
                let reason = "a formatted store's V# that isn't in user data has no rule";
                return Err(self.error(instruction, FIELD_BUFFER, reason));
            }
        };
        let value = self.binary.registers.user_sgprs.get(index).copied();
        let value = value.ok_or_else(|| self.error(instruction, FIELD_BUFFER, "no user word"))?;
        Ok((index, value))
    }

    pub(super) fn formatted_store(
        &mut self,
        instruction: &Instruction,
        channels: u8,
    ) -> Result<(), Error> {
        let Operand::Sgpr(resource) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        if self.binary.stage != ShaderStage::Compute {
            let reason = "a formatted store outside a dispatch has no rule";
            return Err(self.error(instruction, FIELD_BUFFER, reason));
        }
        let (high_index, high) = self.user_word(instruction, resource + HIGH_WORD)?;
        let (control_index, control) = self.user_word(instruction, resource + CONTROL_WORD)?;
        let number = control >> V_FORMAT_SHIFT & V_FORMAT_MASK;
        let whole = BufferFormat::of(number).filter(|format| {
            format.widths.len() == usize::from(channels)
                && format.widths.iter().all(|width| *width == WORD_BITS)
        });
        if high & V_SWIZZLE != 0 || whole.is_none() {
            let reason = format!(
                "format {number} (V# words {high:08x}, {control:08x}) has no rule for a store \
                 of {channels} channels"
            );
            return Err(self.error(instruction, FIELD_BUFFER, reason));
        }
        let requires = [
            UserWord {
                index: high_index,
                mask: V_SWIZZLE,
                value: 0,
            },
            UserWord {
                index: control_index,
                mask: u32::MAX,
                value: control,
            },
        ];
        for word in requires {
            if !self.program.requires.contains(&word) {
                self.program.requires.push(word);
            }
        }
        let mut dwords = *instruction;
        dwords.class = Class::Mubuf;
        dwords.opcode = DWORD_STORES[usize::from(channels) - 1];
        self.buffer(&dwords)
    }
}
