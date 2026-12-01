//! The title's command buffers: room for packets, and what a packet starts with.
//!
//! A command buffer object has its write position at 0x10, the end of its free space at 0x18,
//! a callback at 0x20 with its argument at 0x28, and at 0x30 a count of words kept free. A
//! packet that does not fit first calls `callback(buffer, words needed and kept free,
//! argument)`, which may give the buffer new space; the positions are then read again. A
//! builder answers its packet's address, or 0 if there is still no room or no callback.
//!
//! reference-matched: rps5e `agc/mod.rs:13-25,218-300` and AnyPS5
//! `Command/src/Packet.cpp:43-160` (the same layout, the same callback and arguments, and the
//! same space). rps5e counts the space as unsigned, so an end of 0 is never full; AnyPS5 uses
//! the buffer's top there. They also differ with no room: rps5e answers 0, as here, and AnyPS5
//! stops. Neither the callback's result nor its side effects are trusted: only the positions
//! read afterwards are (AnyPS5 also stops on a false result).

use super::{Row, value};
use crate::gnm_packets::{read, write};
use crate::{Args, GuestCall, RegistryError};

const POSITION: u64 = 0x10;
/// The object's words from the write position to the kept-free count.
const HEADER_WORDS: usize = 9;

pub(super) const NOP: u32 = 0x10;

/// The longest packet: the header's count is 14 bits, and holds the words less two.
pub(super) const MAX_WORDS: u32 = 0x3fff + 2;
/// A `NOP` of one word, whose count is all ones.
pub(super) const ONE_WORD_NOP: u32 = 0xffff_1000;

pub(super) struct Space {
    position: u64,
    end: u64,
    callback: u64,
    argument: u64,
    kept: u32,
}

impl Space {
    fn read(args: &dyn Args, buffer: u64) -> Result<Self, RegistryError> {
        let words = read(args, buffer + POSITION, HEADER_WORDS)?;
        let wide = |at: usize| u64::from(words[at]) | u64::from(words[at + 1]) << 32;
        Ok(Self {
            position: wide(0),
            end: wide(2),
            callback: wide(4),
            argument: wide(6),
            kept: words[8],
        })
    }

    fn fits(&self, words: u32) -> bool {
        let free = (self.end.wrapping_sub(self.position) >> 2).saturating_sub(self.kept.into());
        u64::from(words) <= free
    }
}

/// A packet header: `words` in all, and the low byte (a `NOP`'s subtype is in bits 2-7).
pub(super) fn header(opcode: u32, words: u32, low: u32) -> u32 {
    crate::gnm_packets::header(opcode, words - 1, low)
}

/// Where the next `words` words go, after asking the title for room if they do not fit.
pub(super) fn reserve(
    args: &dyn Args,
    buffer: u64,
    words: u32,
) -> Result<Option<u64>, RegistryError> {
    if buffer == 0 || words == 0 {
        return Ok(None);
    }
    let mut space = Space::read(args, buffer)?;
    if !space.fits(words) {
        if space.callback == 0 {
            return Ok(None);
        }
        let needed = u64::from(words) + u64::from(space.kept);
        args.guest_call(GuestCall::Function {
            entry: space.callback,
            arguments: [buffer, needed, space.argument, 0],
        })?;
        space = Space::read(args, buffer)?;
        if !space.fits(words) {
            return Ok(None);
        }
    }
    Ok(Some(space.position))
}

/// `reserve`, and moves the write position past the words.
pub(super) fn allocate(
    args: &dyn Args,
    buffer: u64,
    words: u32,
) -> Result<Option<u64>, RegistryError> {
    let at = reserve(args, buffer, words)?;
    if let Some(at) = at {
        let next = at + u64::from(words) * 4;
        args.write_memory(buffer + POSITION, &next.to_le_bytes())?;
    }
    Ok(at)
}

/// Writes a packet; answers its address, or 0 if there is no room.
pub(super) fn emit(args: &dyn Args, buffer: u64, words: &[u32]) -> Result<u64, RegistryError> {
    let Some(at) = allocate(args, buffer, words.len() as u32)? else {
        return Ok(0);
    };
    write(args, at, words)?;
    Ok(at)
}

/// A builder of one packet: `words` from the arguments, into the buffer in the first one.
pub(super) fn packet(args: &dyn Args, words: &[u32]) -> Result<u64, RegistryError> {
    emit(args, value(args, 0), words)
}

/// A size call's answer: a packet's bytes.
pub(super) fn bytes(words: u32) -> Result<u64, RegistryError> {
    Ok(u64::from(words) * 4)
}

pub(super) fn low(value: u64) -> u32 {
    value as u32
}

pub(super) fn high(value: u64) -> u32 {
    (value >> 32) as u32
}

pub(super) const FUNCTIONS: [Row; 2] = [
    ("LtTouSCZjHM", "sceAgcCbNop", 2, nop),
    ("t7PlZ9nt5Lc", "sceAgcCbNopGetSize", 1, |args| {
        bytes(value(args, 0) as u32)
    }),
];

/// `(buffer, words)`: a plain `NOP` whose data is the caller's to write, as in rps5e
/// `agc/builders.rs:135-145`. (AnyPS5 also clears the data: `Command/src/Packet.cpp`
/// `WriteNop`.) Both write the one-word form for 1.
fn nop(args: &dyn Args) -> Result<u64, RegistryError> {
    let words = value(args, 1) as u32;
    if !(1..=MAX_WORDS).contains(&words) {
        return Ok(0);
    }
    let Some(at) = allocate(args, value(args, 0), words)? else {
        return Ok(0);
    };
    let first = match words {
        1 => ONE_WORD_NOP,
        _ => header(NOP, words, 0),
    };
    write(args, at, &[first])?;
    Ok(at)
}
