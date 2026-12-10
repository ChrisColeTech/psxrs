//! `ds_swizzle_b32`: a lane reads the register of another lane of its 2x2 pixel quad. One
//! invocation has no other lane to read, so the instruction is translated for what the
//! programs build with it: every real use broadcasts one lane of the quad to all four
//! (patterns 0x8000, 0x8055, 0x80aa) and subtracts the broadcast of lane 0 from the broadcast
//! of lane 1 or 2, which is the quad's one horizontal or vertical difference: a coarse
//! screen-space derivative (docs/waves/evidence/x7-swizzle-census.txt).

use super::Translator;
use crate::constants::opcodes::ds;
use crate::constants::{
    FIELD_OPCODE, FIELD_PATTERN, QUAD_BELOW_LANE, QUAD_LANE_BITS, QUAD_LANE_MASK, QUAD_LANES,
    QUAD_ORIGIN_LANE, QUAD_RIGHT_LANE, SWIZZLE_QUAD_MODE, SWIZZLE_QUAD_PATTERN,
};
use crate::model::{Control, Error, Instruction, ShaderStage, ValueId, ValueKind};

pub(super) fn has_translation(opcode: u16) -> bool {
    opcode == ds::DS_SWIZZLE_B32
}

/// The lane all four lanes of a quad read under `pattern`, when it is a quad permute that
/// reads one lane everywhere.
fn broadcast_lane(pattern: u16) -> Option<u8> {
    if pattern & SWIZZLE_QUAD_MODE == 0
        || pattern & !(SWIZZLE_QUAD_MODE | SWIZZLE_QUAD_PATTERN) != 0
    {
        return None;
    }
    let lane = |index: u16| (pattern >> (QUAD_LANE_BITS * index)) & QUAD_LANE_MASK;
    let first = lane(0);
    ((1..QUAD_LANES).all(|index| lane(index) == first)).then_some(first as u8)
}

impl Translator<'_> {
    /// The data-share class: the GDS append counter, a draw's per-invocation memory, and the
    /// pixel quad swizzle. A draw's LDS is each invocation's own (`shared.rs`); other shared
    /// memory is refused by name.
    pub(super) fn data_share(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if instruction.opcode == ds::DS_APPEND {
            return self.gds_append(instruction);
        }
        // A gfx7 draw keeps its LDS as one private array per invocation: a draw has no
        // group's LDS_SIZE, and the rows themselves are the gfx10 ones (`shared_ops.rs`). A
        // gfx7 dispatch's LDS is its group's `Workgroup` memory, as a gfx10 dispatch's is:
        // gfx7 numbers these rows as gfx10 does (Sea Islands ISA, DS opcodes).
        let rows = self.draw_shared() || self.binary.stage == ShaderStage::Compute;
        if rows && super::gfx10::shared_rows::has_rule(instruction.opcode) {
            return self.data_share_row(instruction, instruction.opcode);
        }
        if !has_translation(instruction.opcode) {
            return Err(self.untranslated(instruction));
        }
        if self.binary.stage != ShaderStage::Pixel {
            let reason = "a quad read outside a pixel shader is not translated";
            return Err(self.error(instruction, FIELD_OPCODE, reason));
        }
        let pattern = match instruction.control {
            Control::Immediate(pattern) => pattern,
            _ => 0,
        };
        let Some(lane) = broadcast_lane(pattern) else {
            let reason = format!(
                "pattern 0x{pattern:04x} is not a broadcast of one quad lane; not translated"
            );
            return Err(self.error(instruction, FIELD_PATTERN, reason));
        };
        let value = self.read(instruction, instruction.sources[0])?;
        // A register nothing wrote holds nothing for the lanes this write skips. It is given
        // 0 there, so that the broadcast is known to be only where the lane was on and a
        // later write under the same predicate leaves no trace of it.
        if self.current(instruction.destination).is_none() {
            let nothing = self.constant(0)?;
            self.write(instruction, instruction.destination, nothing)?;
        }
        let result = self.word(ValueKind::QuadLane { value, lane })?;
        self.write(instruction, instruction.destination, result)
    }

    fn quad_lane(&self, id: ValueId) -> Result<Option<(ValueId, u8)>, Error> {
        Ok(match self.program.value(id)?.kind {
            ValueKind::QuadLane { value, lane } => Some((value, lane)),
            _ => None,
        })
    }

    /// `left - right` as floats when both are broadcasts of one value: the neighbour to the
    /// right or below minus the quad's first pixel is the quad's difference. A broadcast
    /// written under a predicate is read as itself where the subtraction's predicate implies
    /// that one (`access.rs`). Any other pair is left to the caller (and a broadcast that
    /// stays live is refused by the backend).
    pub(super) fn quad_difference(
        &mut self,
        left: ValueId,
        right: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let (Some((value, lane)), Some((other, QUAD_ORIGIN_LANE))) =
            (self.quad_lane(left)?, self.quad_lane(right)?)
        else {
            return Ok(None);
        };
        let vertical = match lane {
            QUAD_RIGHT_LANE => false,
            QUAD_BELOW_LANE => true,
            _ => return Ok(None),
        };
        if value != other {
            return Ok(None);
        }
        let kind = ValueKind::QuadDifference { value, vertical };
        self.word(kind).map(Some)
    }
}
