//! What feeds `v_sin_f32` and `v_cos_f32` in the real programs: the evidence for whether the
//! hardware takes its angle in turns or in radians. A compiler that targets a turns-based
//! instruction multiplies a radian angle by 1/(2 pi) first. Opt-in through
//! `PSXRS_SHADER_CENSUS`; `PSXRS_EVIDENCE=1` writes the summary under `docs/waves/evidence/`.
//! Programs are decoded with the crate's decoder; nothing scans raw bytes.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use shader::{Class, Generation, Instruction, Operand, disassemble};

const V_SIN_F32: u16 = 437;
const V_COS_F32: u16 = 438;
const V_FRACT_F32: u16 = 416;
/// Constants a conversion between radians and turns would use.
const NAMED: [(f32, &str); 5] = [
    (0.159_154_94, "1/(2 pi)"),
    (0.318_309_87, "1/pi"),
    (std::f32::consts::TAU, "2 pi"),
    (std::f32::consts::PI, "pi"),
    (0.636_619_75, "2/pi"),
];

/// The instruction before `index` that last wrote the vector register `register`. Only
/// single-register vector writes are followed; anything else that could have written it
/// (a load into a register range) is reported as unknown by the caller.
fn writer(instructions: &[Instruction], index: usize, register: u8) -> Option<&Instruction> {
    instructions[..index].iter().rev().find(|candidate| {
        candidate.class == Class::Vop && candidate.destination == Operand::Vgpr(register)
    })
}

fn constant_name(bits: u32) -> Option<&'static str> {
    let value = f32::from_bits(bits).abs();
    NAMED
        .iter()
        .find(|(named, _)| (value - named).abs() <= named * 1e-6)
        .map(|(_, name)| *name)
}

/// How the feeding instruction reads: its mnemonic and the named constant it uses, if any.
fn describe(feeder: Option<&Instruction>) -> String {
    let Some(feeder) = feeder else {
        return "not written by a vector instruction (an input or a load)".to_owned();
    };
    let named = feeder.sources.iter().find_map(|source| match source {
        Operand::Constant(bits) => constant_name(*bits),
        _ => None,
    });
    let constant = feeder
        .sources
        .iter()
        .any(|source| matches!(source, Operand::Constant(_)));
    match (named, constant) {
        (Some(name), _) => format!("{} by {name}", feeder.mnemonic()),
        (None, true) => format!("{} by another constant", feeder.mnemonic()),
        (None, false) => format!("{} of registers only", feeder.mnemonic()),
    }
}

#[test]
fn census_of_what_feeds_sine_and_cosine_when_enabled() {
    let mut feeders: BTreeMap<String, u64> = BTreeMap::new();
    let (mut programs, mut with_trig, mut uses) = (0_u64, 0_u64, 0_u64);
    support::dumps::distinct_programs(&mut |_, _, code| {
        programs += 1;
        let Ok(instructions) = disassemble(Generation::Gfx7, code) else {
            return;
        };
        let mut found = false;
        for (index, instruction) in instructions.iter().enumerate() {
            let trig = instruction.class == Class::Vop
                && [V_SIN_F32, V_COS_F32].contains(&instruction.opcode);
            let (true, Operand::Vgpr(source)) = (trig, instruction.sources[0]) else {
                continue;
            };
            found = true;
            uses += 1;
            let feeder = writer(&instructions, index, source);
            // A range reduction (`v_fract_f32`) sits between the scaling and the function:
            // look through it to what it reduces.
            let reduced = feeder.and_then(|fract| match (fract.opcode, fract.sources[0]) {
                (V_FRACT_F32, Operand::Vgpr(inner)) => {
                    let position = instructions.iter().position(|i| i.offset == fract.offset)?;
                    Some(writer(&instructions, position, inner))
                }
                _ => None,
            });
            let text = match reduced {
                Some(inner) => format!("v_fract_f32 of: {}", describe(inner)),
                None => describe(feeder),
            };
            *feeders.entry(text).or_default() += 1;
        }
        with_trig += u64::from(found);
    });
    if programs == 0 {
        return;
    }
    let mut out = String::new();
    writeln!(
        out,
        "W-X7 sine/cosine feeder census. PSXRS_SHADER_CENSUS=<dumps> cargo test --release -p \
         shader --test sincos_dumps -- --nocapture\ndistinct programs {programs}; with v_sin_f32 \
         or v_cos_f32: {with_trig}; uses {uses}\nthe instruction that last wrote the source \
         register of each use:"
    )
    .expect("write");
    let mut rows: Vec<_> = feeders.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (what, count) in &rows {
        writeln!(out, "{count:>6}  {what}").expect("write");
    }
    let turns: u64 = rows
        .iter()
        .filter(|(what, _)| what.ends_with("by 1/(2 pi)"))
        .map(|(_, count)| **count)
        .sum();
    writeln!(
        out,
        "fed by a multiply by 1/(2 pi): {turns} of {uses} ({:.1}%)",
        100.0 * turns as f64 / uses.max(1) as f64
    )
    .expect("write");
    println!("{out}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/waves/evidence/x7-sincos-census.txt");
        std::fs::write(evidence, out).expect("write evidence");
    }
}
