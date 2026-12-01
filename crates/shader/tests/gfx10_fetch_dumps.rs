//! Opt-in: a PS5 title's vertex programs read their vertices as an independent gfx10
//! interpreter does. Set `PSXRS_GFX10_TITLE` to the extracted title folder. The attribute
//! words, V#s, vertices and bases are made up (`gfx10_support::fetch`).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use gfx10_support::fetch::{self, Random};
use gfx10_support::title;
use shader::gfx10::WaveSize;
use shader::{AgcStage, BufferShape, RangeCheck, disassemble_gfx10, fetch_plan};

/// Each one is compiled for its own shapes, so there are fewer of them than of vertices.
const VARIANTS: u32 = 308;
const VERTICES: u64 = 40;
const COST_RUNS: u32 = 10_000;

#[derive(Default)]
struct Seen {
    compared: usize,
    /// Vertices whose reach does not fit in 32 bits, which a draw refuses.
    too_far: usize,
    shapes: BTreeSet<String>,
    checks: BTreeMap<String, usize>,
    outcomes: BTreeSet<String>,
    met: BTreeSet<usize>,
}

#[test]
fn vertex_programs_fetch_what_the_interpreter_fetches() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let mut programs = 0;
    for named in title::programs(&folder) {
        if named.program.shader.stage != AgcStage::Geometry {
            continue;
        }
        let count = named.program.user_data_count().expect("a count");
        let binary = named.program.binary(vec![0; count]).expect("a binary");
        let Ok(plan) = fetch_plan(&binary) else {
            continue;
        };
        if plan.loads() == 0 {
            continue;
        }
        programs += 1;
        let mut seen = Seen::default();
        for variant in 0..VARIANTS {
            let tables = fetch::tables(variant);
            let buffers = fetch::evaluate(&plan, &tables);
            let program = fetch::program(&binary, &buffers);
            for buffer in &buffers {
                assert!(buffer.index.is_some(), "{buffer:x?}");
                seen.shapes.insert(format!("{:?}", buffer.shape));
                let check = format!("{:?}", buffer.shape.range());
                *seen.checks.entry(check).or_default() += 1;
            }
            let mut random = Random(u64::from(variant));
            for seed in 0..VERTICES {
                let vertex = random.pick(&[0, 1, 2, 3, 4, 16, 17, 39, 500, 0xffff_fff0]);
                let instance = random.pick(&[0, 1, 2, 5, 0xffff_ffff]);
                let seed = seed + u64::from(variant) * VERTICES;
                let Some(world) = fetch::world(seed, &tables, &buffers, [vertex, instance]) else {
                    seen.too_far += 1;
                    continue;
                };
                let agreement = program
                    .compare(&world)
                    .unwrap_or_else(|text| panic!("{}: {variant}, {seed}: {text}", named.name));
                seen.compared += 1;
                seen.outcomes.insert(format!("{:?}", agreement.exports));
                seen.met.extend(agreement.met);
            }
        }
        let decoded = disassemble_gfx10(WaveSize::Wave64, &binary.code).expect("decodes");
        // What working out the V#s costs one draw.
        let (tables, started) = (fetch::tables(1), Instant::now());
        for _ in 0..COST_RUNS {
            std::hint::black_box(fetch::evaluate(&plan, &tables));
        }
        println!("{:?} for each draw", started.elapsed() / COST_RUNS);
        let code = decoded.iter().filter(|one| one.mnemonic() != "s_code_end");
        let (shapes, outcomes) = (seen.shapes.len(), seen.outcomes.len());
        println!(
            "{}: {} loads, {} vertices compared, {} refused for their reach, {shapes} shapes, \
             {:?}, {outcomes} different results",
            named.name,
            plan.loads(),
            seen.compared,
            seen.too_far,
            seen.checks
        );
        assert_eq!(code.count(), seen.met.len(), "instructions not run");
    }
    assert_eq!(programs, 22);
}

/// Each format in each range check, in the module of the program with three loads.
#[test]
fn every_shape_gives_a_valid_module() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let programs = title::programs(&folder);
    let mut found = programs.iter();
    let named = found.find(|named| named.name == "sprite.shader:vertex");
    let program = &named.expect("sprite").program;
    let mut binary = program.binary(vec![0; 10]).expect("a binary");
    let mut modules = 0;
    for format in 1..128 {
        // One check per format, and all four over the formats.
        let word = (format % 4) << 28 | format << 12 | 0xfac;
        let Ok(shape) = BufferShape::of([0, 0, 0, word]) else {
            continue;
        };
        assert!(matches!(
            (format % 4, shape.range()),
            (0, RangeCheck::Structured)
                | (1, RangeCheck::Index)
                | (2, RangeCheck::NotEmpty)
                | (3, RangeCheck::Raw)
        ));
        binary.registers.buffer_shapes = vec![shape; 3];
        let compiled = shader::compile(&binary).unwrap_or_else(|error| panic!("{error}"));
        assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
        modules += 1;
    }
    println!("{modules} modules pass spirv-val");
    assert_eq!(modules, 63);
}
