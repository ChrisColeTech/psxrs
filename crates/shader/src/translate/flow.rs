//! Branches, if-converted (a loop's body too: `iterate.rs`). The program stays one sequence of instructions; `active`
//! is the predicate under which the current one runs (docs/waves/X7.md, "masks and control
//! flow"). A branch sends `active AND taken` to its target and leaves `active AND NOT taken`
//! to fall through; a target ORs in the edges that arrive there.

use super::Translator;
use crate::constants::opcodes::sopp;
use crate::constants::{DWORD_BYTES, FIELD_BRANCH, QUAD_DOUBT_LOOP, SOPP_BRANCHES};
use crate::formats::branch_target;
use crate::model::{Class, Error, Instruction, Operand, ValueId};

impl Translator<'_> {
    /// Refuses a branch whose target is not the start of an instruction. Backward branches
    /// are checked by the loop plan (`loops.rs`).
    pub(super) fn check_branches(&self, instructions: &[Instruction]) -> Result<(), Error> {
        let end = instructions.last().map_or(0, |last| {
            last.offset + usize::from(last.dwords) * DWORD_BYTES
        });
        for instruction in instructions {
            if instruction.class != Class::Sopp || !SOPP_BRANCHES.contains(&instruction.opcode) {
                continue;
            }
            let Some(target) = branch_target(instruction) else {
                let reason = "the target is before the start of the program";
                return Err(self.error(instruction, FIELD_BRANCH, reason));
            };
            let lands = instructions.iter().any(|other| other.offset == target);
            if !lands && target != end {
                let reason = format!("target 0x{target:x} is not the start of an instruction");
                return Err(self.error(instruction, FIELD_BRANCH, reason));
            }
        }
        Ok(())
    }

    /// Called before the instruction at `offset`: joins the branch edges that arrive here.
    pub(super) fn arrive(&mut self, offset: usize) -> Result<(), Error> {
        let Some(edges) = self.pending.remove(&offset) else {
            return Ok(());
        };
        self.not_empty = None;
        let reached = self.reachable();
        for edge in edges {
            self.active = self.or(self.active, edge)?;
        }
        self.rejoin(offset, reached);
        Ok(())
    }

    /// Whether the lane can be running here at all.
    pub(super) fn reachable(&self) -> bool {
        self.known(self.active) != Some(false)
    }

    fn taken(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        let (register, when_set) = match instruction.opcode {
            sopp::S_BRANCH => return self.flag(true),
            sopp::S_CBRANCH_SCC0 => (Operand::Scc, false),
            sopp::S_CBRANCH_SCC1 => (Operand::Scc, true),
            sopp::S_CBRANCH_VCCZ => (Operand::VccLo, false),
            sopp::S_CBRANCH_VCCNZ => (Operand::VccLo, true),
            // "No lane is on" is, for the one lane followed, "this lane is off".
            sopp::S_CBRANCH_EXECZ => (Operand::ExecLo, false),
            sopp::S_CBRANCH_EXECNZ => (Operand::ExecLo, true),
            _ => return Err(self.untranslated(instruction)),
        };
        let bit = self.mask(instruction, register)?;
        if register == Operand::Scc {
            // As a lane in this block sees it (`scalar_seen`), which the edges' AND folds to.
            let seen = self.scalar_seen(bit);
            self.registers.kept.scc_branches.extend([bit, seen]);
        }
        // Taken as the wave's, as this rule's lane bit already takes it (`wave_words.rs`).
        if register == Operand::VccLo {
            // And as the block sees it, which the edges' AND folds to (`predicate_selects.rs`).
            let seen = self.seen_where(bit, self.active)?;
            let branches = &mut self.registers.kept.wave.vcc_branches;
            branches.extend([Some(bit), seen].into_iter().flatten());
        }
        if when_set { Ok(bit) } else { self.not(bit) }
    }

    pub(super) fn branch(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Some(target) = branch_target(instruction) else {
            return Err(self.untranslated(instruction));
        };
        let taken = self.taken(instruction)?;
        let edge = self.and(self.active, taken)?;
        if target <= instruction.offset {
            // A backward branch sends the lane round the loop whose header it names.
            let Some(depth) = self.frames.iter().rposition(|open| open.header == target) else {
                let reason = "a backward branch to a loop that is not open";
                return Err(self.error(instruction, FIELD_BRANCH, reason));
            };
            if self.branch_in_doubt() {
                return Err(self.error(instruction, FIELD_BRANCH, QUAD_DOUBT_LOOP));
            }
            let again = self.or(self.frames[depth].again, edge)?;
            self.frames[depth].again = again;
        } else {
            self.pending.entry(target).or_default().push(edge);
            self.fork(target, self.active);
        }
        let stays = self.not(taken)?;
        self.active = self.and(self.active, stays)?;
        // The wave only goes on here when EXEC has a lane.
        if instruction.opcode == sopp::S_CBRANCH_EXECZ {
            self.not_empty = Some(self.in_exec()?);
        }
        Ok(())
    }

    /// `s_endpgm` before the last instruction: the lane stops, the lanes that branched past
    /// it go on.
    pub(super) fn stop(&mut self) -> Result<(), Error> {
        self.active = self.flag(false)?;
        Ok(())
    }
}
