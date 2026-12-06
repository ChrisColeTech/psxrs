//! The S# of an `_a` sample (`model::image_form::unadjusted`): word 3's reserved bits, 12 to
//! 29, change nothing in the sample, so a program may put anything there. GTA VI's pixel
//! programs put the wave's quads there (`s_quadmask_b64` of a lane mask, shifted left 12),
//! which no lane can compute and the draw can't know. The word is followed back through ORs
//! for the parts that may set only reserved bits; those parts are dropped, and a word that
//! is all such parts is 0 (AnyPS5 `ResourceTracker.cpp:302-335`, reference-matched).

use crate::constants::SAMPLER_DESCRIPTOR_DWORDS;
use crate::model::{BinaryOp, Error, Instruction, Operand, ValueId, ValueKind, ValueType};
use crate::translate::Translator;

/// Word 3's bits that an `_a` sample ignores.
const RESERVED: u32 = 0x3fff_f000;
/// The bits `s_quadmask` of a lane mask may set: one per quad of 64 lanes.
const WAVE_QUAD_BITS: u32 = 0xffff;
/// How far `possible_bits` follows a value's operands.
const DEPTH: u32 = 8;
/// The S#'s word with the border colour and the reserved bits.
const WORD: usize = 3;
/// The bytes of one S#, as a shift.
const SAMPLER_ENTRY_SHIFT: u32 = 4;

impl Translator<'_> {
    /// The bits `id` may set: a superset, every bit where it can't tell.
    fn possible_bits(&self, id: ValueId, depth: u32) -> u32 {
        let Some(kind) = self.kind_of(id).filter(|_| depth > 0) else {
            return u32::MAX;
        };
        let bits = |id: &ValueId| self.possible_bits(*id, depth - 1);
        let amount = |id: &ValueId| match self.kind_of(*id) {
            Some(ValueKind::Constant(amount)) if *amount < u32::BITS => Some(*amount),
            _ => None,
        };
        match kind {
            ValueKind::Constant(value) => *value,
            ValueKind::WaveQuads { .. } => WAVE_QUAD_BITS,
            ValueKind::Binary { op, left, right } => match (op, amount(right)) {
                (BinaryOp::And, _) => bits(left) & bits(right),
                (BinaryOp::Or | BinaryOp::Xor, _) => bits(left) | bits(right),
                (BinaryOp::ShiftLeft, Some(amount)) => bits(left) << amount,
                (BinaryOp::ShiftRightLogical, Some(amount)) => bits(left) >> amount,
                _ => u32::MAX,
            },
            ValueKind::Select {
                if_true, if_false, ..
            } => bits(if_true) | bits(if_false),
            _ => u32::MAX,
        }
    }

    /// `word` without the parts that may set only reserved bits.
    fn without_reserved(&mut self, mut word: ValueId) -> Result<ValueId, Error> {
        let reserved = |this: &Self, id: ValueId| this.possible_bits(id, DEPTH) & !RESERVED == 0;
        loop {
            if reserved(self, word) {
                return self.constant(0);
            }
            let Some(ValueKind::Binary {
                op: BinaryOp::Or,
                left,
                right,
            }) = self.kind_of(word).cloned()
            else {
                return Ok(word);
            };
            word = match (reserved(self, left), reserved(self, right)) {
                (true, _) => right,
                (_, true) => left,
                _ => return Ok(word),
            };
        }
    }

    /// The S# in the four SGPRs from `operand`: draw-call words when they are that, otherwise
    /// the values the program built them from (`built`), word 3 without its reserved bits
    /// when the sample is an `_a` one.
    pub(in crate::translate::gfx10) fn any_sampler(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        adjusted: bool,
    ) -> Result<ValueId, Error> {
        let refused = match self.descriptor(instruction, operand, SAMPLER_DESCRIPTOR_DWORDS) {
            Ok(descriptor) => {
                return self.resource(ValueType::Sampler, ValueKind::Sampler { descriptor });
            }
            Err(refused) => refused,
        };
        let Some(mut words) = self.built_values(instruction, operand)? else {
            return Err(refused);
        };
        if adjusted {
            words[WORD] = self.without_reserved(words[WORD])?;
        }
        let descriptor = match self.draw_knows(instruction, operand, refused, words) {
            Ok(descriptor) => descriptor,
            // An S# each lane picks from a bindless table, as a T# is (`table_image.rs`):
            // 16 bytes an entry.
            Err(error) => match self.table_index(&words, SAMPLER_ENTRY_SHIFT)? {
                Some((table, index)) => {
                    let kind = ValueKind::TableSampler(table, index);
                    return self.resource(ValueType::Sampler, kind);
                }
                None => return Err(error),
            },
        };
        self.resource(ValueType::Sampler, ValueKind::BuiltSampler { descriptor })
    }
}
