//! A group of 64 threads, each storing its number at its own dword of the buffer behind
//! `s[0:3]`: `buffer_store_dword v0, v1, s[0:3], 0 offen` (the byte offset is `4 * thread`), or
//! with `idxen` (the thread number is the record index). `llvm-mc -mcpu=gfx1013` assembled the
//! words. Used by `shader gfx10_range_checks` and, on the device, `gpu gfx10_range_checks`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

pub const THREADS: u32 = 64;
/// The first dword that follows the program's own stores in the buffer.
pub const STORED_BYTES: u32 = 4 * THREADS;

const SHIFT: u32 = 0x3402_0082; // v_lshlrev_b32 v1, 2, v0
const OFFEN: [u32; 2] = [0xe070_1000, 0x8000_0001]; // buffer_store_dword v0, v1, s[0:3], 0 offen
const IDXEN: [u32; 2] = [0xe070_2000, 0x8000_0001]; // buffer_store_dword v0, v1, s[0:3], 0 idxen
const END: u32 = 0xbf81_0000; // s_endpgm

pub fn binary(indexed: bool) -> ShaderBinary {
    let store = if indexed { IDXEN } else { OFFEN };
    let words = [SHIFT, store[0], store[1], END];
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [THREADS, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, 0x88);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The record count a V# of `stride` and range check `check` gives a buffer of `bytes`: the
/// bytes for a raw one (stride 0, or check 3), else the records.
pub fn records(stride: u32, check: u32, bytes: u32) -> u32 {
    match stride == 0 || check == 3 {
        true => bytes,
        false => bytes / stride,
    }
}
