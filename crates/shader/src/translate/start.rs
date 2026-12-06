//! Where a translation starts: the translator's first state, and the passes after it: one for
//! a program whose shared memory turned out not to be each lane's own, and one for a program
//! that took a memory read as the same in every lane and writes memory
//! (`unwritten_memory.rs`).

use std::collections::{BTreeMap, HashMap, HashSet};

use super::loops::{self, LoopPlan};
use super::registers::{Registers, Slot};
use super::{Translator, control_graph, doubts, shared, shared_loops};
use crate::constants::FIELD_BRANCH;
use crate::model::{Error, Instruction, Program, ShaderBinary, ValueId};

/// Translates a program. One whose shared memory might be each lane's own is translated so
/// first, and again without that when a base shows that it isn't (`shared.rs`); likewise
/// memory reads as the same in every lane, until the program shows it writes memory.
pub(crate) fn translate(
    binary: &ShaderBinary,
    instructions: &[Instruction],
) -> Result<Program, Error> {
    let mut assumed = [shared_loops::lane_private(binary, instructions), true];
    loop {
        let (program, broken) = translate_once(binary, instructions, assumed)?;
        // Each pass drops an assumption that was made, so there are at most three.
        if broken == [false; 2] {
            return Ok(program);
        }
        assumed = [assumed[0] && !broken[0], assumed[1] && !broken[1]];
    }
}

/// `[private, memory]` are the assumptions made (`shared::Shared`), and come back as the ones
/// the program broke.
fn translate_once(
    binary: &ShaderBinary,
    instructions: &[Instruction],
    [private, memory]: [bool; 2],
) -> Result<(Program, [bool; 2]), Error> {
    let mut translator = Translator {
        program: Program::default(),
        binary,
        registers: Registers::entry(binary),
        constants: HashMap::new(),
        resources: HashMap::new(),
        flags: [None; 2],
        bits: HashMap::new(),
        active: ValueId(0),
        not_empty: None,
        pending: BTreeMap::new(),
        faces: HashSet::new(),
        plan: LoopPlan::default(),
        frames: Vec::new(),
        stretch: 0,
        doubts: doubts::Doubts::default(),
        shared: shared::Shared::new(private, memory),
    };
    // Every lane the hardware starts a program on is on.
    let on = translator.flag(true)?;
    translator.active = on;
    translator.registers.exec = Slot::Value(on);
    translator.check_branches(instructions)?;
    translator.plan = loops::plan(instructions).map_err(|refusal| {
        let mnemonic = control_graph::index_at(instructions, refusal.offset)
            .map_or_else(String::new, |index| instructions[index].mnemonic());
        let reason = format!("{mnemonic}: {}", refusal.reason);
        Error::decode(binary.generation, refusal.offset, FIELD_BRANCH, reason)
    })?;
    translator.run(instructions, 0..instructions.len(), false)?;
    translator.check_quiet()?;
    let broken = [translator.shared.broken, translator.memory_written()];
    Ok((translator.program, broken))
}
