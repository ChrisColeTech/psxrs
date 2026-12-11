//! Where a translation starts: the translator's first state, and the passes after it: one for
//! a program whose shared memory turned out not to be each lane's own, and one for a program
//! that took a memory read as the same in every lane and writes memory
//! (`unwritten_memory.rs`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::loops::{self, LoopPlan};
use super::registers::{Registers, Slot};
use super::shared::thread_private::group_threads;
use super::{Translator, control_graph, doubts, shared, shared_loops};
use crate::constants::FIELD_BRANCH;
use crate::model::{
    Error, Generation, Instruction, Program, ShaderBinary, ShaderStage, ValueId, WordPath,
};

/// A gfx7 compute program's T# paths by its control flow (`wave::image_paths`): none
/// elsewhere, or where that analysis has no rule; the register file's naming stands there.
fn image_paths(binary: &ShaderBinary, instructions: &[Instruction]) -> HashMap<usize, WordPath> {
    let lane = binary.generation == Generation::Gfx7 && binary.stage == ShaderStage::Compute;
    let user = u32::try_from(binary.registers.user_sgprs.len()).unwrap_or_default();
    let paths = lane.then(|| crate::wave::image_paths(instructions, &binary.code, user));
    paths.and_then(Result::ok).unwrap_or_default()
}

/// Translates a program. One whose shared memory might be each lane's own is translated so
/// first, and again without that when a base shows that it isn't (`shared.rs`); likewise
/// memory reads as the same in every lane, until the program shows it writes memory.
pub(crate) fn translate(
    binary: &ShaderBinary,
    instructions: &[Instruction],
) -> Result<Program, Error> {
    let mut assumed = [
        shared::draw(binary) || shared_loops::lane_private(binary, instructions),
        true,
    ];
    // The stretches between the program's own barriers that turned out not to be each
    // thread's own (`thread_private.rs`), which only a program with no lane-private memory
    // is asked about.
    let mut refused = BTreeSet::new();
    loop {
        let threads = if assumed[0] { 0 } else { group_threads(binary) };
        let pass = (assumed, threads, &refused);
        let (program, broken, failed) = translate_once(binary, instructions, pass)?;
        // Each pass drops an assumption that was made or refuses a stretch, so it ends.
        if broken == [false; 2] && failed.is_subset(&refused) {
            return Ok(program);
        }
        assumed = [assumed[0] && !broken[0], assumed[1] && !broken[1]];
        refused.extend(failed);
    }
}

/// `[private, memory]` are the assumptions made (`shared::Shared`), and come back as the ones
/// the program broke, with the stretches that are not each thread's own.
fn translate_once(
    binary: &ShaderBinary,
    instructions: &[Instruction],
    ([private, memory], threads, refused): ([bool; 2], u32, &BTreeSet<usize>),
) -> Result<(Program, [bool; 2], BTreeSet<usize>), Error> {
    let mut shared = shared::Shared::new(private, memory);
    shared.threads = threads;
    shared.refused.clone_from(refused);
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
        image_paths: image_paths(binary, instructions),
        pending: BTreeMap::new(),
        faces: HashSet::new(),
        exec_masked: HashSet::new(),
        plan: LoopPlan::default(),
        frames: Vec::new(),
        stretch: 0,
        doubts: doubts::Doubts::default(),
        shared,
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
    translator.check_threads();
    translator.check_draw_shared()?;
    let broken = [translator.shared.broken, translator.memory_written()];
    Ok((translator.program, broken, translator.shared.failed))
}
