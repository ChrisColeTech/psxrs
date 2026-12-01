//! Changes to packets already in a command buffer (the table packets' are in `registers`).
//! Each answers 0, or the invalid-packet error for another packet, which is left alone.
//!
//! reference-matched: rps5e `agc/patch.rs:40-60,400-560`, AnyPS5
//! `Patch/src/{QueueEndOfPipeAction,WaitRegMem}.cpp`, `Misc/src/PacketInfo.cpp`: the same
//! words. AnyPS5 stops on a wrong packet, but for a data write, where it answers this error.
//! An address one masks and the other refuses stops by name. A release that only interrupts
//! or writes GDS is patched as it is by both.

use super::memory::{ADDRESS_LIMIT, RELEASE, WRITE_DATA};
use super::object::word;
use super::packets::{high, low};
use super::registers::{INVALID_PACKET, is_packet};
use super::waits::{NOTE, NOTE_REGISTER, WAIT, WAIT_BEGIN, WAIT_WIDE, WAIT_WIDE_BEGIN};
use super::{INVALID_ARGUMENT, Row, refuse, value};
use crate::gnm_packets::{read, write};
use crate::{Args, RegistryError};

const PAYLOAD: &str = "sceAgcGetDataPacketPayloadAddress_0090";
const RELEASE_ADDRESS: &str = "sceAgcQueueEndOfPipeActionPatchAddress";
const WAIT_ADDRESS: &str = "sceAgcWaitRegMemPatchAddress";
const WRITE_ADDRESS: &str = "sceAgcWriteDataPatchSetAddressOrOffset";
/// A one-word `NOP`'s count: it has no data.
const NO_DATA: u32 = 0x3fff_0000;
const WAIT_NOTE_WORDS: usize = 4;

pub(super) const FUNCTIONS: [Row; 4] = [
    ("V++UgBtQhn0", PAYLOAD, 3, payload),
    ("0fWWK5uG9rQ", RELEASE_ADDRESS, 2, release_address),
    ("3KDcnM3lrcU", WAIT_ADDRESS, 2, wait_address),
    ("fPSCdQxgpSw", WRITE_ADDRESS, 2, write_address),
];

/// `(address *, packet, kind)`: where a packet's data is. Kind 0 is a `NOP`, whose data follows
/// its header; any other is a register write, whose data follows the register.
fn payload(args: &dyn Args) -> Result<u64, RegistryError> {
    let (out, packet) = (value(args, 0), value(args, 1));
    if out == 0 || packet == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let data = match low(value(args, 2)) {
        0 if word(args, packet)? & NO_DATA == NO_DATA => 0,
        0 => packet + 4,
        _ => packet + 8,
    };
    args.write_memory(out, &data.to_le_bytes())?;
    Ok(0)
}

fn refuse_address(name: &'static str, address: u64) -> RegistryError {
    refuse(name, format!("address {address:#x}"))
}

/// `(packet, address)`.
fn release_address(args: &dyn Args) -> Result<u64, RegistryError> {
    let (packet, address) = (value(args, 0), value(args, 1));
    if !is_packet(args, packet, RELEASE)? {
        return Ok(INVALID_PACKET);
    }
    let wide = matches!(word(args, packet + 8)? >> 29, 2 | 3);
    if address == 0 || address & if wide { 7 } else { 3 } != 0 {
        return Err(refuse_address(RELEASE_ADDRESS, address));
    }
    write(args, packet + 12, &[low(address), high(address)])?;
    Ok(0)
}

/// `(packet, address)`.
fn write_address(args: &dyn Args) -> Result<u64, RegistryError> {
    let (packet, address) = (value(args, 0), value(args, 1));
    if !is_packet(args, packet, WRITE_DATA)? {
        return Ok(INVALID_PACKET);
    }
    if address & 3 != 0 {
        return Err(refuse_address(WRITE_ADDRESS, address));
    }
    write(args, packet + 8, &[low(address), high(address)])?;
    Ok(0)
}

/// `(first note, address)`: changes the note's address and the wait's.
fn wait_address(args: &dyn Args) -> Result<u64, RegistryError> {
    let (note, address) = (value(args, 0), value(args, 1));
    if note == 0 {
        return Ok(INVALID_PACKET);
    }
    let words = read(args, note, WAIT_NOTE_WORDS + 4)?;
    let begin = words[2] & 0xffff_0000;
    let wait = words[WAIT_NOTE_WORDS] >> 8 & 0xff;
    let wide = match (begin, wait) {
        (WAIT_BEGIN, WAIT) => false,
        (WAIT_WIDE_BEGIN, WAIT_WIDE) => true,
        _ => return Ok(INVALID_PACKET),
    };
    if words[1] != NOTE_REGISTER || words[0] & 0xff != NOTE {
        return Ok(INVALID_PACKET);
    }
    if address >= ADDRESS_LIMIT || address & if wide { 7 } else { 3 } != 0 {
        return Err(refuse_address(WAIT_ADDRESS, address));
    }
    write(args, note + 8, &[begin | high(address), low(address)])?;
    write(args, note + 24, &[low(address), high(address)])?;
    Ok(0)
}
