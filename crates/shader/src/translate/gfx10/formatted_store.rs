//! `buffer_store_format_*` in a dispatch: one element in the format its V# names. A dispatch
//! knows its user data when it compiles, so a V# there gives the format; the module records
//! the bits it was compiled for (`Program::requires`), and a dispatch whose V# has others gets
//! a module of its own.
//!
//! The element is the format's components, each from its channel's register or 0 past the
//! store's channels, converted and packed (`pack.rs`); it is stored as dwords
//! (`translate/buffer_stores.rs`), with its record checked as any `idxen` store's. An element
//! under a dword (formats 1-19: 8, 16 and 8_8 bits), the scaled number formats, the reserved
//! numbers and swizzled addressing are refused by number.

mod pack;
mod small_float;

use crate::constants::gfx10::{FIELD_BUFFER, V_FORMAT_MASK, V_FORMAT_SHIFT, V_SWIZZLE};
use crate::model::gfx10::BufferFormat;
use crate::model::{Class, Error, Instruction, Operand, ShaderStage, UserWord, ValueKind};
use crate::translate::Translator;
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
        let refused = || {
            format!(
                "format {number} (V# words {high:08x}, {control:08x}) has no rule for a store \
                 of {channels} channels"
            )
        };
        if high & V_SWIZZLE != 0 {
            return Err(self.error(instruction, FIELD_BUFFER, refused()));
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
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let registers = (0..channels).map(|channel| Operand::Vgpr(data.wrapping_add(channel)));
        let values: Result<Vec<_>, _> = registers
            .map(|register| self.read(instruction, register))
            .collect();
        let values = values?;
        // An invalid format (0) stores the registers as dwords (reference-matched: rps5e
        // `memory.rs` `format_store`); a known one its element (`pack.rs`).
        let element = match BufferFormat::of(number) {
            None if number == 0 => Some(values),
            None => None,
            Some(format) => self.packed_element(format, &values)?,
        };
        let Some(element) = element else {
            return Err(self.error(instruction, FIELD_BUFFER, refused()));
        };
        let mut dwords = *instruction;
        dwords.class = Class::Mubuf;
        self.store_dwords(&dwords, &element)
    }
}
