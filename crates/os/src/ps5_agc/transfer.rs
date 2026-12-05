//! `sceAgcDcbDmaData`: the command processor's copy or fill (`DMA_DATA`, 7 words).
//!
//! `(buffer, engine, destination, its cache policy, destination address, source, its cache
//! policy, source address or fill value, bytes, wait for the previous, confirm, block the
//! engine)`. The selectors are four bits each: bits 0-1 go in the control word (destination
//! 20-21, source 29-30), bits 2 and 3 in the last word. The sources `0x14`, `0x24` and `0x64`
//! are the engine's own registers: their address is the register's, by engine.
//!
//! reference-matched, the same words in both: rps5e `agc/builders.rs:745-810`, AnyPS5
//! `Command/src/Memory.cpp` `WriteDma`. AnyPS5 refuses flags past one bit and a size past 26
//! bits, which rps5e masks: they stop by name.

use super::memory::{byte, stack};
use super::packets::{header, high, low, packet};
use super::{Row, refuse, value};
use crate::{Args, RegistryError};

const DMA_DATA: u32 = 0x50;
const NAME: &str = "sceAgcDcbDmaData";
const MOST_BYTES: u32 = 0x03ff_ffff;
/// The register sources and the first engine's register for each; the second's is 0x2c lower.
const REGISTER_SOURCES: [(u32, u64); 3] = [(0x14, 0x30174), (0x24, 0x3017c), (0x64, 0x30184)];
const OTHER_ENGINE: u64 = 0x2c;

pub(super) const FUNCTIONS: [Row; 1] = [("WmAc2MEj6Io", NAME, 12, dma)];

fn dma(args: &dyn Args) -> Result<u64, RegistryError> {
    let engine = byte(value(args, 1)) & 1;
    let destination = byte(value(args, 2)) & 0xf;
    let destination_policy = byte(value(args, 3)) & 3;
    let to = value(args, 4);
    let mut source = byte(value(args, 5));
    let source_policy = byte(stack(args, 0)) & 3;
    let mut from = stack(args, 1);
    let count = low(stack(args, 2));
    let [wait, confirm, block] = [3, 4, 5].map(|index| byte(stack(args, index)));
    if wait > 1 || confirm > 1 || block > 1 || count > MOST_BYTES {
        let detail = format!(
            "{count:#x} bytes, wait {wait}, confirm {confirm}, block {block} (one bit each)"
        );
        return Err(refuse(NAME, detail));
    }
    match REGISTER_SOURCES.iter().find(|(named, _)| *named == source) {
        Some(&(_, register)) if engine == 1 => from = register - OTHER_ENGINE,
        Some(&(_, register)) => from = register,
        None => source &= 0xf,
    }
    let control = engine
        | source_policy << 13
        | (destination & 3) << 20
        | destination_policy << 25
        | (source & 3) << 29
        | block << 31;
    let last = count
        | (source & 4) << 24
        | (destination & 4) << 25
        | (source & 8) << 25
        | (destination & 8) << 26
        | wait << 30
        | confirm << 31;
    let words = [
        header(DMA_DATA, 7, 0),
        control,
        low(from),
        high(from),
        low(to),
        high(to),
        last,
    ];
    packet(args, &words)
}
