//! Packets that write or order memory: cache acquires and end-of-pipe releases, events and
//! data writes. Waits are in `waits`, and the patch functions in `patches`.
//!
//! reference-matched, the same words in both unless noted: rps5e `agc/builders.rs:212-470,
//! 960-990`, AnyPS5 `Command/src/Memory.cpp`, `Cb/src/Sync.cpp`, `DcbFlow/src/{Memory,Sync}.cpp`.
//! - A release is the hardware's own packet (`0x49`), as in AnyPS5. rps5e writes the same
//!   words as a `NOP` subtype (0x18), and its patches take both.
//! - An acquire that flushes depth covers all memory. The library also changes its cache bits
//!   for it (rps5e, from the module); AnyPS5 does not. That case stops by name.
//! - With bit 14 alone, AnyPS5 always covers all memory and rps5e covers the range it is given.
//!   They agree for a base of 0x100 and a size of all ones, which is taken; others stop by name.
//! - Anything else that one masks and the other refuses stops by name.

use super::packets::{allocate, header, high, low, packet};
use super::{Row, refuse, value};
use crate::gnm_packets::{read, write};
use crate::{Args, RegistryError};

pub(super) const WRITE_DATA: u32 = 0x37;
pub(super) const RELEASE: u32 = 0x49;
const EVENT: u32 = 0x46;
const ACQUIRE: u32 = 0x58;
pub(super) const ADDRESS_LIMIT: u64 = 1 << 48;
const DEPTH_FLUSH: u32 = 1 << 26;
const ALL_MEMORY: u32 = 1 << 14;
const WHOLE_BASE: u64 = 0x100;

const ACQUIRE_NAME: &str = "sceAgcDcbAcquireMem";
const RELEASE_NAME: &str = "sceAgcCbReleaseMem";
const EVENT_NAME: &str = "sceAgcDcbEventWrite";
const WRITE_NAME: &str = "sceAgcDcbWriteData";

pub(super) const FUNCTIONS: [Row; 4] = [
    ("57labkp+rSQ", ACQUIRE_NAME, 7, acquire),
    ("wr23dPKyWc0", RELEASE_NAME, 12, release),
    ("aJf+j5yntiU", EVENT_NAME, 3, event),
    ("i1jyy49AjXU", WRITE_NAME, 8, write_data),
];

pub(super) fn stack(args: &dyn Args, index: usize) -> u64 {
    args.stack(index).unwrap_or(0)
}

pub(super) fn byte(value: u64) -> u32 {
    low(value) & 0xff
}

/// `(buffer, engine, colour and depth operations, cache control, base, size, poll cycles)`.
fn acquire(args: &dyn Args) -> Result<u64, RegistryError> {
    let engine = byte(value(args, 1));
    let [operations, cache] = [2, 3].map(|index| low(value(args, index)));
    let (base, size, poll) = (value(args, 4), value(args, 5), low(stack(args, 0)));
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
        return Err(refuse(ACQUIRE_NAME, detail));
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
        engine << 31 | operations & 0x0600_7fc0,
        low(blocks),
        high(blocks) & 0xff,
        low(base >> 8),
        high(base >> 8),
        (poll >> 4).min(0xffff),
        cache,
    ];
    packet(args, &words)
}

/// `(buffer, action, cache control, destination, cache policy, address, data kind, data, GDS
/// offset, GDS size, interrupt, interrupt context)`.
fn release(args: &dyn Args) -> Result<u64, RegistryError> {
    let action = byte(value(args, 1));
    let cache = low(value(args, 2)) & 0xffff;
    let [destination, policy] = [3, 4].map(|index| byte(value(args, index)));
    let address = value(args, 5);
    let (kind, data) = (byte(stack(args, 0)), stack(args, 1));
    let [offset, size] = [2, 3].map(|index| stack(args, index) & 0xffff);
    let (interrupt, context) = (byte(stack(args, 4)), low(stack(args, 5)));
    let wide = matches!(kind, 2 | 3);
    let only_interrupts = interrupt == 4;
    let known = action < 0x40
        && destination <= 1
        && policy <= 3
        && matches!(kind, 0..=3 | 5)
        && interrupt <= 4
        && context <= 0x7ff_ffff
        && cache <= 0xfff;
    let data_fits = match kind {
        _ if only_interrupts => address == 0 && data == 0,
        5 => data == 0,
        1 => high(data) == 0 && offset == 0 && size <= 1,
        _ => offset == 0 && size <= 1,
    };
    let aligned = address & if wide { 7 } else { 3 } == 0;
    if !known || !data_fits || !aligned {
        let detail = format!(
            "action {action:#x}, cache {cache:#x}, destination {destination}, policy {policy}, \
             kind {kind}, data {data:#x} at {address:#x}, GDS {size:#x} at {offset:#x}, \
             interrupt {interrupt}, context {context:#x}"
        );
        return Err(refuse(RELEASE_NAME, detail));
    }
    let data = if kind == 5 { offset | size << 16 } else { data };
    let index = if action >= 0x2f { 6 } else { 5 };
    let back = if cache & 0x300 == 0x100 { 0x200 } else { 0 };
    let words = [
        header(RELEASE, 8, 0),
        action | index << 8 | (cache | back) << 12 | policy << 25,
        destination << 16 | interrupt << 24 | kind << 29,
        low(address),
        high(address),
        low(data),
        high(data),
        context,
    ];
    packet(args, &words)
}

/// `(buffer, event, address)`: only the two pixel-counter dumps have an address.
fn event(args: &dyn Args) -> Result<u64, RegistryError> {
    let (event, address) = (byte(value(args, 1)), value(args, 2));
    match event {
        0x38 | 0x39 if address != 0 && address & 7 == 0 => {
            let first = header(EVENT, 4, 0);
            packet(args, &[first, 0x100 | event, low(address), high(address)])
        }
        0x38 | 0x39 | 0x40.. => {
            let detail = format!("event {event:#x} at {address:#x}");
            Err(refuse(EVENT_NAME, detail))
        }
        7 | 15 | 16 => packet(args, &[header(EVENT, 2, 0), 0x400 | event]),
        _ => packet(args, &[header(EVENT, 2, 0), event]),
    }
}

/// `(buffer, destination, cache policy, address, data, words, increment, confirm)`.
fn write_data(args: &dyn Args) -> Result<u64, RegistryError> {
    let [destination, policy] = [1, 2].map(|index| byte(value(args, index)));
    let (address, data, count) = (value(args, 3), value(args, 4), low(value(args, 5)));
    let [increment, confirm] = [0, 1].map(|index| byte(stack(args, index)));
    if destination > 0x1f
        || policy > 3
        || increment > 1
        || confirm > 1
        || (destination == 0 && confirm != 0)
        || address & 3 != 0
        || data == 0
        || !(1..=0x3ffd).contains(&count)
    {
        let detail = format!(
            "destination {destination}, policy {policy}, {count} words from {data:#x} to \
             {address:#x}, increment {increment}, confirm {confirm}"
        );
        return Err(refuse(WRITE_NAME, detail));
    }
    let control = (destination & 1) << 30
        | (destination & 0x1e) << 7
        | increment << 16
        | confirm << 20
        | policy << 25;
    let first = header(WRITE_DATA, count + 4, 0);
    let mut words = vec![first, control, low(address), high(address)];
    words.extend(read(args, data, count as usize)?);
    let Some(at) = allocate(args, value(args, 0), count + 4)? else {
        return Ok(0);
    };
    write(args, at, &words)?;
    Ok(at)
}
