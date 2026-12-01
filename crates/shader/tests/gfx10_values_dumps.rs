//! Opt-in: every graphics program of a PS5 title that compiles exports what an independent
//! gfx10 interpreter exports, in many made-up worlds. Set `PSXRS_GFX10_TITLE` to the
//! extracted title folder. This checks the decoder's records and the IR. The GPU tests in
//! `crates/gpu` check the modules.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::BTreeSet;

use gfx10_support::compare::Program;
use gfx10_support::title::{self, Named};
use gfx10_support::world::World;
use shader::gfx10::Instruction;
use shader::{AgcStage, compile};

/// Enough to reach every instruction. In release this takes seconds.
const WORLDS: u64 = 20_000;

/// What one program's worlds gave.
#[derive(Default)]
struct Outcome {
    discarded: u64,
    /// The different exports seen: one means the inputs do not reach the result.
    distinct: usize,
    /// The instructions no world ran with the lane on, by word offset.
    unmet: Vec<String>,
    differing: Vec<String>,
}

fn check(program: &Program, user_data: usize) -> Outcome {
    let mut outcome = Outcome::default();
    let mut seen = BTreeSet::new();
    let mut met = BTreeSet::new();
    for seed in 0..WORLDS {
        let mut world = World::new(seed, user_data);
        world.vertex = seed as u32 % 5;
        world.instance = seed as u32 % 3;
        match program.compare(&world) {
            Ok(agreement) => {
                outcome.discarded += u64::from(agreement.discarded);
                seen.insert(format!("{:?}", agreement.exports));
                met.extend(agreement.met);
            }
            Err(difference) => outcome.differing.push(format!("seed {seed}: {difference}")),
        }
    }
    outcome.distinct = seen.len();
    let unmet = program.decoded.iter().filter(|instruction| {
        instruction.mnemonic() != "s_code_end" && !met.contains(&instruction.offset)
    });
    let name = |found: &Instruction| format!("0x{:x} {}", found.offset / 4, found.mnemonic());
    outcome.unmet = unmet.map(name).collect();
    outcome
}

/// The program, when its stage has graphics rules and it compiles.
fn compiled(named: &Named, user_data: usize) -> Option<Program> {
    if named.program.shader.stage == AgcStage::Compute {
        return None;
    }
    let mut binary = named.program.binary(vec![0; user_data]).ok()?;
    binary.registers.assume_2d_images = true;
    binary.registers.target_layers = Some(2);
    compile(&binary).ok()?;
    Some(Program::new(binary))
}

#[test]
fn graphics_programs_give_what_the_interpreter_gives() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let mut differing = Vec::new();
    let mut counts = [0, 0];
    for named in title::programs(&folder) {
        let user_data = named.program.user_data_count().expect("a count");
        let Some(program) = compiled(&named, user_data) else {
            continue;
        };
        let outcome = check(&program, user_data);
        counts[0] += 1;
        counts[1] += usize::from(outcome.differing.is_empty());
        let (distinct, discarded) = (outcome.distinct, outcome.discarded);
        println!(
            "{}: {} of {WORLDS} worlds differ; {distinct} different results, {discarded} discarded",
            named.name,
            outcome.differing.len()
        );
        if !outcome.unmet.is_empty() {
            let (count, first) = (outcome.unmet.len(), &outcome.unmet[0]);
            let name = &named.name;
            differing.push(format!(
                "{name}: {count} instructions not run, from {first}"
            ));
        }
        if let Some(first) = outcome.differing.first() {
            differing.push(format!("{}: {first}", named.name));
        }
    }
    println!(
        "{} of {} programs agree in every world",
        counts[1], counts[0]
    );
    assert!(counts[0] > 0);
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}
