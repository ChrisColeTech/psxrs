//! Mask registers. The translator follows one lane of the wave, so VCC, EXEC, a saved mask in
//! an SGPR pair and SCC each hold one `Bool` (docs/waves/X7.md, "masks and control flow").

mod halves;
mod pair_word;

use super::Translator;
use super::registers::Slot;
use crate::constants::{FIELD_REGISTER, MASK_ALL_LANES};
use crate::model::{Error, Generation, Instruction, Operand, ValueId, ValueKind, ValueType};

impl Translator<'_> {
    pub(super) fn exec(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        self.mask(instruction, Operand::ExecLo)
    }

    /// The predicate vector writes and effects run under: the block is active and the lane is
    /// in EXEC.
    pub(super) fn lane(&mut self) -> Result<ValueId, Error> {
        let exec = self.in_exec()?;
        self.and(self.active, exec)
    }

    /// A memory read (a buffer dword, an explicit-level sample) that the module performs only
    /// where its lane runs, as the console's wave skips a block no lane is in
    /// (`backend/spirv/guarded.rs`): elsewhere it reads 0, which a write under the same
    /// predicate never keeps.
    pub(super) fn guarded_read(
        &mut self,
        ty: ValueType,
        kind: ValueKind,
    ) -> Result<ValueId, Error> {
        let lane = self.lane()?;
        let value = self.program.add_value(ty, kind)?;
        if self.known(lane) != Some(true) {
            self.program.guarded.push((value, lane));
        }
        Ok(value)
    }

    /// A buffer dword read only where its lane runs (`guarded_read`).
    pub(super) fn guarded_word(&mut self, kind: ValueKind) -> Result<ValueId, Error> {
        self.guarded_read(ValueType::U32, kind)
    }

    /// The lane's bit of EXEC as it stands; a lane starts in it.
    pub(super) fn in_exec(&mut self) -> Result<ValueId, Error> {
        match self.registers.exec {
            Slot::Value(id) => Ok(id),
            _ => self.flag(true),
        }
    }

    /// Reads a 64-bit mask operand as this lane's bit. The constants 0 and -1 are the two
    /// masks whose lane bit does not depend on which lane this is.
    pub(super) fn mask(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        let id = self.fetch(instruction, operand)?;
        let doubts = self.in_doubt(operand);
        self.doubts.read.extend(doubts);
        let value = self.program.value(id)?.clone();
        match (value.ty, &value.kind) {
            (ValueType::Bool, _) => Ok(id),
            (_, ValueKind::Constant(0)) => self.flag(false),
            (_, ValueKind::Constant(MASK_ALL_LANES)) => self.flag(true),
            // A wave of 32 keeps a mask in one word, so any word is one: the lane's bit.
            _ if self.wave32() => self.lane_bit(instruction, id),
            // A constant below 2^31 in a group program, whose lanes have their places.
            (_, ValueKind::Constant(word)) if *word < 1 << 31 && self.lanes_placed() => {
                self.low_lane_bit(instruction, id)
            }
            _ => {
                // A 64-bit integer pair in a wave of 64 (`gfx10/lanes/ballot.rs`).
                if let Some(bit) = self.pair_lane_bit(instruction, operand, id)? {
                    return Ok(bit);
                }
                // A word a write of another type replaced on the other side of a branch keeps
                // this lane's mask (`kept_masks.rs`).
                if let Some(mask) = self.kept_mask(operand, id)? {
                    return Ok(mask);
                }
                if let Some(mask) = self.pair_mask(instruction, operand, id)? {
                    return Ok(mask);
                }
                // A gfx7 pixel program may load a word and use it as a lane mask (its bits
                // are the lanes); the console reads those bits. gfx10's lane slots keep
                // refusing one, since they know a lane only when its slot does.
                if self.binary.generation == Generation::Gfx7
                    && self.binary.stage == crate::model::ShaderStage::Pixel
                    && value.ty == ValueType::U32
                {
                    return self.low_lane_bit(instruction, id);
                }
                let reason = format!("reads {operand:?} as a lane mask, but it holds an integer");
                Err(self.error(instruction, FIELD_REGISTER, reason))
            }
        }
    }

    /// Whether a register currently holds a lane bit. In a wave of 32, VCC_HI is one more
    /// SGPR, which a mask operation may write a whole mask to (`s_andn1_saveexec_b32 vcc_hi`).
    pub(super) fn holds_mask(&self, operand: Operand) -> bool {
        let slot = match operand {
            Operand::Sgpr(index) => self.registers.sgpr.get(usize::from(index)),
            Operand::VccLo => Some(&self.registers.vcc),
            Operand::VccHi if self.wave32() => Some(&self.registers.vcc_hi),
            Operand::ExecLo => Some(&self.registers.exec),
            _ => None,
        };
        // A register whose word a mask replaced on an arm this block excludes holds the word.
        match slot {
            Some(Slot::Value(id)) => {
                let value = self.program.values.get(id.0 as usize);
                value.is_some_and(|value| value.ty == ValueType::Bool)
                    && !self.keeps_word(operand, *id)
            }
            _ => false,
        }
    }

    /// Writes a lane bit to a mask destination. In a wave of 64 the bit lives in the low
    /// register of an SGPR pair and the high one no longer holds a word (a gfx7 compute
    /// program's keeps the bit for lanes 32-63: `pair_word.rs`); in a wave of 32 the mask is
    /// the one register.
    pub(super) fn write_mask(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        value: ValueId,
    ) -> Result<(), Error> {
        let gfx10 = self.binary.generation == Generation::Gfx10;
        self.write(instruction, operand, value)?;
        if self.wave32() {
            return Ok(());
        }
        if let Operand::Sgpr(index) = operand {
            let high = Operand::Sgpr(index.saturating_add(1));
            // The word the high register held stays readable where the mask isn't written.
            self.keep_high_word(high)?;
            self.keep_high(index);
        } else if operand == Operand::VccLo && gfx10 {
            // gfx10 programs use VCC's halves as two more words.
            self.forget(Operand::VccHi);
        }
        Ok(())
    }

    /// On gfx10, a word written to the high half of a register pair that holds a lane mask
    /// leaves no mask there: reading it as one is refused.
    pub(super) fn drop_split_mask(&mut self, written: Operand) {
        let low = match written {
            Operand::VccHi => Operand::VccLo,
            Operand::Sgpr(index) if index % 2 == 1 => Operand::Sgpr(index - 1),
            _ => return,
        };
        if self.binary.generation == Generation::Gfx10 && !self.wave32() && self.holds_mask(low) {
            self.forget(low);
        }
    }
}
