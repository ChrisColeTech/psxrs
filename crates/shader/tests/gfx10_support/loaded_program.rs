//! A compute program that loads a V# while it runs and reads through it, as GTA VI's
//! GPU-driven programs read bindless tables: each wave of 32 takes its V# from the table V# in
//! s[4:7] at byte `v_readfirstlane(v0)` (0 or 32), then reads through it with `idxen`,
//! `offen`, both, `s_buffer_load` at a register and at a constant offset, and three
//! `tbuffer_load_format`s at bytes off a dword. Each thread then stores the fourteen dwords,
//! 64 bytes apart (`PLACE`). `llvm-mc -mcpu=gfx1013` assembled the words. Used by `shader
//! gfx10_loaded_buffers` and, on the device, `gpu gfx10_loaded_buffers`.
//!
//! `expected` is the console's result, written out from the definitions (rps5e
//! `interp/buffer.rs` `buffer_in_bounds`, `buffer_byte_address` and `buffer_format`,
//! `interp/mod.rs` `ScalarBufferLoad`; the formats' conversions are the interpreter's,
//! `interpreter/formatted.rs`), not from the translation.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::interpreter::{convert, layout};
use super::shared_program::{S_ENDPGM, store};

/// Nine user words (the stores' V#, the table's V#, the scalar offset), group x.
pub const RESOURCES: u32 = 0x92;
pub const GROUP: u32 = 64;
/// Two waves to the group, each with its own V#.
pub const WAVE: u32 = 32;
/// The registers each thread stores, in order.
pub const STORED: [u8; 14] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
/// Dwords between two threads' stores.
pub const STRIDE: usize = 16;
/// The table dword each wave's V# starts at.
pub const WAVE_ENTRY: [usize; 2] = [0, 8];
/// The typed loads' formats: 16_16 UNORM, 32_32_32 FLOAT, 8_8 SNORM.
const TYPED: [u32; 3] = [23, 74, 15];

pub const BODY: [u32; 25] = [
    0x7e20_0500, // v_readfirstlane_b32 s16, v0
    0xf428_0302, // s_buffer_load_dwordx4 s[12:15], s[4:7], s16
    0x2000_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xe034_2004, // buffer_load_dwordx2 v[2:3], v0, s[12:15], s8 idxen offset:4
    0x0803_0200,
    0xe030_1008, // buffer_load_dword v4, v1, s[12:15], 0 offen offset:8
    0x8003_0401,
    0xe034_3000, // buffer_load_dwordx2 v[5:6], v[0:1], s[12:15], s8 idxen offen
    0x0803_0500,
    0xf424_0506, // s_buffer_load_dwordx2 s[20:21], s[12:15], s8
    0x1000_0000,
    0xf420_0586, // s_buffer_load_dword s22, s[12:15], 0xc
    0xfa00_000c,
    // tbuffer_load_format_xy v[10:11], v0, s[12:15], s8 format:[BUF_FMT_16_16_UNORM] idxen
    // offset:2
    0xe8b9_2002,
    0x0803_0a00,
    // tbuffer_load_format_xyz v[12:14], v1, s[12:15], 0 format:[BUF_FMT_32_32_32_FLOAT] offen
    // offset:5
    0xea52_1005,
    0x8003_0c01,
    // tbuffer_load_format_x v15, v[0:1], s[12:15], s8 format:[BUF_FMT_8_8_SNORM] idxen offen
    // offset:1
    0xe878_3001,
    0x0803_0f00,
    0xbf8c_0070, // s_waitcnt vmcnt(0) lgkmcnt(0)
    0x7e0e_0214, // v_mov_b32 v7, s20
    0x7e10_0215, // v_mov_b32 v8, s21
    0x7e12_0216, // v_mov_b32 v9, s22
];

/// v17 = v0 * 64, where the thread's dwords start.
pub const PLACE: [u32; 1] = [0x3422_0086]; // v_lshlrev_b32 v17, 6, v0

pub fn words() -> Vec<u32> {
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words = BODY.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// The program, with the stores' V#, the table's and the scalar offset in user data.
pub fn binary(user_words: [u32; 9]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user_words.to_vec());
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = WAVE;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// A V#'s fields.
pub struct Fields {
    pub base: u64,
    pub stride: u32,
    pub records: u32,
    pub select: u32,
}

pub fn fields([low, high, records, control]: [u32; 4]) -> Fields {
    Fields {
        base: u64::from(low) | u64::from(high & 0xffff) << 32,
        stride: high >> 16 & 0x3fff,
        records,
        select: control >> 28 & 3,
    }
}

/// Whether a typed load has no rule here (the run stops): swizzled with a stride, the lane
/// added to the index, not a buffer's type.
pub fn typed_unruled(descriptor: [u32; 4]) -> bool {
    let [_, high, _, control] = descriptor;
    let stride = fields(descriptor).stride;
    (high >> 31 != 0 && stride != 0) || control >> 23 & 1 != 0 || control >> 30 != 0
}

/// Whether a dword load has no rule here: those, and a base that isn't a multiple of four.
pub fn unruled(descriptor: [u32; 4]) -> bool {
    typed_unruled(descriptor) || descriptor[0] & 3 != 0
}

/// Whether `bytes` bytes at `offset` are in range (rps5e `buffer_in_bounds`).
pub fn in_range(v: &Fields, index: u32, offset: u32, soffset: u32, bytes: u32) -> bool {
    let (at, bytes) = (u64::from(offset), u64::from(bytes));
    let fits = |size: u64| size >= bytes && at <= size - bytes;
    match v.select {
        0 => index < v.records && fits(u64::from(v.stride)),
        1 => index < v.records,
        2 => v.records != 0,
        _ => soffset <= v.records && fits(u64::from(v.records - soffset)),
    }
}

/// The address dword `extra / 4` of a vector access reads, when it is in range.
pub fn vector(v: &Fields, index: u32, offset: u32, soffset: u32, extra: u32) -> Option<u64> {
    let inside = in_range(v, index, offset.wrapping_add(extra), soffset, 4);
    let relative = index.wrapping_mul(v.stride).wrapping_add(offset);
    let relative = relative.wrapping_add(soffset).wrapping_add(extra);
    inside.then(|| v.base.wrapping_add(u64::from(relative & !3)))
}

/// The channels of a typed load in `format`: 0 out of range; `None` in range when the 32-bit
/// offset wraps inside the element, which has no rule (the run stops).
fn typed(
    v: &Fields,
    (index, offset, soffset): (u32, u32, u32),
    format: u32,
    memory: &dyn Fn(u64) -> u32,
) -> Option<Vec<u32>> {
    let (widths, number) = layout(format).expect("a format");
    let bytes = widths.iter().sum::<u32>() / 8;
    let inside = in_range(v, index, offset, soffset, bytes);
    let relative = index.wrapping_mul(v.stride).wrapping_add(offset);
    let relative = relative.wrapping_add(soffset);
    if inside && u64::from(relative) + u64::from(bytes) > 1 << 32 {
        return None;
    }
    let start = v.base + u64::from(relative);
    let byte = |at: u64| memory(at & !3) >> (8 * (at & 3)) & 0xff;
    let element = (0..u64::from(bytes)).fold(0_u128, |element, at| {
        element | u128::from(byte(start + at)) << (8 * at)
    });
    let mut below = 0;
    let mut channels = Vec::new();
    for width in widths {
        let field = (element >> below) as u32 & (u32::MAX >> (32 - width));
        channels.push(if inside {
            convert(field, width, number)
        } else {
            0
        });
        below += width;
    }
    Some(channels)
}

/// The address an `s_buffer_load` dword at `bytes` reads, when it is in range.
pub fn scalar(v: &Fields, bytes: u32) -> Option<u64> {
    let offset = u64::from(bytes & !3);
    let records = u64::from(v.records);
    let limit = if v.stride == 0 {
        records
    } else {
        records * u64::from(v.stride)
    };
    (offset + 4 <= limit).then(|| (v.base & !3) + offset)
}

/// The fourteen dwords thread `thread` stores, through `descriptor`, with the scalar offset
/// `soffset`, reading guest memory through `memory`; `None` for a load with no rule. Then
/// whether the thread stops the run.
pub fn expected(
    descriptor: [u32; 4],
    thread: u32,
    soffset: u32,
    memory: &dyn Fn(u64) -> u32,
) -> (Vec<Option<u32>>, bool) {
    let v = fields(descriptor);
    let read = |address: Option<u64>| Some(address.map_or(0, memory));
    let mut stop = unruled(descriptor);
    let vector = |index, offset, soffset, extra| match unruled(descriptor) {
        true => None,
        false => read(vector(&v, index, offset, soffset, extra)),
    };
    let mut found = vec![
        vector(thread, 4, soffset, 0),
        vector(thread, 4, soffset, 4),
        vector(0, 4 * thread + 8, 0, 0),
        vector(thread, 4 * thread, soffset, 0),
        vector(thread, 4 * thread, soffset, 4),
        read(scalar(&v, soffset)),
        read(scalar(&v, (soffset & !3) + 4)),
        read(scalar(&v, 12)),
    ];
    let operands = [
        (thread, 2, soffset),
        (0, 4 * thread + 5, 0),
        (thread, 4 * thread + 1, soffset),
    ];
    for ((operands, format), channels) in operands.into_iter().zip(TYPED).zip([2, 3, 1]) {
        let values = typed(&v, operands, format, memory);
        stop |= values.is_none();
        let values = values.filter(|_| !typed_unruled(descriptor));
        let values = values.map_or(vec![None; channels], |values| {
            values.into_iter().take(channels).map(Some).collect()
        });
        found.extend(values);
    }
    (found, stop)
}
