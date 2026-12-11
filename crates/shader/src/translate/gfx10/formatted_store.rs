//! `buffer_store_format_*` in a dispatch: one element in the format its V# names. A dispatch
//! knows its user data when it compiles, so a V# there gives the format; the module records
//! the bits it was compiled for (`Program::requires`), and a dispatch whose V# has others gets
//! a module of its own. A V# in a table the user data points to is compiled for the words the
//! dispatch found there (`ShaderRegisters::store_formats`, words of 0 until it has looked) and
//! records them (`Program::built_formats`); the dispatch compiles again when its V# has others.
//! A V# built in registers (which the dispatch's check takes for no access) and one loaded at
//! run time (whose format no module can choose) are refused by name.
//!
//! The element is the format's components, each from its channel's register or 0 past the
//! store's channels, converted and packed (`pack.rs`); it is stored as dwords
//! (`translate/buffer_stores.rs`), with its record checked as any `idxen` store's. An element
//! under a dword (formats 1-19: 8, 16 and 8_8 bits) is two masked updates of its dword
//! (`part.rs`). The scaled number formats, the reserved numbers and swizzled addressing are
//! refused by number.

mod pack;
mod part;
mod small_float;

use crate::constants::BUFFER_DESCRIPTOR_DWORDS;
use crate::constants::gfx10::{FIELD_BUFFER, V_FORMAT_MASK, V_FORMAT_SHIFT, V_SWIZZLE};
use crate::model::gfx10::BufferFormat;
use crate::model::{
    BuiltFormat, Class, Error, Instruction, Operand, ShaderStage, UserWord, ValueKind,
};
use crate::translate::Translator;
/// The V#'s second word (swizzle) and fourth (format, selects, range, type).
const HIGH_WORD: u8 = 1;
const CONTROL_WORD: u8 = 3;

impl Translator<'_> {
    /// The user-data word a descriptor register holds as the dispatch started, if it is one.
    fn user_index(&self, register: u8) -> Option<usize> {
        match self.current(Operand::Sgpr(register)) {
            Some(ValueKind::UserData(index)) => Some(usize::from(*index)),
            _ => None,
        }
    }

    /// The V#'s second and fourth words the store is compiled for: user words, whose bits the
    /// module then requires, or the words the dispatch found for a V# built from values.
    pub(crate) fn store_words(
        &mut self,
        instruction: &Instruction,
        resource: u8,
    ) -> Result<(u32, u32), Error> {
        let high = self.user_index(resource.wrapping_add(HIGH_WORD));
        let control = self.user_index(resource.wrapping_add(CONTROL_WORD));
        if let (Some(high), Some(control)) = (high, control) {
            return self.user_words(instruction, high, control);
        }
        let operand = Operand::Sgpr(resource);
        let Ok(location) = self.descriptor(instruction, operand, BUFFER_DESCRIPTOR_DWORDS) else {
            let values = self.built_values::<4>(instruction, operand)?;
            let known = values.is_some_and(|it| it.iter().all(|id| self.draw_known(*id)));
            let reason = match known {
                true => {
                    "a formatted store's V# built in registers has no rule (a dispatch's \
                         check takes no such V#)"
                }
                false => {
                    "a formatted store's V# loaded at run time has no rule (no module \
                          can choose its format then)"
                }
            };
            return Err(self.error(instruction, FIELD_BUFFER, reason));
        };
        let formats = self.binary.registers.store_formats.iter();
        let given = formats
            .clone()
            .find(|(offset, _)| *offset == instruction.offset);
        let words = given.map_or([0; 2], |(_, words)| *words);
        let record = BuiltFormat {
            offset: instruction.offset,
            location,
            words,
        };
        if !self.program.built_formats.contains(&record) {
            self.program.built_formats.push(record);
        }
        Ok((words[0], words[1]))
    }

    /// The two user words, whose bits the module requires (`Program::requires`).
    fn user_words(
        &mut self,
        instruction: &Instruction,
        high_index: usize,
        control_index: usize,
    ) -> Result<(u32, u32), Error> {
        let user = &self.binary.registers.user_sgprs;
        for index in [high_index, control_index] {
            self.binary.registers.user_reads.note(index, 1);
        }
        let (Some(high), Some(control)) = (user.get(high_index), user.get(control_index)) else {
            return Err(self.error(instruction, FIELD_BUFFER, "no user word"));
        };
        let (high, control) = (*high, *control);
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
        Ok((high, control))
    }

    /// `half` is `Some(high)` for a D16 store (`formatted_half.rs`): `high` for `_hi_x`.
    pub(super) fn store_format(
        &mut self,
        instruction: &Instruction,
        channels: u8,
        half: Option<bool>,
    ) -> Result<(), Error> {
        let Operand::Sgpr(resource) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        if self.binary.stage != ShaderStage::Compute {
            let reason = "a formatted store outside a dispatch has no rule";
            return Err(self.error(instruction, FIELD_BUFFER, reason));
        }
        let (high, control) = self.store_words(instruction, resource)?;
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
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let values = match half {
            None => {
                let registers =
                    (0..channels).map(|channel| Operand::Vgpr(data.wrapping_add(channel)));
                let values: Result<Vec<_>, _> = registers
                    .map(|register| self.read(instruction, register))
                    .collect();
                values?
            }
            Some(high) => {
                let Some(format) = BufferFormat::of(number) else {
                    return Err(self.error(instruction, FIELD_BUFFER, refused()));
                };
                self.half_values(instruction, data, channels, high, format)?
            }
        };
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
        // An element under a dword shares it with other threads' (`part.rs`).
        let bytes = BufferFormat::of(number).map(|format| format.bytes());
        match (bytes, element.first()) {
            (Some(bytes @ 1..=2), Some(element)) => self.store_part(&dwords, *element, bytes as u8),
            _ => self.store_dwords(&dwords, &element),
        }
    }
}
