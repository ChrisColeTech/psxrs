//! A program's code: where it ends in guest memory.
//!
//! **The code ends where the program's footer says** (docs/waves/RDNA.md, "How the programs
//! are stored"). The footer comes after the code. It is found by its signature, the checksum
//! the draw's registers give the program, and the debug block that must be where the length
//! says the code ends.

use os::GuestAccess;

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
