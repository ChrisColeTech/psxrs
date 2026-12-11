//! Stores of an element under a dword with `buffer_store_format_x` (8_UINT and 16_UINT, V# raw
//! with range check 3), one per thread of a group of 128 at a byte `v0` or `2 v0`, so that the
//! elements of neighbouring threads share a dword. `llvm-mc -mcpu=gfx1013` assembled the words
//! (sources in each constant's doc). Used by `shader gfx10_part_stores` and, on the device,
//! `gpu gfx10_part_stores`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// Four user words, group x: COMPUTE_PGM_RSRC2 with USER_SGPR 4 and TGID_X_EN.
const RESOURCES: u32 = 4 << 1 | 1 << 7;
pub const GROUP: u32 = 128;
/// The V# a program stores through: the base the check binds, raw, 512 bytes.
pub const BASE: u32 = 0x1000;
pub const BYTES: u32 = 512;
pub const UINT8: u32 = 5;
pub const UINT16: u32 = 11;

/// `v_mul_u32_u24 v1, 3, v0; buffer_store_format_x v1, v0, s[0:3], 0 offen`.
pub const BYTE_AT_THREAD: [u32; 4] = [0x1602_0083, 0xe010_1000, 0x8000_0100, 0xbf81_0000];
/// `v_lshlrev_b32 v2, 1, v0; v_mul_u32_u24 v1, 0x258, v0;` the store at v2.
pub const HALF_AT_TWICE_THREAD: [u32; 6] = [
    0x3404_0081,
    0x1602_00ff,
    0x0000_0258,
    0xe010_1000,
    0x8000_0102,
    0xbf81_0000,
];
/// `v_lshlrev_b32 v2, 1, v0; v_mul_u32_u24 v1, 3, v0;` the store at v2: every other byte, the
/// bytes between stay the poison.
pub const BYTE_AT_TWICE_THREAD: [u32; 5] = [
    0x3404_0081,
    0x1602_0083,
    0xe010_1000,
    0x8000_0102,
    0xbf81_0000,
];
/// The first one's store without `offen`: every thread's byte is byte 0.
pub const SAME_BYTE: [u32; 4] = [0x1602_0083, 0xe010_0000, 0x8000_0100, 0xbf81_0000];
/// The first one, then `v_lshlrev_b32 v2, 2, v0; buffer_store_dword v1, v2, s[0:3], 0 offen`.
pub const WITH_DWORD_STORE: [u32; 7] = [
    0x1602_0083,
    0x3404_0082,
    0xe010_1000,
    0x8000_0100,
    0xe070_1000,
    0x8000_0102,
    0xbf81_0000,
];

/// The V#'s fourth word: raw (range check 3), the format, and the identity selects.
pub fn control(format: u32) -> u32 {
    3 << 28 | format << 12 | 0xfac
}

pub fn user(format: u32) -> Vec<u32> {
    vec![BASE, 0, BYTES, control(format)]
}

pub fn binary(words: &[u32], format: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user(format));
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = 64;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The dwords of the binding after each thread's element of `width` bytes was stored at byte
/// `stride * thread` over the device's poison, by their definition: the element is the value
/// clamped to its width.
pub fn expected(width: u32, stride: u32, value: impl Fn(u32) -> u32) -> Vec<u32> {
    let mut memory = vec![0xccu8; BYTES as usize];
    let most = (1u64 << (8 * width)) - 1;
    for thread in 0..GROUP {
        let element = u64::from(value(thread)).min(most) as u32;
        let at = (stride * thread) as usize;
        memory[at..at + width as usize].copy_from_slice(&element.to_le_bytes()[..width as usize]);
    }
    memory
        .chunks(4)
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}
