//! The gfx10 packets that order, wait for or write memory, field by field.
//!
//! - **Acquire** (8 words): engine and colour/depth operations, size and base in 256-byte
//!   blocks (40 bits each), the poll interval, and the cache control. The fields AnyPS5 allows
//!   are taken; a cache discard is not.
//! - **Release** (8 words): word 1 has the event (bits 0-5), its index (8-11: 6 from event
//!   `0x2f`, else 5), the cache control (12-23) and the cache policy (25-26). Word 2 has the
//!   destination (16-17; 0 and 1 are both memory), the interrupt (24-26) and the data kind
//!   (29-31: 0 none, 1 32 bits, 2 64 bits, 3 and 4 the 64-bit reference clock when the pipe
//!   drains). Then the address, the data and the interrupt context, which is used only with an
//!   interrupt. Interrupts and GDS (kind 5) are refused.
//! - **Wait** (7 or 9 words): the comparison (bits 0-2), memory (bit 4) and the cache policy
//!   (25-26). Any other operation is refused.
//! - **Write**: destinations 2 and 5 (memory), the write confirmation (bit 20), the cache
//!   policy and the engine (bit 30). A write that does not move on (bit 16) is refused.
//!
//! reference-matched: rps5e `agc/pm4/interp.rs` (`release_mem_native`, `wait_reg_mem`,
//! `write_data_native`; `end_of_pipe`: data kinds 3 and 4 are the clock), AnyPS5
//! `Execution/src/Pm4.cpp` (`Validate`).

use super::wide;
use crate::model::gfx10::{Command, DmaSource};

const POLICY: u32 = 3 << 25;

fn refuse<T>(name: &str, body: &[u32]) -> Result<T, String> {
    Err(format!("{name} with words {body:x?}"))
}

pub(super) fn acquire(body: &[u32]) -> Result<Command<'_>, String> {
    let &[control, _, size_high, _, base_high, poll, cache] = body else {
        return refuse("ACQUIRE_MEM", body);
    };
    let known = control & !0x8628_7fc3 == 0
        && size_high <= 0xff
        && base_high <= 0xff
        && poll <= 0xffff
        && cache & !0x3_dfff == 0;
    if !known {
        return refuse("ACQUIRE_MEM", body);
    }
    Ok(Command::Ordering)
}

pub(super) fn release(body: &[u32]) -> Result<Command<'_>, String> {
    let &[event, control, low, high, data_low, data_high, _context] = body else {
        return refuse("RELEASE_MEM", body);
    };
    let index = if event & 0x3f >= 0x2f { 6 } else { 5 };
    let (destination, interrupt) = (control >> 16 & 3, control >> 24 & 7);
    if interrupt != 0 {
        return Err(format!("RELEASE_MEM with interrupt {interrupt}: {body:x?}"));
    }
    let value = wide(data_low, data_high);
    let (bytes, value) = match control >> 29 {
        0 => (0, 0),
        1 => (4, value & 0xffff_ffff),
        2..=4 => (8, value),
        kind => return Err(format!("RELEASE_MEM with data kind {kind}: {body:x?}")),
    };
    let clock = matches!(control >> 29, 3 | 4);
    let address = wide(low, high);
    let known = event & !(0xff_ff3f | POLICY) == 0
        && event >> 8 & 0xf == index
        && control & !0xe703_0000 == 0
        && destination <= 1
        && high <= 0xffff
        && (bytes == 0 || (address != 0 && address.is_multiple_of(bytes as u64)));
    if !known {
        return refuse("RELEASE_MEM", body);
    }
    Ok(Command::Release {
        address,
        value,
        bytes,
        clock,
    })
}

pub(super) fn write(body: &[u32]) -> Result<Command<'_>, String> {
    let [control, low, high, values @ ..] = body else {
        return refuse("WRITE_DATA", body);
    };
    let known = control & !(0x4010_0f00 | POLICY) == 0
        && matches!(control >> 8 & 0xf, 2 | 5)
        && low & 3 == 0
        && *high <= 0xffff
        && !values.is_empty();
    if !known {
        return refuse("WRITE_DATA", body);
    }
    Ok(Command::Write {
        address: wide(*low, *high),
        values,
    })
}

/// `DMA_DATA` (7 words): the control word (engine bit 0, destination 20-21, its cache policy
/// 25-26, source 29-30, its cache policy 13-14, blocking 31), the source and destination
/// addresses, and the bytes (0-25) with the selectors' high bits, the wait and the
/// confirmation. Selectors: 0 and 3 memory, 1 GDS (with bits 2 and 3 too), source 2 a 32-bit
/// value, destination 2 nowhere (a prefetch of memory). GDS and the register sources stop
/// by name.
pub(super) fn dma(body: &[u32]) -> Result<Command<'_>, String> {
    let &[control, source_low, source_high, low, high, last] = body else {
        return refuse("DMA_DATA", body);
    };
    let selector = |two: u32, four: u32, eight: u32| match two & 3 | four & 4 | eight & 8 {
        13 => 1,
        other => other,
    };
    let source = selector(control >> 29, last >> 24, last >> 25);
    let destination = selector(control >> 20, last >> 25, last >> 26);
    let memory = |selector: u32| matches!(selector, 0 | 3);
    let known = control & !(0xe030_0001 | 3 << 13 | POLICY) == 0;
    let from = wide(source_low, source_high);
    let source = match source {
        _ if !known => return refuse("DMA_DATA", body),
        2 if source_high == 0 && destination != 2 => DmaSource::Fill(source_low),
        selector if memory(selector) => DmaSource::Memory(from),
        1 => return Err(format!("DMA_DATA from GDS (not modeled): {body:x?}")),
        other => return Err(format!("DMA_DATA from source {other}: {body:x?}")),
    };
    let destination = match destination {
        2 => None,
        selector if memory(selector) => Some(wide(low, high)),
        1 => return Err(format!("DMA_DATA to GDS (not modeled): {body:x?}")),
        other => return Err(format!("DMA_DATA to destination {other}: {body:x?}")),
    };
    Ok(Command::Dma {
        source,
        destination,
        bytes: last & 0x03ff_ffff,
    })
}

pub(super) fn wait(body: &[u32], double: bool) -> Result<Command<'_>, String> {
    let (control, low, high, reference, mask, poll) = match *body {
        [control, low, high, reference, mask, poll] if !double => {
            (control, low, high, reference.into(), mask.into(), poll)
        }
        [control, low, high, r0, r1, m0, m1, poll] if double => {
            (control, low, high, wide(r0, r1), wide(m0, m1), poll)
        }
        _ => return refuse("WAIT_REG_MEM", body),
    };
    // Bit 8 picks the engine that waits (ME or PFP); either way the later packets wait.
    let known = control & !(0x117 | POLICY) == 0
        && control & 0x10 != 0
        && control & 7 <= 6
        && low & if double { 7 } else { 3 } == 0
        && high <= 0xffff
        && wide(low, high) != 0
        && poll <= 0xffff;
    if !known {
        return refuse("WAIT_REG_MEM", body);
    }
    Ok(Command::Wait {
        address: wide(low, high),
        function: control & 7,
        reference,
        mask,
        wide: double,
    })
}
