//! Cache acquires (`ACQUIRE_MEM`, 8 words): the engine, the colour and depth operations, the
//! range in 256-byte blocks, the poll interval and the cache control. The compute queue's
//! builder (`compute`) writes the same packet with engine 0 and no operations.
//!
//! reference-matched, the same words in both: rps5e `agc/builders.rs:212-266`, AnyPS5
//! `Command/src/Memory.cpp` `WriteAcquireMem`.
//! - An acquire that flushes depth (bit 26) covers all memory: bit 14, a base of 0x100 and the
//!   most blocks. The library also changes its cache bits for it: a ranged first-level
//!   invalidate (bit 1) becomes a whole one (bit 0, losing bits 1 and 3; else bit 3 goes), and
//!   bit 12 takes bits 3 and 12 away. rps5e read that from the module (`agc/builders.rs:206-232`);
//!   AnyPS5 doesn't change the bits, so rps5e's rule is taken. Its driver workaround is 0 unless
//!   a driver sets it, as rps5e says, and isn't modelled.
//! - With bit 14 alone, AnyPS5 always covers all memory and rps5e covers the range it is given.
//!   They agree for a base of 0x100 and a size of all ones, which is taken, and for a base of 0
//!   and a size of all ones (all memory either way; AnyPS5's words, base 0x100); others stop by
//!   name.

use super::memory::{ADDRESS_LIMIT, byte, stack};
use super::packets::{header, high, low, packet};
use super::{Row, refuse, value};
use crate::{Args, RegistryError};

const ACQUIRE: u32 = 0x58;
const DEPTH_FLUSH: u32 = 1 << 26;
const ALL_MEMORY: u32 = 1 << 14;
const WHOLE_BASE: u64 = 0x100;
const NAME: &str = "sceAgcDcbAcquireMem";

pub(super) const FUNCTIONS: [Row; 1] = [("57labkp+rSQ", NAME, 7, acquire)];

/// One cache acquire's fields, as both queues' builders take them.
#[derive(Clone, Copy)]
pub(super) struct Acquire {
    pub engine: u32,
    pub operations: u32,
    pub cache: u32,
    pub base: u64,
    pub size: u64,
    pub poll: u32,
}

/// `(buffer, engine, colour and depth operations, cache control, base, size, poll cycles)`.
fn acquire(args: &dyn Args) -> Result<u64, RegistryError> {
    let engine = byte(value(args, 1));
    let [operations, cache] = [2, 3].map(|index| low(value(args, index)));
    let (base, size, poll) = (value(args, 4), value(args, 5), low(stack(args, 0)));
    let acquire = Acquire {
        engine,
        operations,
        cache,
        base,
        size,
        poll,
    };
    acquire_packet(args, &acquire, NAME)
}

/// The acquire's eight words into the buffer in the first argument.
pub(super) fn acquire_packet(
    args: &dyn Args,
    acquire: &Acquire,
    name: &'static str,
) -> Result<u64, RegistryError> {
    let Acquire {
        engine,
        operations,
        cache,
        ..
    } = *acquire;
    if operations & DEPTH_FLUSH != 0 && engine <= 1 {
        let invalidate = match cache & 2 {
            0 => cache & !8,
            _ => cache & !0xb | 1,
        };
        let cache = match invalidate & 0x1000 {
            0 => invalidate,
            _ => invalidate & !0x1008,
        };
        let whole = Acquire {
            operations: operations | ALL_MEMORY,
            cache,
            base: WHOLE_BASE,
            size: u64::MAX,
            ..*acquire
        };
        let flushed = Acquire {
            operations: whole.operations & !DEPTH_FLUSH,
            ..whole
        };
        return words(args, &flushed, DEPTH_FLUSH, name);
    }
    // Bit 14 over all of memory from address 0: both references cover all memory, and AnyPS5's
    // words for it are the whole range's (`page` 1); GTA VI's story load writes this one.
    if operations & ALL_MEMORY != 0 && acquire.base == 0 && acquire.size == u64::MAX {
        let whole = Acquire {
            base: WHOLE_BASE,
            ..*acquire
        };
        return words(args, &whole, 0, name);
    }
    words(args, acquire, 0, name)
}

/// The packet, with `extra` operation bits put back after the checks.
fn words(
    args: &dyn Args,
    acquire: &Acquire,
    extra: u32,
    name: &'static str,
) -> Result<u64, RegistryError> {
    let Acquire {
        engine,
        operations,
        cache,
        base,
        size,
        poll,
    } = *acquire;
    let skew = base & 0xff;
    // All of memory, or a range inside it.
    let all = skew == 0 && size >= ADDRESS_LIMIT - 1;
    // The range the title itself gives with bit 14: both references write the same words for it.
    let whole = base == WHOLE_BASE && size == u64::MAX;
    let end = base.checked_add(size).filter(|end| *end <= ADDRESS_LIMIT);
    if operations & DEPTH_FLUSH != 0
        || (operations & ALL_MEMORY != 0 && !whole)
        || engine > 1
        || base >= ADDRESS_LIMIT
        || (end.is_none() && !(all && base == 0) && !whole)
    {
        let detail =
            format!("engine {engine}, operations {operations:#x}, {size:#x} bytes at {base:#x}");
        return Err(refuse(name, detail));
    }
    let most = (ADDRESS_LIMIT >> 8) - 1 - (base >> 8);
    let blocks = match end {
        Some(_) if !all => ((skew + size + 0xff) >> 8).min(most),
        _ => most,
    };
    // Invalidating the second-level cache also writes it back.
    let cache = cache & 0x7_ffff | (cache & 0x4000) << 1;
    let words = [
        header(ACQUIRE, 8, 0),
        engine << 31 | (operations | extra) & 0x0600_7fc0,
        low(blocks),
        high(blocks) & 0xff,
        low(base >> 8),
        high(base >> 8),
        (poll >> 4).min(0xffff),
        cache,
    ];
    packet(args, &words)
}
