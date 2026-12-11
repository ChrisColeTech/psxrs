//! gfx10 DPP16: the first source is another lane's register (ISA text, "DPP16"; rps5e
//! `translate/operand.rs` `dpp_target`, `dpp_read`, `dpp_write_condition`).
//!
//! **Which lane.** The pattern names, for each lane, a lane of its own row of 16 (or of its
//! quad of 4): `quad_perm`, `row_shl`/`row_shr` (out of the row is out of bounds), `row_ror`,
//! the mirrors, `row_share` and `row_xmask`. No pattern leaves a row, so none leaves the 32
//! lanes it sits in.
//!
//! **Out of bounds, or off.** A source past the row is out of bounds; without `fi` so is a
//! source lane that is off. Such a lane reads 0 and writes with `bound_ctrl`, and keeps its
//! destination without it. Lanes outside `row_mask` or `bank_mask` keep theirs too
//! (`dpp_write.rs`).
//!
//! **On the device.** The module reads the other lane with `OpGroupNonUniformShuffle` in the
//! device's subgroup, by `SubgroupLocalInvocationId`. That is exact when the wave's lanes
//! are the subgroup's invocations in order, 32 at a time:
//!
//! - compute: a wave is `size` consecutive threads of the group (`wave.rs`), and a device
//!   subgroup of 32 (or a multiple) is 32 consecutive threads of a group whose size is a
//!   multiple of 32, so a wave of 32 is one subgroup and a wave of 64 two halves; every
//!   pattern stays inside them. The group must not end early (`ends_inside_group`): a thread
//!   the dispatch doesn't have has returned and can't be read.
//! - pixel: only `quad_perm`. Vulkan's quad of a fragment subgroup is the 2x2 pixel quad,
//!   invocation `n & 3` being top left, top right, bottom left, bottom right, as the
//!   console's quad lanes are; where quads sit in the wave isn't known, so no other pattern.
//! - vertex: none (how vertices fill a wave isn't known).
//!
//! Every invocation must compute the read together: values are emitted outside branches
//! (`backend/spirv/loops.rs`), and a loop that holds one must turn as often everywhere.

use super::Translator;
use crate::constants::gfx10::{
    DPP_QUAD_LAST, DPP_ROW_HALF_MIRROR, DPP_ROW_MIRROR, DPP_ROW_ROR, DPP_ROW_SHARE, DPP_ROW_SHL,
    DPP_ROW_SHR, DPP_ROW_XMASK, FIELD_DPP,
};
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL, WAVE32_LANES};
use crate::model::{
    BinaryOp as Op, Domain, Error, Input, Instruction, ShaderStage, ValueId, ValueKind,
};

/// Lanes in a row, in a quad, and in half a row (the half mirror).
const ROW: u32 = 16;
const QUAD: u32 = 4;
const HALF_ROW: u32 = 8;
/// The low four bits of a pattern: its amount.
const AMOUNT: u16 = 0xf;
/// Two bits per lane of a quad in `quad_perm`: the place shifted by one, then masked.
const QUAD_PLACE_SHIFT: u32 = 1;
const QUAD_MASK: u32 = 3;

impl Translator<'_> {
    /// Refuses a read of another lane where the module can't make it exactly, and makes every
    /// loop around it one that must turn as often in every thread.
    pub(super) fn lanes_together(
        &mut self,
        instruction: &Instruction,
        quad: bool,
    ) -> Result<(), Error> {
        self.lanes_together_ending(instruction, quad, false)
    }

    /// `lanes_together`, where `ended_ok` says a thread the dispatch doesn't have may be left
    /// out: such a thread returns at the module's start (`backend/spirv/threads.rs`), so it
    /// takes no part in a subgroup operation, as its lane isn't in the console's wave. That
    /// holds for a subgroup operation alone (a wave of 32's ballot): the barriers of a wave
    /// of 64's exchange need every thread of the group.
    pub(super) fn lanes_together_ending(
        &mut self,
        instruction: &Instruction,
        quad: bool,
        ended_ok: bool,
    ) -> Result<(), Error> {
        self.lanes_laid_out_ending(instruction, quad, ended_ok)?;
        // A gfx7 dispatch's loops diverge per invocation, as shadPS4's do: a read inside one
        // is its subgroup's (docs/waves/L1-GFX7.md Â§5, `backend/spirv/wave_first.rs`).
        if self.gfx7_dispatch() {
            return Ok(());
        }
        let reason = "a read of another lane in a loop that may turn more often in some threads";
        self.frames
            .iter_mut()
            .for_each(|frame| frame.together = Some(reason));
        Ok(())
    }

    /// Refuses a read of another lane where the device's subgroup isn't the wave, lane for
    /// invocation (the module's doc).
    pub(super) fn lanes_laid_out(
        &self,
        instruction: &Instruction,
        quad: bool,
    ) -> Result<(), Error> {
        self.lanes_laid_out_ending(instruction, quad, false)
    }

    fn lanes_laid_out_ending(
        &self,
        instruction: &Instruction,
        quad: bool,
        ended_ok: bool,
    ) -> Result<(), Error> {
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let ends_early = self.binary.registers.dispatch;
        let reason = match self.binary.stage {
            ShaderStage::Vertex => Some("a read of another lane in a vertex program has no rule"),
            ShaderStage::Pixel if !quad => {
                Some("a pixel program's read of a lane outside its quad has no rule")
            }
            ShaderStage::Compute | ShaderStage::Mesh if !threads.is_multiple_of(WAVE32_LANES) => {
                Some("a read of another lane in a group that isn't whole subgroups of 32")
            }
            ShaderStage::Compute
                if !ended_ok && ends_early.is_some_and(|entry| entry.ends_inside_group) =>
            {
                Some("a read of another lane in a dispatch that may end inside a group")
            }
            ShaderStage::Pixel | ShaderStage::Compute | ShaderStage::Mesh => None,
        };
        match reason {
            Some(reason) => Err(self.error(instruction, FIELD_DPP, reason)),
            None => Ok(()),
        }
    }

    /// `value` as subgroup invocation `lane` has it.
    pub(super) fn shuffle(&mut self, value: ValueId, lane: ValueId) -> Result<ValueId, Error> {
        self.word(ValueKind::Shuffle { value, lane })
    }

    /// This invocation's number in its subgroup.
    pub(super) fn subgroup_lane(&mut self) -> Result<ValueId, Error> {
        self.word(ValueKind::Input(Input::SubgroupLane))
    }

    /// Whether subgroup invocation `lane` is on: its block runs and it is in EXEC.
    pub(super) fn lane_on_at(&mut self, lane: ValueId) -> Result<ValueId, Error> {
        let on = self.lane()?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let word = self.select(on, one, zero)?;
        let there = self.shuffle(word, lane)?;
        self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, there, zero)
    }

    /// The subgroup lane a pattern reads, and whether it is inside the row (`None`: always).
    pub(super) fn dpp_target(&mut self, pattern: u16) -> Result<(ValueId, Option<ValueId>), Error> {
        let here = self.subgroup_lane()?;
        let amount = u32::from(pattern & AMOUNT);
        let unit = match pattern {
            ..=DPP_QUAD_LAST => QUAD,
            DPP_ROW_HALF_MIRROR => HALF_ROW,
            _ => ROW,
        };
        let base = self.with(Op::And, here, !(unit - 1))?;
        let place = self.with(Op::And, here, unit - 1)?;
        let (place, inside) = match pattern & !AMOUNT {
            _ if pattern <= DPP_QUAD_LAST => {
                let shift = self.with(Op::ShiftLeft, place, QUAD_PLACE_SHIFT)?;
                let pattern = self.constant(u32::from(pattern))?;
                let picked = self.binary(Op::ShiftRightLogical, pattern, shift)?;
                (self.with(Op::And, picked, QUAD_MASK)?, None)
            }
            DPP_ROW_SHL => {
                let limit = self.constant(ROW - amount)?;
                let inside = self.compare_values(Domain::Unsigned, COMPARE_LESS, place, limit)?;
                (self.with(Op::Add, place, amount)?, Some(inside))
            }
            group @ (DPP_ROW_SHR | DPP_ROW_ROR) => {
                let limit = self.constant(amount)?;
                let below = self.compare_values(Domain::Unsigned, COMPARE_LESS, place, limit)?;
                let inside = self.not(below)?;
                let back = self.with(Op::Add, place, ROW - amount)?;
                (back, (group == DPP_ROW_SHR).then_some(inside))
            }
            DPP_ROW_SHARE => (self.constant(amount)?, None),
            DPP_ROW_XMASK => (self.with(Op::Xor, place, amount)?, None),
            _ if [DPP_ROW_MIRROR, DPP_ROW_HALF_MIRROR].contains(&pattern) => {
                (self.with(Op::Xor, place, unit - 1)?, None)
            }
            _ => return Err(Error::InvalidIr(format!("DPP pattern 0x{pattern:03x}"))),
        };
        let place = self.with(Op::And, place, unit - 1)?;
        Ok((self.binary(Op::Or, base, place)?, inside))
    }
}
