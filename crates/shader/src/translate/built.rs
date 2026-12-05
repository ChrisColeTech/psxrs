//! V#s that a program builds in its scalar registers. GTA VI's vertex programs take a 64-bit
//! pointer-and-size from two user words and make a V# from it with shifts, masks and
//! constants. Each word is followed back through the values the program computed; when every
//! one comes from the draw's user data, its tables and constants alone, the draw works the V#
//! out (`CompiledShader::built_descriptors`) and binds what it describes.

use std::collections::HashSet;

use super::Translator;
use crate::constants::{BUFFER_DESCRIPTOR_DWORDS, FIELD_RESOURCE, SAMPLER_DESCRIPTOR_DWORDS};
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

    /// The S# in the four SGPRs from `operand`, as `any_buffer` finds a V#.
    pub(super) fn any_sampler(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        let kind = match self.descriptor(instruction, operand, SAMPLER_DESCRIPTOR_DWORDS) {
            Ok(descriptor) => ValueKind::Sampler { descriptor },
            Err(refused) => ValueKind::BuiltSampler {
                descriptor: self.built(instruction, operand, refused)?,
            },
        };
        self.resource(ValueType::Sampler, kind)
    }

    /// The values of the four SGPRs from `operand`, when the draw can know each one; otherwise
    /// `refused` with the word that it can't. Only the PS5's renderer binds them, so a gfx7
    /// program keeps its refusal.
    fn built(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        refused: Error,
    ) -> Result<[ValueId; BUFFER_DESCRIPTOR_DWORDS], Error> {
        let (Operand::Sgpr(base), Generation::Gfx10) = (operand, self.binary.generation) else {
            return Err(refused);
        };
        let mut descriptor = [ValueId(0); BUFFER_DESCRIPTOR_DWORDS];
        for (index, slot) in (0u8..).zip(&mut descriptor) {
            let register = Operand::Sgpr(base.saturating_add(index));
            // A register nothing wrote has no value to follow: the draw-word refusal says more.
            match self.read(instruction, register) {
                Ok(value) => *slot = value,
                Err(_) => return Err(refused),
            }
        }
        if let Some(unknown) = descriptor.iter().position(|id| !self.draw_known(*id)) {
            let reason = format!(
                "{refused}; and word {unknown} of the V# built in {operand:?} depends on more \
                 than the draw's words and constants"
            );
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        Ok(descriptor)
    }
}
