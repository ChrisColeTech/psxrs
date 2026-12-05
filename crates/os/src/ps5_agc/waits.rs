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
const COMPUTE_NAME: &str = "sceAgcAcbWaitRegMem";

pub(super) const FUNCTIONS: [Row; 2] = [
    ("VmW0Tdpy420", NAME, 9, wait),
    ("htn36gPnBk4", COMPUTE_NAME, 8, compute_wait),
];

/// The fields of one wait, as both queues' builders take them.
struct Wait {
    size: u32,
    compare: u32,
    operation: u32,
    policy: u32,
    address: u64,
    reference: u64,
    mask: u64,
    poll: u32,
}

/// `(buffer, size, comparison, operation, cache policy, address, reference, mask, poll
/// cycles)`: size 0 compares 32 bits and 1 compares 64; any other answers 0. An address of 0
/// is for a later patch. The answer is the first note.
fn wait(args: &dyn Args) -> Result<u64, RegistryError> {
    let [size, compare, operation, policy] = [1, 2, 3, 4].map(|index| byte(value(args, index)));
    let address = value(args, 5);
    let [reference, mask] = [0, 1].map(|index| stack(args, index));
    let poll = low(stack(args, 2));
    let wait = Wait {
        size,
        compare,
        operation,
        policy,
        address,
        reference,
        mask,
        poll,
    };
    emit_wait(args, &wait, NAME, NOTE)
}

/// `(buffer, size, comparison, cache policy, address, reference, mask, poll cycles)`: the
/// compute queue's wait has no operation, and its notes no flag (AnyPS5 `WriteWait`'s
/// `tagFlags`, rps5e `wait_reg_mem_packet`'s `acb`).
fn compute_wait(args: &dyn Args) -> Result<u64, RegistryError> {
    let [size, compare, policy] = [1, 2, 3].map(|index| byte(value(args, index)));
    let (address, reference) = (value(args, 4), value(args, 5));
    let (mask, poll) = (stack(args, 0), low(stack(args, 1)));
    let wait = Wait {
        size,
        compare,
        operation: 0,
        policy,
        address,
        reference,
        mask,
        poll,
    };
    emit_wait(args, &wait, COMPUTE_NAME, 0)
}

fn emit_wait(
    args: &dyn Args,
    wait: &Wait,
    name: &'static str,
    flag: u32,
) -> Result<u64, RegistryError> {
    let &Wait {
        size,
        compare,
        operation,
        policy,
        address,
        reference,
        mask,
        poll,
    } = wait;
    let poll = poll >> 4;
    if size > 1 {
        return Ok(0);
    }
    let (wide, operations) = (size == 1, if size == 1 { 7 } else { 15 });
    let aligned = address & if wide { 7 } else { 3 } == 0;
    if compare > 6 || operation > operations || policy > 3 || poll > 0xffff {
        let detail =
            format!("comparison {compare}, operation {operation}, policy {policy}, poll {poll:#x}");
        return Err(refuse(name, detail));
    }
    if !aligned || address >= ADDRESS_LIMIT {
        return Err(refuse(name, format!("address {address:#x}")));
    }
    let begin = if wide { WAIT_WIDE_BEGIN } else { WAIT_BEGIN };
    let first = header(SET_UCONFIG, 4, flag);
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
    let end = header(SET_UCONFIG, 3, flag);
    words.extend([poll, end, NOTE_REGISTER, WAIT_END]);
    emit(args, value(args, 0), &words)
}
