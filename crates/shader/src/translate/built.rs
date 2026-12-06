//! V#s that a program builds in its scalar registers. GTA VI's vertex programs take a 64-bit
//! pointer-and-size from two user words and make a V# from it with shifts, masks and
//! constants. Each word is followed back through the values the program computed; when every
//! one comes from the draw's user data, its tables and constants alone, the draw works the V#
//! out (`CompiledShader::built_descriptors`) and binds what it describes.

use std::collections::{HashMap, HashSet};

use super::Translator;
use crate::constants::{BUFFER_DESCRIPTOR_DWORDS, FIELD_RESOURCE};
use crate::model::{
    Error, Generation, Instruction, Operand, ValueId, ValueKind, ValueType, WordPath,
};

/// Where a buffer's V# comes from.
#[derive(Clone, Debug)]
pub(super) enum Descriptor {
    /// Consecutive draw-call words, named by the first.
    Words(WordPath),
    /// The values the program built its words from.
    Built([ValueId; BUFFER_DESCRIPTOR_DWORDS]),
}

impl Translator<'_> {
    /// Whether the draw can work `id` out before the program runs (`DrawValues` evaluates
    /// exactly these kinds): constants, user data, table words and scalar arithmetic on them.
    pub(super) fn draw_known(&self, id: ValueId) -> bool {
        let mut open = vec![id];
        let mut seen = HashSet::new();
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(value) = self.program.values.get(id.0 as usize) else {
                return false;
            };
            match &value.kind {
                ValueKind::Constant(_)
                | ValueKind::Flag(_)
                | ValueKind::UserData(_)
                | ValueKind::TableWord(_) => {}
                // A constant buffer's word, through a V# of draw words (`DrawValues` reads it).
                ValueKind::BufferWord { buffer, dword } => {
                    let words = self.program.values.get(buffer.0 as usize);
                    if !words.is_some_and(|it| matches!(it.kind, ValueKind::Buffer { .. })) {
                        return false;
                    }
                    open.push(*dword);
                }
                ValueKind::PointerWord { .. }
                | ValueKind::Unary { .. }
                | ValueKind::Binary { .. }
                | ValueKind::Compare { .. }
                | ValueKind::Logic { .. }
                | ValueKind::LogicNot { .. }
                | ValueKind::Select { .. } => open.extend(value.kind.operands()),
                _ => return false,
            }
        }
        true
    }

    /// The buffer whose V# is in the four SGPRs from `operand`: draw-call words when they are
    /// that, otherwise the values the program built them from, when the draw can know those.
    pub(super) fn any_buffer(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<(ValueId, Descriptor), Error> {
        let refused = match self.buffer_resource(instruction, operand) {
            Ok((buffer, first)) => return Ok((buffer, Descriptor::Words(first))),
            Err(error) => error,
        };
        let descriptor = self.built(instruction, operand, refused)?;
        let kind = ValueKind::BuiltBuffer { descriptor };
        let buffer = self.resource(ValueType::Buffer, kind)?;
        Ok((buffer, Descriptor::Built(descriptor)))
    }

    /// What a scalar register shows here when its last writes ran in blocks this one lies
    /// inside: the value written. The scalar unit writes for the whole wave whenever it runs a
    /// block, so a lane in this block passed through the write; the older value is for lanes
    /// that never reached it, and those never reach this block either.
    pub(super) fn scalar_seen(&self, mut id: ValueId) -> ValueId {
        while let Some(ValueKind::Select {
            condition, if_true, ..
        }) = self
            .program
            .values
            .get(id.0 as usize)
            .map(|value| &value.kind)
        {
            let implied = |this: &Self| this.implies_through_loops(this.active, *condition);
            if !self.implies(self.active, *condition) && !implied(self) {
                break;
            }
            id = *if_true;
        }
        id
    }

    /// `id` as a lane in this block sees it: `scalar_seen` through the scalar arithmetic and
    /// constant-buffer loads the draw evaluates (an offset loaded and shifted in this block).
    /// Such a lane ran each of those writes before the reads that followed them.
    fn seen_words(
        &mut self,
        id: ValueId,
        memo: &mut HashMap<ValueId, ValueId>,
    ) -> Result<ValueId, Error> {
        let id = self.scalar_seen(id);
        if let Some(found) = memo.get(&id) {
            return Ok(*found);
        }
        let value = self.program.value(id)?.clone();
        let kind = match value.kind {
            ValueKind::Unary { op, value: inner } => ValueKind::Unary {
                op,
                value: self.seen_words(inner, memo)?,
            },
            ValueKind::Binary { op, left, right } => ValueKind::Binary {
                op,
                left: self.seen_words(left, memo)?,
                right: self.seen_words(right, memo)?,
            },
            ValueKind::BufferWord { buffer, dword } => ValueKind::BufferWord {
                buffer,
                dword: self.seen_words(dword, memo)?,
            },
            _ => value.kind.clone(),
        };
        let seen = match kind == value.kind {
            true => id,
            false => self.program.add_value(value.ty, kind)?,
        };
        memo.insert(id, seen);
        Ok(seen)
    }

    /// The values of the `N` SGPRs from `operand`, when the draw can know each one; otherwise
    /// `refused` with the word that it can't. Only the PS5's renderer binds them, so a gfx7
    /// program keeps its refusal. A T# loaded from a constant buffer at an offset the draw
    /// knows is one of these.
    pub(super) fn built<const N: usize>(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        refused: Error,
    ) -> Result<[ValueId; N], Error> {
        match self.built_values(instruction, operand)? {
            Some(descriptor) => self.draw_knows(instruction, operand, refused, descriptor),
            None => Err(refused),
        }
    }

    /// The values the `N` SGPRs from `operand` hold as this block sees them; `None` for a
    /// gfx7 program, or when a register holds nothing written (the draw-word refusal says
    /// more then).
    pub(super) fn built_values<const N: usize>(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<Option<[ValueId; N]>, Error> {
        let (Operand::Sgpr(base), Generation::Gfx10) = (operand, self.binary.generation) else {
            return Ok(None);
        };
        let mut descriptor = [ValueId(0); N];
        for (index, slot) in (0u8..).zip(&mut descriptor) {
            let register = Operand::Sgpr(base.saturating_add(index));
            match self.read(instruction, register) {
                Ok(value) => *slot = self.seen_words(value, &mut HashMap::new())?,
                Err(_) => return Ok(None),
            }
        }
        Ok(Some(descriptor))
    }

    /// `descriptor` when the draw can work out each word, else `refused` and the word it can't.
    pub(super) fn draw_knows<const N: usize>(
        &self,
        instruction: &Instruction,
        operand: Operand,
        refused: Error,
        descriptor: [ValueId; N],
    ) -> Result<[ValueId; N], Error> {
        if let Some(unknown) = descriptor.iter().position(|id| !self.draw_known(*id)) {
            let reason = format!(
                "{refused}; and word {unknown} of the descriptor built in {operand:?} depends \
                 on more than the draw's words and constants"
            );
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        Ok(descriptor)
    }
}
