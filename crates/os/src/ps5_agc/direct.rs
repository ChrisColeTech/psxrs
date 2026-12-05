//! Registers written straight into the command buffer, one at a time or from a list, and two
//! patches of packets the other files build.
//!
//! - `SetCxRegisterDirect` / `SetUcRegisterDirect` `(buffer, {u32 register, u32 value})`, the
//!   pair passed by value in one argument: a 3-word set packet (the register's low 16 bits).
//! - `CbSetShRegistersDirect(buffer, pairs, count)`: each run of consecutive registers in the
//!   list becomes one shader-bank set packet, allocated run by run; a run that does not fit is
//!   left out and later runs still go. It answers the first packet; with no pairs, the write
//!   position, and 0 without a buffer or a list.
//! - `AcquireMemSetEngine(packet, engine)`: bit 0 of `engine` becomes bit 31 of an acquire's
//!   control.
//! - `QueueEndOfPipeActionPatchData(packet, value)`: a release's data, unless the release only
//!   interrupts (interrupt 4) or writes GDS (kind 5).
//!
//! reference-matched: rps5e `agc/builders.rs:1316-1365` and the setters it registers for these
//! NIDs, `agc/patch.rs:158-170,594-610`.

use super::memory::RELEASE;
use super::object::{wide, word};
use super::packets::{emit, header, high, low, packet};
use super::registers::{INVALID_PACKET, is_packet};
use super::{Row, value};
use crate::gnm_packets::{read, write};
use crate::{Args, RegistryError};

const SET_CONTEXT: u32 = 0x69;
const SET_SHADER: u32 = 0x76;
const SET_USER_CONFIG: u32 = 0x79;
const ACQUIRE: u32 = 0x58;
const ENGINE: u32 = 1 << 31;
const WRITE_POSITION: u64 = 0x10;

pub(super) const FUNCTIONS: [Row; 5] = [
    ("LHFXRrlTPD8", "sceAgcDcbSetCxRegisterDirect", 2, |args| {
        one(args, SET_CONTEXT)
    }),
    ("w4-d0n60hdo", "sceAgcDcbSetUcRegisterDirect", 2, |args| {
        one(args, SET_USER_CONFIG)
    }),
    ("UZbQjYAwwXM", "sceAgcCbSetShRegistersDirect", 3, list),
    ("W0WEyog0f74", "sceAgcAcquireMemSetEngine", 2, engine),
    (
        "MlEw1feXcjg",
        "sceAgcQueueEndOfPipeActionPatchData",
        2,
        release_data,
    ),
];

fn one(args: &dyn Args, opcode: u32) -> Result<u64, RegistryError> {
    let pair = value(args, 1);
    packet(
        args,
        &[header(opcode, 3, 0), low(pair) & 0xffff, high(pair)],
    )
}

fn list(args: &dyn Args) -> Result<u64, RegistryError> {
    let (buffer, pairs, count) = (value(args, 0), value(args, 1), low(value(args, 2)) as usize);
    if count == 0 && buffer != 0 {
        return wide(args, buffer + WRITE_POSITION);
    }
    if count == 0 || buffer == 0 || pairs == 0 {
        return Ok(0);
    }
    let pairs = read(args, pairs, count * 2)?;
    let pairs = pairs.as_chunks::<2>().0;
    let (mut first, mut start) = (0, 0);
    while start < count {
        let register = pairs[start][0];
        let mut end = start + 1;
        while end < count && pairs[end][0] == register.wrapping_add((end - start) as u32) {
            end += 1;
        }
        let run = (end - start) as u32;
        let mut words = vec![header(SET_SHADER, run + 2, 0), register & 0xffff];
        words.extend(pairs[start..end].iter().map(|pair| pair[1]));
        let at = emit(args, buffer, &words)?;
        if first == 0 {
            first = at;
        }
        start = end;
    }
    Ok(first)
}

/// `(packet, engine)`.
fn engine(args: &dyn Args) -> Result<u64, RegistryError> {
    let at = value(args, 0);
    if !is_packet(args, at, ACQUIRE)? {
        return Ok(INVALID_PACKET);
    }
    let control = word(args, at + 4)?;
    let engine = if value(args, 1) & 1 != 0 { ENGINE } else { 0 };
    write(args, at + 4, &[control & !ENGINE | engine])?;
    Ok(0)
}

/// `(packet, value)`.
fn release_data(args: &dyn Args) -> Result<u64, RegistryError> {
    let (at, data) = (value(args, 0), value(args, 1));
    if !is_packet(args, at, RELEASE)? {
        return Ok(INVALID_PACKET);
    }
    let control = word(args, at + 8)?;
    if control >> 24 & 7 == 4 || control >> 29 == 5 {
        return Ok(0);
    }
    write(args, at + 20, &[low(data), high(data)])?;
    Ok(0)
}
