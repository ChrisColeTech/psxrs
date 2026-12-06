//! A lane mask copied a half at a time. In a wave of 64 a mask fills a register pair, and GTA
//! VI's geometry programs copy one with two `s_mov_b32`s (`s_mov_b32 s4, s0`, `s_mov_b32 s5,
//! s1`) before using the copy as a mask (`s_cselect_b64 vcc, s[4:5], 0`). The translator keeps
//! a wave of 64's mask as the lane's bit in the pair's low register, its high register holding
//! nothing (`write_mask`), so the first move alone reads a mask as a word and is
//! refused. Two moves next to each other that copy the low and then the high register of a
//! pair holding a mask into the low and high register of another pair are `s_mov_b64`: the
//! lane's bit moves. Nothing can run between them: the second isn't a branch's target or a
//! loop's header. gfx10 only.

use crate::constants::opcodes::sop1;
use crate::model::{Class, Error, Generation, Instruction, Operand};
use crate::translate::Translator;

/// The high register of the pair whose low register is `operand`.
fn high(operand: Operand) -> Option<Operand> {
    match operand {
        Operand::Sgpr(low) if low % 2 == 0 => Some(Operand::Sgpr(low.checked_add(1)?)),
        Operand::VccLo => Some(Operand::VccHi),
        _ => None,
    }
}

fn moves(instruction: &Instruction) -> Option<(Operand, Operand)> {
    let copies = instruction.class == Class::Sop1 && instruction.opcode == sop1::S_MOV_B32;
    copies.then_some((instruction.destination, instruction.sources[0]))
}

impl Translator<'_> {
    /// Translates instructions `index` and `index + 1` as one `s_mov_b64` of a lane mask when
    /// they copy one a half at a time (above), once the first's edges have arrived. Returns
    /// whether it did. A register whose mask stands for a word in this block (`holds_mask`,
    /// `kept_words.rs`) is left to the word path.
    pub(in crate::translate) fn mask_halves(
        &mut self,
        instructions: &[Instruction],
        index: usize,
        end: usize,
    ) -> Result<bool, Error> {
        if self.binary.generation != Generation::Gfx10 || self.wave32() || index + 1 >= end {
            return Ok(false);
        }
        let (first, second) = (&instructions[index], &instructions[index + 1]);
        let (Some((low, from)), Some((high_to, high_from))) = (moves(first), moves(second)) else {
            return Ok(false);
        };
        let pairs = high(low) == Some(high_to) && high(from) == Some(high_from);
        let joined = self.pending.contains_key(&second.offset);
        let header = self.plan.latches.contains_key(&(index + 1));
        if !pairs || joined || header || !self.reachable() || !self.holds_mask(from) {
            return Ok(false);
        }
        self.start_reads();
        let bit = self.mask(first, from)?;
        self.write_mask(first, low, bit)?;
        Ok(true)
    }
}
