//! A program's code: where it ends in guest memory, and what running it could do.
//!
//! **The code ends where the program's footer says** (docs/waves/RDNA.md, "How the programs
//! are stored"). The footer comes after the code. It is found by its signature, the checksum
//! the draw's registers give the program, and the debug block that must be where the length
//! says the code ends.

use os::GuestAccess;
use shader::gfx10::{Control, Encoding, ExportTarget, Instruction, Operand, Register, WaveSize};

use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::services::renderer::stages;

/// Memory is read in pieces of a program's alignment, so no piece is partly unmapped.
const PIECE: usize = 0x100;

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at + 4)?;
    word.try_into().ok().map(u32::from_le_bytes)
}

/// The code in front of the footer at `footer`, if that is this program's.
fn before(bytes: &[u8], footer: usize, checksum: u32) -> Option<&[u8]> {
    let length = word(bytes, footer + FOOTER_CODE_BYTES)? as usize;
    // Constants the code reads may come before the debug block (GTA VI; shader's footer.rs).
    let constants = word(bytes, footer + FOOTER_DATA_BYTES)? as usize;
    let debug = length.checked_next_multiple_of(DEBUG_ALIGNMENT)?;
    let debug = debug
        .checked_add(constants)?
        .checked_next_multiple_of(DEBUG_ALIGNMENT)?;
    let matches = bytes.get(footer..)?.starts_with(&FOOTER_MAGIC)
        && word(bytes, footer + FOOTER_HASH) == Some(checksum)
        && length != 0
        && length.is_multiple_of(4)
        && debug < footer
        && bytes.get(debug..)?.starts_with(&DEBUG_MAGIC);
    matches.then(|| &bytes[..length])
}

/// The code of the program that starts at `start`: a draw's or a dispatch's.
pub(crate) fn read(start: u64, checksum: u32, memory: &dyn GuestAccess) -> Result<Vec<u8>, Error> {
    let missing = |reason: String| {
        refuse(format!(
            "the program at {start:#x}: no footer with the checksum {checksum:08x} follows \
             it{reason}"
        ))
    };
    let (mut bytes, mut next) = (Vec::new(), 0);
    while bytes.len() < PROGRAM_LIMIT {
        let at = start + bytes.len() as u64;
        match stages::read(memory, at, PIECE as u64) {
            Ok(piece) => bytes.extend(piece),
            Err(error) => return missing(format!(" ({error})")),
        }
        while next + FOOTER_BYTES <= bytes.len() {
            if let Some(code) = before(&bytes, next, checksum) {
                return Ok(code.to_vec());
            }
            next += 4;
        }
    }
    missing(String::new())
}

/// What VCC and EXEC hold, followed through code without jumps.
#[derive(Default)]
struct Masks {
    /// VCC holds the lanes the program started with: both halves.
    saved: bool,
    /// EXEC may have other lanes on than those.
    helping: bool,
}

impl Masks {
    /// Follows an instruction. Answers why EXEC can't be followed, when it can't. The only
    /// writes of EXEC that are followed turn on helper lanes while its lanes are saved, or put
    /// the saved ones back. **What the helper lanes do doesn't matter:** nothing but the first
    /// save may write VCC, so EXEC gets back exactly the bits it had. Their own results go to
    /// their own lanes or to other registers, and the export doesn't depend on those.
    fn follow(&mut self, instruction: &Instruction) -> Option<&'static str> {
        let (name, to) = (instruction.mnemonic(), instruction.destination);
        let moves = |register, source| {
            to.is_some_and(|to| (to.register, to.dwords) == (register, 2))
                && matches!(instruction.sources[..], [from] if from.register == source)
        };
        let written = || [to, instruction.carry].into_iter().flatten();
        // VCC comes after s105.
        let reaches_vcc = |to: Operand| match to.register {
            Register::VccLo | Register::VccHi => true,
            Register::Sgpr(first) => u32::from(first) + u32::from(to.dwords) > 106,
            _ => false,
        };
        if name == "s_mov_b64" && moves(Register::VccLo, Register::ExecLo) {
            self.saved = !self.helping;
        } else if name == "s_wqm_b64" && moves(Register::ExecLo, Register::ExecLo) && self.saved {
            self.helping = true;
        } else if name == "s_mov_b64" && moves(Register::ExecLo, Register::VccLo) && self.saved {
            self.helping = false;
        } else if name.contains("saveexec")
            || instruction.operation.writes_only_exec()
            || written().any(|to| matches!(to.register, Register::ExecLo | Register::ExecHi))
        {
            return Some("a write of EXEC that doesn't keep or put back its saved lanes");
        } else if written().any(reaches_vcc) {
            self.saved = false;
        }
        None
    }
}

/// Why this pixel program's translation isn't asked which of its lanes are kept. `None` when it
/// may be. It is decoded for both wave sizes, as in `effect`.
/// - **EXEC at an export that isn't exactly what it was at the start** (`Masks`). The
///   translation follows one lane that was on, and not what helper lanes write.
/// - **An export without the valid mask, or no export.** The translation only discards at an
///   export with it. What the console does with a lane that is off and reaches no such export
///   isn't settled here.
/// - **A jump:** a lane could end before the export.
/// - **`v_readfirstlane_b32`:** its rule was reported wrong twice (W-SHADERS). The second fix,
///   for values loaded from memory, is on main (`bc6c5c6`). It is still refused here until the
///   merged rule has been checked against this check.
pub(super) fn unfollowed(code: &[u8]) -> Result<Option<String>, Error> {
    for wave in [WaveSize::Wave64, WaveSize::Wave32] {
        let decoded = shader::disassemble_gfx10(wave, code);
        let decoded = decoded.map_err(|error| Error::Shader(error.to_string()))?;
        let (mut exports, mut masks) = (0, Masks::default());
        for instruction in &decoded {
            let name = instruction.mnemonic();
            let unfollowed = masks.follow(instruction);
            let what = match instruction.control {
                _ if unfollowed.is_some() => unfollowed.unwrap_or_default(),
                Control::Export {
                    valid_mask: false, ..
                } => "an export without the valid mask",
                Control::Export { .. } if masks.helping => "an export with helper lanes on",
                Control::Export { .. } => {
                    exports += 1;
                    continue;
                }
                _ if name.contains("readfirstlane") => "a lane rule that isn't settled",
                _ if name.contains("branch") || name.contains("pc_b64") => "a jump",
                _ => continue,
            };
            return Ok(Some(format!("{what}: {name} at {:#x}", instruction.offset)));
        }
        if exports == 0 {
            return Ok(Some("no export".to_owned()));
        }
    }
    Ok(None)
}

/// Why running this pixel program could change something in a draw that writes no colour:
/// it stores to memory, exports something other than colour, or changes which lanes are on
/// (a discard). `None` when it could not. It is decoded for both wave sizes, because such a
/// draw may leave the register that has it without a settled value.
pub(super) fn effect(code: &[u8]) -> Result<Option<String>, Error> {
    for wave in [WaveSize::Wave64, WaveSize::Wave32] {
        let decoded = shader::disassemble_gfx10(wave, code);
        let decoded = decoded.map_err(|error| Error::Shader(error.to_string()))?;
        for instruction in &decoded {
            let name = instruction.mnemonic();
            let writes_exec = [instruction.destination, instruction.carry]
                .iter()
                .flatten()
                .any(|to| matches!(to.register, Register::ExecLo | Register::ExecHi));
            let harmless = match (instruction.encoding, instruction.control) {
                (Encoding::Exp, Control::Export { target, .. }) => {
                    matches!(target, ExportTarget::Color(_))
                }
                (Encoding::Mubuf | Encoding::Mimg, _) => {
                    name.contains("load") || name.contains("sample")
                }
                (Encoding::Sopp, _) => !name.contains("sendmsg"),
                _ => !name.contains("saveexec"),
            };
            if !harmless || writes_exec || instruction.operation.writes_only_exec() {
                let at = instruction.offset;
                return Ok(Some(format!("{name} at {at:#x}")));
            }
        }
    }
    Ok(None)
}
