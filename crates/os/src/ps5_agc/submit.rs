//! `sceAgcDriverSubmitDcb(description *)` and its `Agr` form: a graphics command buffer (its
//! address, then its size in words). reference-matched: rps5e `agc/driver.rs:107-140`, AnyPS5
//! `Submit/src/Dcb.cpp:160-180`. (rps5e refuses the `Agr` form unless asynchronous graphics is
//! set up; AnyPS5 does not.)
//!
//! **Nothing here runs a command buffer.** The executor is the PS4's and skips every `NOP`,
//! which would drop this console's flips with no error. A submit reads every packet's header
//! (`listing`), writes the buffer and the list to the dump folder, if there is one, and then
//! stops by name with the list. It never answers success.

mod listing;

use std::path::Path;

use super::{Row, refuse, value};
use crate::gnm_packets::read;
use crate::{Args, RegistryError};

const DCB: &str = "sceAgcDriverSubmitDcb";
const AGR: &str = "sceAgcDriverAgrSubmitDcb";
/// The folder the stopped submit's buffers are written to. Their contents are the title's, so
/// it belongs under the ignored `target`.
const DUMP: &str = "PSXRS_AGC_DUMP";
/// The most words a command buffer may have (its size has 20 bits in a jump packet).
const WORD_LIMIT: u32 = 0xf_ffff;

pub(super) const FUNCTIONS: [Row; 2] = [
    ("UglJIZjGssM", DCB, 1, |args| submit(args, DCB)),
    ("AhGvpITrf4M", AGR, 1, |args| submit(args, AGR)),
];

fn submit(args: &dyn Args, name: &'static str) -> Result<u64, RegistryError> {
    let description = value(args, 0);
    if description == 0 {
        return Ok(super::INVALID_ARGUMENT);
    }
    let words = read(args, description, 3)?;
    let address = u64::from(words[0]) | u64::from(words[1]) << 32;
    let count = words[2];
    if address == 0 || address & 3 != 0 || !(1..=WORD_LIMIT).contains(&count) {
        return Err(refuse(name, format!("{count} words at {address:#x}")));
    }
    let listing = listing::list(args, address, count)?;
    let saved = match std::env::var_os(DUMP) {
        None => format!("not saved ({DUMP} is not set)"),
        Some(folder) => match save(Path::new(&folder), &listing) {
            Ok(()) => format!("saved in {}", Path::new(&folder).display()),
            Err(error) => format!("not saved: {error}"),
        },
    };
    let detail = format!(
        "gfx10 command buffers do not run yet; {count} words at {address:#x} ({saved}):\n{}",
        listing.text
    );
    Err(refuse(name, detail))
}

fn save(folder: &Path, listing: &listing::Listing) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join("packets.txt"), &listing.text)?;
    for (address, words) in &listing.memory {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        std::fs::write(folder.join(format!("{address:012x}.bin")), bytes)?;
    }
    Ok(())
}
