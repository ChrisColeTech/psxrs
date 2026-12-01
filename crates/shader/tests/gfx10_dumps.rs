//! Opt-in: every program of a PS5 title decodes to its end and equals LLVM's listing. Set
//! `PSXRS_GFX10_TITLE` to the extracted title folder (and `PSXRS_LLVM_MC` if needed).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::llvm::{self, Line};
use gfx10_support::text;
use gfx10_support::title::{self, Named};
use shader::disassemble_gfx10;
use shader::gfx10::{Control, Encoding, Instruction, Operand};

/// `v_mov_b32` in SDWA form with an absolute source. LLVM has no float modifiers on a move, so
/// it decodes neither dword (docs/waves/RDNA.md says how the form was settled).
fn unknown_to_llvm(instruction: &Instruction) -> bool {
    instruction.mnemonic() == "v_mov_b32"
        && matches!(instruction.control, Control::Sdwa(_))
        && instruction.sources.iter().any(|source| source.absolute)
}

/// The absolute bit of an SDWA instruction's first source.
const ABSOLUTE_BYTE: usize = 6;
const ABSOLUTE_BIT: u8 = 1 << 5;

/// Checks everything but the absolute bit: without it, LLVM must read the same instruction.
fn compare_without_absolute(named: &Named, instruction: &Instruction, bytes: &[u8]) -> String {
    let mut plain = bytes.to_vec();
    plain[ABSOLUTE_BYTE] ^= ABSOLUTE_BIT;
    let listing = llvm::disassemble(named.program.shader.wave, &plain);
    let [line] = listing.lines.as_slice() else {
        return "LLVM does not read the form without its absolute bit".to_owned();
    };
    let mut expected = instruction.clone();
    expected.sources = vec![Operand::new(
        instruction.sources[0].register,
        instruction.sources[0].dwords,
    )];
    difference(&expected, &plain, line).unwrap_or_default()
}

/// The bytes as LLVM writes them. They differ in one field without a meaning: the third source
/// of a VOP3 instruction that has two, which is 0 in the title and the constant 0 (128) here.
fn as_llvm_writes(instruction: &Instruction, bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    if instruction.encoding == Encoding::Vop3 && instruction.sources.len() == 2 {
        let second = [bytes[4], bytes[5], bytes[6], bytes[7]];
        let second = u32::from_le_bytes(second);
        if second >> 18 & 0x1ff == 0 {
            bytes[4..8].copy_from_slice(&(second | 128 << 18).to_le_bytes());
        }
    }
    bytes
}

fn difference(instruction: &Instruction, bytes: &[u8], line: &Line) -> Option<String> {
    let ours = text::print(instruction);
    if ours == line.text && as_llvm_writes(instruction, bytes) == line.bytes {
        return None;
    }
    let (theirs, encoded) = (&line.text, &line.bytes);
    Some(format!(
        "ours {ours:?} {bytes:02x?}\nLLVM {theirs:?} {encoded:02x?}"
    ))
}

/// The instruction count, or the first difference.
fn compare(named: &Named, settled: &mut usize) -> Result<usize, String> {
    let code = &named.program.code;
    let wave = named.program.shader.wave;
    let decoded = disassemble_gfx10(wave, code).map_err(|error| error.to_string())?;
    let listing = llvm::disassemble(wave, code);
    let mut lines = listing.lines.iter();
    let mut end = 0;
    let mut undecoded = 0;
    for instruction in &decoded {
        let start = instruction.offset;
        assert_eq!(start, end);
        end = start + 4 * usize::from(instruction.dwords);
        let bytes = &code[start..end];
        let found = if unknown_to_llvm(instruction) {
            *settled += 1;
            undecoded += usize::from(instruction.dwords);
            Some(compare_without_absolute(named, instruction, bytes))
                .filter(|text| !text.is_empty())
        } else {
            let line = lines.next().ok_or("LLVM's listing ends early")?;
            difference(instruction, bytes, line)
        };
        if let Some(found) = found {
            return Err(format!("at word 0x{:x}:\n{found}", start / 4));
        }
    }
    let rest = lines.count();
    if end != code.len() || rest != 0 || undecoded != listing.undecoded {
        return Err(format!(
            "ends at 0x{end:x} of 0x{:x}; LLVM has {rest} more instructions and {} undecoded \
             dwords ({undecoded} expected)",
            code.len(),
            listing.undecoded
        ));
    }
    let ends = |instruction: &&Instruction| {
        instruction.encoding == Encoding::Sopp && instruction.mnemonic() == "s_endpgm"
    };
    if decoded.iter().rfind(ends).is_none() {
        return Err("no s_endpgm".to_owned());
    }
    Ok(decoded.len())
}

#[test]
fn every_program_of_the_title_equals_llvm() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let programs = title::programs(&folder);
    let mut failures = Vec::new();
    let mut settled = 0;
    for embedded in [false, true] {
        let set: Vec<&Named> = programs
            .iter()
            .filter(|named| named.embedded == embedded)
            .collect();
        let (mut matching, mut instructions) = (0, 0);
        for named in &set {
            match compare(named, &mut settled) {
                Ok(count) => {
                    matching += 1;
                    instructions += count;
                }
                Err(reason) => failures.push(format!("{}: {reason}", named.name)),
            }
        }
        let place = if embedded {
            "executable"
        } else {
            "shader files"
        };
        println!(
            "{place}: {matching} of {} programs decode to their end and equal LLVM ({}), \
             {instructions} instructions",
            set.len(),
            llvm::TARGET
        );
    }
    println!("instructions LLVM does not decode, checked without their absolute bit: {settled}");
    assert!(!programs.is_empty());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
