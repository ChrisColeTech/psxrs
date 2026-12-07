//! A wave of 32's OR over its lanes, as GTA VI's compute programs compute it
//! (`shaders.rpf@8c17385` at 0xc48, and some 400 more):
//!
//! ```text
//! s_orn2_saveexec_b32 M, exec_lo           ; every lane on, M = the lanes that were
//! v_cndmask_b32 vX, 0, vY, M               ; vX = vY in those lanes, 0 in the others
//! v_or_b32_dpp vX, vX, vX row_shr:1        ; and 2, 4, 8: each lane ORs its row up to it
//! s_mov_b32 exec_lo, M                     ; here, or after the two reads
//! v_readlane_b32 sA, vX, 15                ; the OR over lanes 0-15
//! v_readlane_b32 sB, vX, 31                ; the OR over lanes 16-31
//! ```
//!
//! The lanes that were off run the rows too, which the translator, following one lane that
//! was on, can't do. So the run is one rule: `sA` and `sB` are each row's OR of `vY` over the
//! lanes that were on (`ValueKind::SubgroupOr`; a lane that was off gives 0, as
//! `v_cndmask_b32` makes it). A lane that was on ran every write before, so its own `vY` is
//! the wave's (as for `v_readfirstlane_b32`). `vX` then holds each lane's part of the scan,
//! which one lane can't know: nothing readable.
//!
//! On the device a lane is the subgroup invocation of its number, a wave of 32 one subgroup
//! (`translate/dpp.rs`), in a compute group of whole subgroups. Inside a loop some invocations
//! may have left; the module declares maximal reconvergence, so those in the same turn (every
//! lane that was on) compute it together (`backend/spirv/lanes.rs`). Any other shape is
//! translated an instruction at a time.

use crate::constants::gfx10::DPP_ROW_SHR;
use crate::constants::gfx10_opcodes::{sop1 as sop1_10, vop3};
use crate::constants::opcodes::{sop1, sopp, vop};
use crate::constants::{COMPARE_LESS, WAVE32_LANES};
use crate::model::{
    Class, Control, Domain, Error, Generation, Instruction, Operand, ShaderStage, ValueKind,
};
use crate::translate::Translator;
use crate::translate::gfx10::operation;
use crate::translate::registers::Slot;

/// The row shifts, in order, and the lanes read back: the last of each row of 16.
const SHIFTS: [u16; 4] = [1, 2, 4, 8];
const LAST_LANES: [u32; 2] = [15, 31];
const ROW: u32 = 16;
const ALL: u8 = 0xf; // every row and bank writes
const SCAN: &str = "it holds a wave's scan of its rows, which one lane can't see";

/// The registers of one run of the shape, and each `v_readlane_b32`'s destination and index.
struct Run {
    mask: Operand,
    source: Operand,
    scan: Operand,
    restore: usize,
    reads: [(Operand, usize); 2],
    end: usize,
}

fn waits(instruction: &Instruction) -> bool {
    let sopp_wait = [sopp::S_WAITCNT, sopp::S_NOP].contains(&instruction.opcode);
    instruction.class == Class::Sopp && sopp_wait
}

fn is_gfx10(instruction: &Instruction, class: &str, number: u16) -> bool {
    instruction.class == Class::Gfx10 && operation(instruction) == Some((class, number))
}

/// `v_cndmask_b32 vX, 0, vY, mask`: the scan register and the source.
fn select(instruction: &Instruction, mask: Operand) -> Option<(Operand, Operand)> {
    let selector = match instruction.control {
        Control::Modifiers {
            absolute: 0,
            negate: 0,
            clamp: false,
            output: 0,
        } => instruction.sources[2],
        Control::None => Operand::VccLo,
        _ => return None,
    };
    let picks = instruction.class == Class::Vop && instruction.opcode == vop::V_CNDMASK_B32;
    let zero = instruction.sources[0] == Operand::Constant(0);
    let vector = |it: Operand| matches!(it, Operand::Vgpr(_));
    let (scan, source) = (instruction.destination, instruction.sources[1]);
    (picks && zero && selector == mask && vector(scan) && vector(source)).then_some((scan, source))
}

/// `v_or_b32_dpp vX, vX, vX row_shr:shift`, every row and bank, no `bound_ctrl` or `fi`.
fn row_or(instruction: &Instruction, scan: Operand, shift: u16) -> bool {
    let Control::Dpp(dpp) = instruction.control else {
        return false;
    };
    let lanes = dpp.lanes;
    let plain = !dpp.long && !lanes.bound_zero && !lanes.fetch_inactive;
    let rows = lanes.row_mask == ALL && lanes.bank_mask == ALL;
    let ors = instruction.class == Class::Vop && instruction.opcode == vop::V_OR_B32;
    let registers = instruction.destination == scan && instruction.sources[..2] == [scan, scan];
    ors && plain && rows && registers && lanes.pattern == DPP_ROW_SHR | shift
}

impl Translator<'_> {
    /// The run of the shape whose `v_cndmask_b32` is instruction `index`, when its
    /// instructions are all there with nothing joining between them.
    fn wave_or_run(&self, instructions: &[Instruction], index: usize, end: usize) -> Option<Run> {
        let saves = (0..index).rev().find(|at| !waits(&instructions[*at]))?;
        let save = &instructions[saves];
        let saves_exec = is_gfx10(save, "sop1", sop1_10::S_ORN2_SAVEEXEC_B32)
            && save.sources[0] == Operand::ExecLo;
        let mask = save.destination;
        if !saves_exec || mask == Operand::ExecLo {
            return None;
        }
        let mut steps = (index..end).filter(|at| !waits(&instructions[*at]));
        let (scan, source) = select(&instructions[steps.next()?], mask)?;
        for shift in SHIFTS {
            row_or(&instructions[steps.next()?], scan, shift).then_some(())?;
        }
        // EXEC is put back before the two reads or after them.
        let tail = [steps.next()?, steps.next()?, steps.next()?];
        let restores = |at: usize| {
            let back = &instructions[at];
            let moves = back.class == Class::Sop1 && back.opcode == sop1::S_MOV_B32;
            moves && back.destination == Operand::ExecLo && back.sources[0] == mask
        };
        let (restore, read_at) = match restores(tail[0]) {
            true => (tail[0], [tail[1], tail[2]]),
            false => (restores(tail[2]).then_some(tail[2])?, [tail[0], tail[1]]),
        };
        let last = tail[2];
        let mut reads = [(Operand::ExecLo, restore); 2];
        for ((read, lane), at) in reads.iter_mut().zip(LAST_LANES).zip(read_at) {
            let it = &instructions[at];
            let reads_lane = is_gfx10(it, "vop3", vop3::V_READLANE_B32)
                && it.sources[..2] == [scan, Operand::Constant(lane)];
            reads_lane.then_some(())?;
            *read = (it.destination, at);
        }
        let scalar = |it: Operand| matches!(it, Operand::Sgpr(_) | Operand::VccLo | Operand::VccHi);
        let apart = reads[0].0 != reads[1].0 && reads.iter().all(|it| scalar(it.0) && it.0 != mask);
        apart.then_some(())?;
        // Nothing may join the run, or start a loop, after its first instruction.
        let joins = (saves + 1..=last).any(|at| {
            self.pending.contains_key(&instructions[at].offset)
                || self.plan.latches.contains_key(&at)
        });
        (!joins).then_some(Run {
            mask,
            source,
            scan,
            restore,
            reads,
            end: last + 1,
        })
    }

    /// Translates the shape (above) from instruction `index`, and returns where it ends;
    /// `None` leaves the instruction to the usual rules.
    pub(in crate::translate) fn wave_or(
        &mut self,
        instructions: &[Instruction],
        index: usize,
        end: usize,
    ) -> Result<Option<usize>, Error> {
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let shaped = self.binary.generation == Generation::Gfx10
            && self.binary.stage == ShaderStage::Compute
            && self.binary.registers.wave_size == WAVE32_LANES
            && threads.is_multiple_of(WAVE32_LANES);
        let run = match shaped && self.reachable() {
            true => self.wave_or_run(instructions, index, end),
            false => None,
        };
        let Some(run) = run else {
            return Ok(None);
        };
        let first = &instructions[index];
        self.start_reads();
        let was_on = self.mask(first, run.mask)?;
        let on = self.and(self.active, was_on)?;
        let own = self.read(first, run.source)?;
        let (zero, lane) = (self.constant(0)?, self.subgroup_lane()?);
        let row = self.constant(ROW)?;
        let low = self.compare_values(Domain::Unsigned, COMPARE_LESS, lane, row)?;
        let high = self.not(low)?;
        let mut ors = Vec::new();
        for half in [low, high] {
            let counts = self.and(on, half)?;
            let part = self.select(counts, own, zero)?;
            ors.push(self.word(ValueKind::SubgroupOr(part))?);
        }
        if let Some(slot) = self.registers.slot(run.scan) {
            *slot = Slot::Missing(SCAN.into());
        }
        if let Operand::Vgpr(scan) = run.scan {
            self.registers
                .lanes
                .retain(|(register, _), _| *register != scan);
        }
        // EXEC back, as the program has it.
        self.instruction(&instructions[run.restore], false)?;
        for ((register, at), value) in run.reads.into_iter().zip(ors) {
            self.write(&instructions[at], register, value)?;
        }
        Ok(Some(run.end))
    }
}
