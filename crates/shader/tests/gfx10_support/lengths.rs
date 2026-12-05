//! The length of any gfx10 instruction and the key of its form, from its encoding alone: for
//! walking a program past instructions this decoder refuses. LLVM names each key once
//! (`llvm::disassemble` on a sample), and the scan checks these lengths against the decoder's
//! and LLVM's on whole programs.
//!
//! Lengths: the RDNA 1 ISA's encodings, as LLVM 23's gfx1013 tables have them. A 32-bit
//! encoding gains a literal dword when a source is 255; VOP1, VOP2 and VOPC gain one for SDWA
//! (249) and DPP (250, 233, 234) too; MIMG gains its NSA address dwords.

const LITERAL: u32 = 255;
/// VOP2's `madmk`, `madak`, `fmamk` and `fmaak` (f32 and f16), whose constant always follows.
const VOP2_CONSTANT: [u32; 6] = [0x20, 0x21, 0x2c, 0x2d, 0x37, 0x38];
/// SOPK `s_setreg_imm32_b32`.
const SETREG_IMMEDIATE: u32 = 0x15;

/// The form's key and its length in dwords, or why the word has no encoding.
pub fn form(words: &[u32]) -> Result<(String, usize), String> {
    let word = *words.first().ok_or("no word")?;
    let field = |shift: u32, bits: u32| word >> shift & ((1 << bits) - 1);
    let literal = |sources: &[u32]| usize::from(sources.contains(&LITERAL));
    let (name, opcode, dwords) = match word >> 23 {
        0x17d => ("sop1", field(8, 8), 1 + literal(&[field(0, 8)])),
        0x17e => (
            "sopc",
            field(16, 7),
            1 + literal(&[field(0, 8), field(8, 8)]),
        ),
        0x17f => ("sopp", field(16, 7), 1),
        _ if word >> 28 == 0xb => {
            let opcode = field(23, 5);
            ("sopk", opcode, 1 + usize::from(opcode == SETREG_IMMEDIATE))
        }
        _ if word >> 30 == 0b10 => (
            "sop2",
            field(23, 7),
            1 + literal(&[field(0, 8), field(8, 8)]),
        ),
        _ if word >> 31 == 0 => return Ok(vector(word)),
        _ => {
            let second = *words.get(1).ok_or("a 64-bit encoding cut short")?;
            let sources = [second & 0x1ff, second >> 9 & 0x1ff, second >> 18 & 0x1ff];
            match word >> 26 {
                0x32 => ("vintrp", field(16, 2), 1),
                0x33 => ("vop3p", field(16, 7), 2 + literal(&sources)),
                0x35 => ("vop3", field(16, 10), 2 + literal(&sources)),
                0x36 => ("ds", field(18, 8), 2),
                0x37 => ("flat", field(18, 7), 2),
                0x38 => ("mubuf", field(18, 8), 2),
                0x3a => ("mtbuf", field(16, 3) | (second >> 21 & 1) << 3, 2),
                0x3c => (
                    "mimg",
                    field(18, 7) | field(0, 1) << 7,
                    2 + field(1, 2) as usize,
                ),
                0x3d => ("smem", field(18, 8), 2),
                0x3e => ("exp", 0, 2),
                prefix => return Err(format!("prefix 0x{prefix:x} of 0x{word:08x}")),
            }
        }
    };
    Ok((format!("{name} {opcode:#x}"), dwords))
}

fn vector(word: u32) -> (String, usize) {
    let source = word & 0x1ff;
    let (name, opcode) = match word >> 25 {
        0x3f => ("vop1", word >> 9 & 0xff),
        0x3e => ("vopc", word >> 17 & 0xff),
        _ => ("vop2", word >> 25 & 0x3f),
    };
    let (form, extra) = match source {
        LITERAL => ("", 1),
        0xf9 => (" sdwa", 1),
        0xfa => (" dpp16", 1),
        0xe9 | 0xea => (" dpp8", 1),
        _ => ("", 0),
    };
    let constant = name == "vop2" && VOP2_CONSTANT.contains(&opcode);
    // Its constant is the literal a source of 255 names, so there is one either way.
    let extra = if constant { 1 } else { extra };
    (format!("{name} {opcode:#x}{form}"), 1 + extra)
}
