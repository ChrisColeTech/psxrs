//! Where a translation starts: the translator's first state, and the second pass a program
//! whose shared memory turned out not to be each lane's own needs.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::loops::{self, LoopPlan};
use super::registers::{Registers, Slot};
use super::{Translator, control_graph, doubts, shared, shared_loops};
use crate::constants::FIELD_BRANCH;
use crate::model::{Error, Instruction, Program, ShaderBinary, ValueId};

/// Translates a program. One whose shared memory might be each lane's own is translated so
/// first, and again without that when a base shows that it isn't (`shared.rs`).
pub(crate) fn translate(
    binary: &ShaderBinary,
    instructions: &[Instruction],
) -> Result<Program, Error> {
    let private = shared_loops::lane_private(binary, instructions);
    match translate_once(binary, instructions, private)? {
        (_, true) => translate_once(binary, instructions, false).map(|(program, _)| program),
        (program, false) => Ok(program),
    }
}

fn translate_once(
    binary: &ShaderBinary,
    instructions: &[Instruction],
    private: bool,
) -> Result<(Program, bool), Error> {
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
        shared: shared::Shared::new(private),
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
    Ok((translator.program, translator.shared.broken))
}
