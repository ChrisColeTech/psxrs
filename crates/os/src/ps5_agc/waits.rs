//! A wait for a value in memory: the hardware's wait packet between two notes to the driver
//! (writes of a register nothing else uses), the first of which repeats the address.
//!
//! reference-matched, the same words in both: rps5e `agc/builders.rs:303-372`, AnyPS5
//! `Command/src/Memory.cpp` `WriteWait`. What AnyPS5 refuses and rps5e masks (the comparison,
//! the operation, the poll interval, the address) stops by name.

use super::memory::{ADDRESS_LIMIT, byte, stack};
use super::packets::{emit, header, high, low};
use super::{Row, refuse, value};
use crate::{Args, RegistryError};

pub(super) const WAIT: u32 = 0x3c;
pub(super) const WAIT_WIDE: u32 = 0x93;
const SET_UCONFIG: u32 = 0x79;
/// The register the notes are written to, and their headers' low byte.
pub(super) const NOTE_REGISTER: u32 = 0x342;
pub(super) const NOTE: u32 = 1 << 2;
/// The notes' values; the first also has the address's high bits.
pub(super) const WAIT_BEGIN: u32 = 0xc801_0000;
pub(super) const WAIT_WIDE_BEGIN: u32 = 0xc802_0000;
const WAIT_END: u32 = 0xc800_0000;

const NAME: &str = "sceAgcDcbWaitRegMem";

pub(super) const FUNCTIONS: [Row; 1] = [("VmW0Tdpy420", NAME, 9, wait)];

/// `(buffer, size, comparison, operation, cache policy, address, reference, mask, poll
/// cycles)`: size 0 compares 32 bits and 1 compares 64; any other answers 0. An address of 0
/// is for a later patch. The answer is the first note.
fn wait(args: &dyn Args) -> Result<u64, RegistryError> {
    let [size, compare, operation, policy] = [1, 2, 3, 4].map(|index| byte(value(args, index)));
    let address = value(args, 5);
    let [reference, mask] = [0, 1].map(|index| stack(args, index));
    let poll = low(stack(args, 2)) >> 4;
    if size > 1 {
        return Ok(0);
    }
    let (wide, operations) = (size == 1, if size == 1 { 7 } else { 15 });
    let aligned = address & if wide { 7 } else { 3 } == 0;
    if compare > 6 || operation > operations || policy > 3 || poll > 0xffff {
        let detail =
            format!("comparison {compare}, operation {operation}, policy {policy}, poll {poll:#x}");
        return Err(refuse(NAME, detail));
    }
    if !aligned || address >= ADDRESS_LIMIT {
        return Err(refuse(NAME, format!("address {address:#x}")));
    }
    let begin = if wide { WAIT_WIDE_BEGIN } else { WAIT_BEGIN };
    let first = header(SET_UCONFIG, 4, NOTE);
    let mut words = vec![first, NOTE_REGISTER, begin | high(address), low(address)];
    let (opcode, length, operation) = match wide {
        false => (WAIT, 7, (operation & 3) << 8 | (operation & 12) << 4),
        true => (WAIT_WIDE, 9, (operation & 1) << 8 | (operation & 6) << 5),
    };
    let control = 0x10 | compare | operation | policy << 25;
    words.extend([header(opcode, length, 0), control]);
    words.extend([low(address), high(address), low(reference)]);
    match wide {
        false => words.push(low(mask)),
        true => words.extend([high(reference), low(mask), high(mask)]),
    }
    let end = header(SET_UCONFIG, 3, NOTE);
    words.extend([poll, end, NOTE_REGISTER, WAIT_END]);
    emit(args, value(args, 0), &words)
}
