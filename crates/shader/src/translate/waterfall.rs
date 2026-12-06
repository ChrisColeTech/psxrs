//! Waterfall loops: the wave takes a value one lane holds (`v_readfirstlane_b32 s, v`),
//! turns on the lanes that hold the same (`v_cmpx_eq_u32 s, v`), runs the body with it as
//! a scalar, takes those lanes out of what remains (`s_andn2 r, r, exec`, `s_mov exec, r`)
//! and goes round while any lane remains (`s_cbranch_scc1`). GTA VI's pixel programs index
//! registers this way (`v_movrels_b32` with M0 from `s`).
//!
//! **The followed lane runs the body exactly once, with `s` equal to its own `v`:** it is
//! on in the turn whose first lane holds its value and in no other, and it leaves the remaining
//! mask then. So the body is translated once, `s` is the lane's `v`, and the branch back is
//! taken by no lane that ran it. EXEC and the remaining mask after the loop are the lane's
//! own (off, and out). Every other scalar the body writes holds, after the loop, what the
//! last turn's lanes left there, which this lane can't know: those registers hold nothing
//! readable after it (`Slot::Missing`).
//!
//! LLVM's own shape (`saveexec_shape`) keeps what remains in EXEC and compares into a mask:
//! GTA VI's pixel programs pick a bindless T# per lane so.

use super::Translator;
use super::registers::{Registers, Slot};
use crate::constants::gfx10::{VCC_HI, VCC_LO};
use crate::model::{Error, Instruction, Operand};

/// The most registers a scalar load writes (`s_load_dwordx16`).
const SCALAR_LOAD_MOST: u32 = 16;

/// A recognised waterfall loop: its first instruction's byte offset, and the register that
/// holds the lanes that remain (two registers when `wide`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waterfall {
    pub offset: usize,
    /// The byte offset of the branch back.
    pub end: usize,
    pub remaining: Operand,
    pub wide: bool,
}

/// The instruction at `index` when its name is one of `names`.
fn named<'a>(
    instructions: &'a [Instruction],
    index: usize,
    names: &[&str],
) -> Option<&'a Instruction> {
    let instruction = instructions.get(index)?;
    names
        .contains(&instruction.mnemonic().as_str())
        .then_some(instruction)
}

/// The waterfall loop from `head` to the backward branch at `latch`, when it has exactly the
/// shape above, or the second one (`saveexec_shape`).
pub(super) fn shape(instructions: &[Instruction], head: usize, latch: usize) -> Option<Waterfall> {
    let first = named(instructions, head, &["v_readfirstlane_b32"])?;
    let (scalar, vector) = (first.destination, first.sources[0]);
    let (Operand::Sgpr(_) | Operand::VccLo, Operand::Vgpr(_)) = (scalar, vector) else {
        return None;
    };
    let compares = |instruction: &Instruction| {
        let pair = [instruction.sources[0], instruction.sources[1]];
        pair == [scalar, vector] || pair == [vector, scalar]
    };
    let Some(same) = named(instructions, head + 1, &["v_cmpx_eq_u32"]) else {
        return saveexec_shape(instructions, (head, latch), compares);
    };
    if !compares(same) || !matches!(scalar, Operand::Sgpr(_)) {
        return None;
    }
    let named = |index: usize, names: &[&str]| named(instructions, index, names);
    let back = named(latch, &["s_cbranch_scc1"])?;
    let restore = named(latch.checked_sub(1)?, &["s_mov_b32", "s_mov_b64"])?;
    let remove = named(latch.checked_sub(2)?, &["s_andn2_b32", "s_andn2_b64"])?;
    let remaining = remove.destination;
    let removes = remove.sources[..2] == [remaining, Operand::ExecLo];
    let restores = restore.destination == Operand::ExecLo && restore.sources[0] == remaining;
    let wide = remove.mnemonic().ends_with("64");
    (removes && restores && matches!(remaining, Operand::Sgpr(_))).then_some(Waterfall {
        offset: first.offset,
        end: back.offset,
        remaining,
        wide,
    })
}

/// The scalar register an operand names (VCC as 106 and 107).
fn number(operand: Operand) -> Option<u32> {
    match operand {
        Operand::Sgpr(number) => Some(u32::from(number)),
        Operand::VccLo => Some(VCC_LO),
        Operand::VccHi => Some(VCC_HI),
        _ => None,
    }
}

/// Whether `instruction` may read or write the mask register pair at `mask`: a source next to
/// it, or a destination that may run into it (a scalar load writes up to 16 registers).
fn touches(instruction: &Instruction, mask: Operand) -> bool {
    let Some(mask) = number(mask) else {
        return true;
    };
    let near = |operand: Operand, below: u32| {
        number(operand).is_some_and(|it| it + below >= mask && it <= mask + 1)
    };
    let sources = instruction.sources.iter();
    near(instruction.destination, SCALAR_LOAD_MOST - 1) || sources.copied().any(|it| near(it, 1))
}

/// The second shape, LLVM's: `v_readfirstlane_b32 s, v`, `v_cmp_eq_u32 c, s, v`,
/// `s_and_saveexec saved, c`, the body, `s_andn2 exec, saved, c` (or `s_xor exec, exec,
/// saved`), `s_cbranch_execnz` back. EXEC is what remains: the lanes on at the turn's start
/// less those that ran it. The same argument holds, provided the body leaves `c` and `saved`
/// alone, so that the lane's EXEC after its turn is off: no instruction of the body may name
/// them. After the loop `c` and `saved` hold the last turn's masks, which aren't the lane's.
fn saveexec_shape(
    instructions: &[Instruction],
    (head, latch): (usize, usize),
    compares: impl Fn(&Instruction) -> bool,
) -> Option<Waterfall> {
    let first = instructions.get(head)?;
    let same = named(instructions, head + 1, &["v_cmp_eq_u32"])?;
    let mask = same.destination;
    let saves = ["s_and_saveexec_b32", "s_and_saveexec_b64"];
    let save = named(instructions, head + 2, &saves)?;
    let saved = save.destination;
    let back = named(instructions, latch, &["s_cbranch_execnz"])?;
    let wide = save.mnemonic().ends_with("64");
    let removes = match wide {
        true => ["s_andn2_b64", "s_xor_b64"],
        false => ["s_andn2_b32", "s_xor_b32"],
    };
    let remove = named(instructions, latch.checked_sub(1)?, &removes)?;
    let pair = [remove.sources[0], remove.sources[1]];
    let removed = match remove.mnemonic().starts_with("s_andn2") {
        true => pair == [saved, mask],
        false => pair == [Operand::ExecLo, saved] || pair == [saved, Operand::ExecLo],
    };
    let shaped = compares(same) && save.sources[0] == mask && remove.destination == Operand::ExecLo;
    let body = instructions.get(head + 3..latch - 1)?;
    let alone = !body
        .iter()
        .any(|instruction| touches(instruction, mask) || touches(instruction, saved));
    (shaped && removed && alone).then_some(Waterfall {
        offset: first.offset,
        end: back.offset,
        remaining: Operand::ExecLo,
        wide,
    })
}

impl Translator<'_> {
    /// Whether this `v_readfirstlane_b32` starts a waterfall loop, which reads the lane's
    /// own value.
    pub(super) fn waterfall_start(&self, instruction: &Instruction) -> bool {
        let starts = |loop_: &Waterfall| loop_.offset == instruction.offset;
        self.plan.waterfalls.values().any(starts)
    }

    /// Whether the instruction at `offset` is in a waterfall loop, whose body the wave runs as
    /// often as the lanes hold different values.
    pub(super) fn in_waterfall(&self, offset: usize) -> bool {
        let inside = |loop_: &Waterfall| (loop_.offset..=loop_.end).contains(&offset);
        self.plan.waterfalls.values().any(inside)
    }

    /// The body once, the branch back left out; then the scalars it wrote are forgotten.
    pub(super) fn waterfall(
        &mut self,
        instructions: &[Instruction],
        (head, latch): (usize, usize),
        loop_: Waterfall,
    ) -> Result<(), Error> {
        let mut before = self.registers.clone();
        self.run(instructions, head..latch, true)?;
        self.arrive(instructions[latch].offset)?;
        let kept = |operand: &Operand| match (loop_.remaining, operand) {
            (Operand::Sgpr(first), Operand::Sgpr(index)) => {
                *index == first || (loop_.wide && *index == first + 1)
            }
            _ => false,
        };
        for operand in Registers::names().filter(|operand| !kept(operand)) {
            if matches!(operand, Operand::Vgpr(_) | Operand::ExecLo) {
                continue;
            }
            let was = before.slot(operand).cloned();
            if let Some(slot) = self.registers.slot(operand)
                && Some(&*slot) != was.as_ref()
            {
                let why = "it holds what a waterfall loop's last lanes left";
                *slot = Slot::Missing(why.to_owned());
            }
        }
        Ok(())
    }
}
