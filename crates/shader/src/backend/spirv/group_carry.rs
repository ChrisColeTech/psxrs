//! The values a cut's first half carries to its second (`group_memory.rs`, `passes/cut.rs`):
//! value `k` of thread `t` at the group's `dwords + k · threads + t`, a lane bit as 0 or 1.

use rspirv::spirv::{Op, Word};

use super::{Emitter, Half, backend_error};
use crate::model::{Error, ValueId, ValueType};

impl Emitter<'_> {
    /// The pointer to carried value `k` of this thread.
    fn carried_place(&mut self, k: u32) -> Result<Word, Error> {
        let missing = || Error::Spirv("a cut half with no group-memory buffer".into());
        let [buffer, base, thread] = self.group_buffer.ok_or_else(missing)?;
        let dwords = self.shared.map_or(0, |it| it.2);
        let word = self.types.word;
        let offset = k
            .saturating_mul(self.group_threads())
            .saturating_add(dwords);
        let offset = self.builder.constant_bit32(word, offset);
        let place = self.instruction(Op::IAdd, word, &[base, offset])?;
        let place = self.instruction(Op::IAdd, word, &[place, thread])?;
        let (_, stored) = self.buffer_types();
        let zero = self.builder.constant_bit32(word, 0);
        let chain = self
            .builder
            .access_chain(stored, None, buffer, [zero, place]);
        chain.map_err(backend_error)
    }

    /// In a second half, value `index` loaded from the buffer if the first half carries it;
    /// false if it does not.
    pub(super) fn carried_value(&mut self, index: usize) -> Result<bool, Error> {
        let Some((Half::Second, _, carried)) = self.half else {
            return Ok(false);
        };
        let Some(k) = carried.iter().position(|it| *it as usize == index) else {
            return Ok(false);
        };
        let place = self.carried_place(k as u32)?;
        let word = self.types.word;
        let loaded = (self.builder.load(word, None, place, None, [])).map_err(backend_error)?;
        let value = match self.program.values.get(index).map(|it| it.ty) {
            Some(ValueType::Bool) => {
                let (boolean, zero) = (self.boolean(), self.builder.constant_bit32(word, 0));
                self.instruction(Op::INotEqual, boolean, &[loaded, zero])?
            }
            _ => loaded,
        };
        self.ids[index] = Some(value);
        Ok(true)
    }

    /// In a first half, stores each carried value made since the last call, so that none is
    /// held to the end (a value in a loop is stored each turn; the last turn's stays). With
    /// `all`, a value not made is an error.
    pub(super) fn store_carried(&mut self, all: bool) -> Result<(), Error> {
        let Some((Half::First, _, carried)) = self.half else {
            return Ok(());
        };
        let word = self.types.word;
        for (k, value) in carried.iter().enumerate() {
            let made = self.ids.get(*value as usize).copied().flatten();
            if self.carried_out.get(k) != Some(&false) || (made.is_none() && !all) {
                continue;
            }
            if let Some(out) = self.carried_out.get_mut(k) {
                *out = true;
            }
            let id = self.id(ValueId(*value))?;
            let stored = match self.program.values.get(*value as usize).map(|it| it.ty) {
                Some(ValueType::Bool) => {
                    let one = self.builder.constant_bit32(word, 1);
                    let zero = self.builder.constant_bit32(word, 0);
                    self.instruction(Op::Select, word, &[id, one, zero])?
                }
                _ => id,
            };
            let place = self.carried_place(k as u32)?;
            (self.builder.store(place, stored, None, [])).map_err(backend_error)?;
        }
        Ok(())
    }
}
