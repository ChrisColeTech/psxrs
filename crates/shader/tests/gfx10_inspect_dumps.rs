//! Opt-in: writes every program of a PS5 title as a listing, with its registers, to
//! `target/shader-gfx10-listings/`. Set `PSXRS_GFX10_TITLE` to the extracted title folder. The
//! listings hold game code: they stay under `target`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::fmt::Write as _;
use std::path::Path;

use gfx10_support::text;
use gfx10_support::title::{self, Named};
use shader::{AgcRegister, AgcSemantic, compile_dispatch, disassemble_gfx10};

fn registers(list: &mut String, name: &str, registers: &[AgcRegister]) {
    for register in registers {
        let AgcRegister { index, value } = register;
        writeln!(list, "; {name} 0x{index:03x} = 0x{value:08x}").expect("write");
    }
}

fn semantics(list: &mut String, name: &str, semantics: &[AgcSemantic]) {
    for semantic in semantics {
        let (id, register, elements) = (
            semantic.id(),
            semantic.hardware_mapping(),
            semantic.elements(),
        );
        writeln!(
            list,
            "; {name} id {id} at {register}, {elements} elements (0x{:08x})",
            semantic.0
        )
        .expect("write");
    }
}

fn listing(named: &Named) -> String {
    let shader = &named.program.shader;
    let mut list = format!("; {} {:?} {:?}\n", named.name, shader.stage, shader.wave);
    registers(&mut list, "context", &shader.context);
    registers(&mut list, "shader", &shader.shader);
    writeln!(list, "; {:x?}", shader.specials).expect("write");
    semantics(&mut list, "input", &shader.inputs);
    semantics(&mut list, "output", &shader.outputs);
    let decoded = match disassemble_gfx10(shader.wave, &named.program.code) {
        Ok(decoded) => decoded,
        Err(error) => {
            // LLVM's listing, for a program this decoder doesn't read to its end, after the
            // dwords where it stops (LLVM drops a dword it can't read, so its places drift).
            writeln!(list, "; this decoder stops: {error}; LLVM's listing").expect("write");
            if let shader::Error::Decode { offset, .. } = error {
                let words = named.program.code.get(offset..).unwrap_or_default();
                let words: Vec<String> = words
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .take(3)
                    .map(|word| format!("{:08x}", u32::from_le_bytes(*word)))
                    .collect();
                writeln!(list, "; dwords there: {}", words.join(" ")).expect("write");
            }
            let mut place = 0;
            for line in gfx10_support::llvm::disassemble(shader.wave, &named.program.code).lines {
                writeln!(list, "{:04x}  {}", place / 4, line.text).expect("write");
                place += line.bytes.len();
            }
            return list;
        }
    };
    for instruction in &decoded {
        let word = instruction.offset / 4;
        writeln!(list, "{word:04x}  {}", text::print(instruction)).expect("write");
    }
    dispatch_summary(&mut list, named);
    list
}

/// A compute program's dispatch module, as its dispatches compile it with zero user data:
/// its stores at counters' slots, or why it doesn't compile.
fn dispatch_summary(list: &mut String, named: &Named) {
    let module = (named.program.user_data_count())
        .and_then(|count| named.program.binary(vec![0; count]))
        .and_then(|binary| compile_dispatch(&binary));
    let line = match module {
        Ok(module) => format!(
            "dispatch module: {} slot stores",
            module.program().slots.len()
        ),
        Err(error) => format!("no dispatch module: {error}"),
    };
    writeln!(list, "; {line}").expect("write");
}

#[test]
fn list_the_title() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-gfx10-listings");
    std::fs::create_dir_all(&target).expect("create the folder");
    // `PSXRS_GFX10_ONLY` lists the programs to write, by name, separated by commas.
    let only = std::env::var("PSXRS_GFX10_ONLY").ok();
    let wanted = |name: &str| {
        only.as_ref()
            .is_none_or(|only| only.split(',').any(|n| n == name))
    };
    for named in title::programs(&folder) {
        // A name may also be the program's hash, as a stopped dispatch names it.
        let hash = format!("{:08x}", named.program.hash);
        if !wanted(&named.name) && !wanted(&hash) {
            continue;
        }
        let name = named.name.replace([':', '@'], "_");
        std::fs::write(target.join(name + ".txt"), listing(&named)).expect("write a listing");
    }
}
