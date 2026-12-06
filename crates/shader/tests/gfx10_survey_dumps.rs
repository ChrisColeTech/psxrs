//! Opt-in: what translating a PS5 title's programs will need. Set `PSXRS_GFX10_TITLE` to the
//! extracted title folder. It prints counts and opcode names, and no program's operands except
//! those of the primitive prologue, which every vertex program shares.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::{BTreeMap, BTreeSet};

use gfx10_support::text;
use gfx10_support::title::{self, Named};
use shader::gfx10::{Control, Encoding, ExportTarget, Instruction, Register};
use shader::{AgcStage, Class, disassemble_gfx10, has_translation, mnemonic};

type Counts = BTreeMap<String, (usize, BTreeSet<usize>)>;

/// Whether the gfx7 opcode of the same name has a rule: `None` when there is no such opcode.
/// This is a starting list for R2, not a claim that the meaning is the same.
fn rule_for_the_name(instruction: &Instruction) -> Option<bool> {
    let class = match instruction.encoding {
        Encoding::Sop2 => Class::Sop2,
        Encoding::Sop1 => Class::Sop1,
        Encoding::Sopc => Class::Sopc,
        Encoding::Sopp => Class::Sopp,
        Encoding::Sopk => Class::Sopk,
        Encoding::Smem => Class::Smrd,
        Encoding::Vop1 | Encoding::Vop2 | Encoding::Vopc | Encoding::Vop3 => Class::Vop,
        Encoding::Vintrp => Class::Vintrp,
        Encoding::Mubuf => Class::Mubuf,
        Encoding::Mtbuf => Class::Mtbuf,
        Encoding::Mimg => Class::Mimg,
        Encoding::Exp => Class::Exp,
        Encoding::Ds => Class::Ds,
        // gfx7 has no global loads and no packed math.
        Encoding::Flat | Encoding::Vop3p => return None,
    };
    if class == Class::Exp {
        return Some(true);
    }
    let opcode = (0..512).find(|opcode| mnemonic(class, *opcode) == instruction.mnemonic())?;
    Some(has_translation(&shader::Instruction {
        offset: 0,
        dwords: 1,
        class,
        opcode,
        destination: shader::Operand::None,
        sources: [shader::Operand::None; 4],
        control: shader::Control::None,
    }))
}

fn form(instruction: &Instruction) -> &'static str {
    match (instruction.encoding, instruction.control) {
        (_, Control::Sdwa(_)) => " (SDWA)",
        (_, Control::Image(control)) if control.non_sequential => " (NSA)",
        (Encoding::Vop3, _) => " (VOP3)",
        _ => "",
    }
}

/// What an instruction uses whose meaning or encoding gfx10 changed or added.
fn changes(instruction: &Instruction) -> Vec<String> {
    let mut found = Vec::new();
    let mut add = |text: &str| found.push(text.to_owned());
    if instruction.operation.writes_only_exec() {
        add("v_cmpx_* (writes EXEC only)");
    }
    for source in instruction.destination.iter().chain(&instruction.sources) {
        match source.register {
            Register::Null => add("null register operand"),
            Register::Float(0x3e22_f983) => add("inline 1/(2 pi)"),
            Register::Sgpr(104..) => add("s104 or s105"),
            Register::Scc => add("SCC operand"),
            Register::Literal(_) if instruction.encoding == Encoding::Vop3 => {
                add("literal in VOP3");
            }
            _ => {}
        }
    }
    match instruction.control {
        Control::Sdwa(_) => {
            add("SDWA form");
            if instruction
                .sources
                .iter()
                .any(|source| !matches!(source.register, Register::Vgpr(_)))
            {
                add("SDWA with a scalar or constant source");
            }
        }
        Control::ScalarMemory { .. } => add("scalar load (offset in bytes)"),
        Control::Buffer(_) => add("buffer access (gfx10 V#)"),
        Control::Image(control) => {
            add(&format!("image dimension {:?}", control.dimension));
            add(&format!(
                "image addresses {}",
                if control.non_sequential {
                    "NSA"
                } else {
                    "in sequence"
                }
            ));
        }
        Control::Wait { .. } => add("s_waitcnt (fields moved)"),
        Control::Message { .. } => add("s_sendmsg"),
        Control::Export {
            target: ExportTarget::Primitive,
            ..
        } => add("primitive export"),
        _ => {}
    }
    found
}

fn count(counts: &mut Counts, key: String, program: usize) {
    let entry = counts.entry(key).or_default();
    entry.0 += 1;
    entry.1.insert(program);
}

fn print_counts(title: &str, counts: &Counts) {
    println!("{title} (uses / programs)");
    for (key, (uses, programs)) in counts {
        println!("  {key}: {uses} / {}", programs.len());
    }
}

/// A vertex program from its start to the shift that leaves EXEC with the vertex lanes, which
/// comes after the one for the primitive lanes and the primitive export.
fn prologue(instructions: &[Instruction]) -> Vec<String> {
    let masks: Vec<usize> = (0..instructions.len())
        .filter(|index| instructions[*index].mnemonic() == "s_lshr_b64")
        .collect();
    let [_, end] = masks.as_slice() else {
        panic!("{} shifts of EXEC", masks.len());
    };
    let exported = instructions[..*end].iter().any(|instruction| {
        matches!(
            instruction.control,
            Control::Export {
                target: ExportTarget::Primitive,
                ..
            }
        )
    });
    assert!(exported, "the primitive export comes after both shifts");
    instructions[..=*end].iter().map(text::print).collect()
}

fn survey(title: &str, programs: &[&Named]) {
    println!("== {title}: {} programs", programs.len());
    let (mut missing, mut changed, mut waves) = (Counts::new(), Counts::new(), Counts::new());
    let mut prologues: BTreeMap<Vec<String>, Vec<&str>> = BTreeMap::new();
    let mut total = 0;
    for (index, named) in programs.iter().enumerate() {
        let shader = &named.program.shader;
        let wave = format!("{:?} {:?}", shader.stage, shader.wave);
        count(&mut waves, wave, index);
        let instructions =
            disassemble_gfx10(shader.wave, &named.program.code).expect("a decodable program");
        total += instructions.len();
        for instruction in &instructions {
            let name = format!("{}{}", instruction.mnemonic(), form(instruction));
            match rule_for_the_name(instruction) {
                Some(true) => {}
                Some(false) => count(&mut missing, format!("{name}, gfx7 opcode, no rule"), index),
                None => count(
                    &mut missing,
                    format!("{name}, not in the gfx7 table"),
                    index,
                ),
            }
            for change in changes(instruction) {
                count(&mut changed, change, index);
            }
        }
        if shader.stage == AgcStage::Geometry {
            let list = prologue(&instructions);
            prologues.entry(list).or_default().push(&named.name);
        }
    }
    println!("{total} instructions");
    print_counts("stage and wave size", &waves);
    print_counts("no rule under this name", &missing);
    print_counts("changed or new on gfx10", &changed);
    for (list, names) in &prologues {
        println!("primitive prologue of {} programs: {names:?}", names.len());
        for line in list {
            println!("  {line}");
        }
    }
}

#[test]
fn survey_the_title() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let programs = title::programs(&folder);
    let pick = |embedded| -> Vec<&Named> {
        let kept = programs.iter().filter(|named| named.embedded == embedded);
        kept.collect()
    };
    survey("shader files", &pick(false));
    survey("executable", &pick(true));
}
