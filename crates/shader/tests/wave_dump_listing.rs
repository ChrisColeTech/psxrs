//! **Diagnostic, opt-in.** With `PSXRS_DIAG_WAVE_DUMP` naming a program the GPU's compute dump
//! wrote (`<hash>.bin`, beside its `<hash>.txt`: `PSXRS_DIAG_COMPUTE_DUMP`), prints its
//! instructions (byte, mnemonic, operands) and what the wave model makes of it with the
//! dump's group size, `COMPUTE_PGM_RSRC2` and user data: its image bindings and the paths of
//! their T#s and S#s, or its refusal. `PSXRS_DIAG_WAVE_FROM`/`_TO` limit the listing to a byte
//! range; `PSXRS_DIAG_WAVE_SPIRV` names a file the module is written to. Nothing is checked; it passes unless the files can't be read. llvm-mc can't
//! disassemble gfx7, which is why this exists (docs/waves/M7.md §14).
#![allow(clippy::expect_used, clippy::panic)]

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_wave};

fn number(text: &str) -> u32 {
    let text = text.trim_start_matches("0x");
    u32::from_str_radix(text, 16).expect("a hex word")
}

fn bound(name: &str, default: usize) -> usize {
    std::env::var(name).map_or(default, |it| number(&it) as usize)
}

#[test]
fn list_a_dumped_compute_program() {
    let Ok(path) = std::env::var("PSXRS_DIAG_WAVE_DUMP") else {
        println!("skipped: set PSXRS_DIAG_WAVE_DUMP to a dumped <hash>.bin");
        return;
    };
    let code = std::fs::read(&path).expect("the program's bytes");
    let text = std::fs::read_to_string(path.replace(".bin", ".txt")).expect("its .txt");
    let (mut group, mut resources, mut user) = ([64, 1, 1], 0, Vec::new());
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("group", rest)) => {
                let words: Vec<u32> = (rest.trim_matches(['[', ']']).split(", "))
                    .map(|it| it.parse().expect("a group size"))
                    .collect();
                group = [words[0], words[1], words[2]];
            }
            Some(("resources", rest)) => resources = number(rest),
            Some(("user", rest)) => user = rest.split(' ').map(number).collect(),
            _ => {}
        }
    }
    let (from, to) = (
        bound("PSXRS_DIAG_WAVE_FROM", 0),
        bound("PSXRS_DIAG_WAVE_TO", usize::MAX),
    );
    let listed = shader::disassemble(Generation::Gfx7, &code).expect("decodes");
    for it in listed.iter().filter(|it| (from..to).contains(&it.offset)) {
        let sources = it.sources.iter().filter(|it| **it != shader::Operand::None);
        let sources: Vec<String> = sources.map(|it| format!("{it:?}")).collect();
        let (at, name, to) = (it.offset, it.mnemonic(), it.destination);
        println!("{at:#06x} {name} {to:?} <- {}", sources.join(", "));
    }
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = group;
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code,
        registers,
    };
    match compile_wave(&binary, resources) {
        Ok(module) => {
            println!("wave model: {} words", module.spirv.len());
            if let Ok(out) = std::env::var("PSXRS_DIAG_WAVE_SPIRV") {
                let bytes: Vec<u8> = module
                    .spirv
                    .iter()
                    .flat_map(|it| it.to_le_bytes())
                    .collect();
                std::fs::write(out, bytes).expect("the module written");
            }
            for image in &module.images {
                println!("  image {image:?}");
            }
        }
        Err(error) => println!("wave model refuses: {error}"),
    }
}
