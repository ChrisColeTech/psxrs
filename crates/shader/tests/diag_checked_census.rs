//! **Diagnostic, opt-in (scratch for the M7 diagnosis).** With `PSXRS_DIAG_CENSUS_DIR` naming a
//! folder of compute dumps (`PSXRS_DIAG_COMPUTE_DUMP`), compiles each program both ways: the
//! wave model and the checked per-invocation path, and prints words and refusals.
#![allow(clippy::expect_used, clippy::panic)]

use shader::{
    Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch, compile_wave,
};

fn number(text: &str) -> u32 {
    u32::from_str_radix(text.trim_start_matches("0x"), 16).expect("a hex word")
}

#[test]
fn census_of_dumped_compute_programs() {
    let Ok(dir) = std::env::var("PSXRS_DIAG_CENSUS_DIR") else {
        println!("skipped");
        return;
    };
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("dir")
        .filter_map(|it| it.ok().map(|it| it.path()))
        .filter(|it| it.extension().is_some_and(|it| it == "bin"))
        .collect();
    paths.sort();
    for path in paths {
        let code = std::fs::read(&path).expect("bytes");
        let text = std::fs::read_to_string(path.with_extension("txt")).expect("txt");
        let (mut group, mut resources, mut user) = ([64, 1, 1], 0, Vec::new());
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("group", rest)) => {
                    let w: Vec<u32> = (rest.trim_matches(['[', ']']).split(", "))
                        .map(|it| it.parse().expect("n"))
                        .collect();
                    group = [w[0], w[1], w[2]];
                }
                Some(("resources", rest)) => resources = number(rest),
                Some(("user", rest)) => user = rest.split(' ').map(number).collect(),
                _ => {}
            }
        }
        let mut registers = ShaderRegisters::compute(user);
        registers.workgroup_size = group;
        registers.dispatch = shader::DispatchEntry::of(Generation::Gfx7, resources).ok();
        let binary = ShaderBinary {
            generation: Generation::Gfx7,
            stage: ShaderStage::Compute,
            code: code.clone(),
            registers,
        };
        let count = shader::disassemble(Generation::Gfx7, &code).map_or(0, |it| it.len());
        let wave = match compile_wave(&binary, resources) {
            Ok(module) => format!("wave {} words", module.spirv.len()),
            Err(error) => format!("wave refuses: {error}"),
        };
        let checked = match compile_dispatch(&binary) {
            Ok(module) => format!("checked {} words", module.words_to_validate().len()),
            Err(error) => {
                let text = format!("{error}");
                format!("checked refuses: {}", &text[..text.len().min(140)])
            }
        };
        let name = path.file_stem().expect("stem").to_string_lossy();
        println!("{name} {count} instr | {wave} | {checked}");
    }
}
