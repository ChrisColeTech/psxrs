//! A compute program that loads a V# while it runs, as `loaded_program.rs` does, and reads
//! four `buffer_load_format_*` through it: `xyzw` (idxen), `x` (no address register: record
//! 0), `xy` (idxen, the index four times the thread's) and `xyz` (idxen at an offset that is
//! not a dword's). Ten registers stored per thread. Words
//! assembled by hand from `data/gfx10_opcodes.tsv` and the encodings `loaded_program.rs` shows
//! (opcodes 0 to 3 of MUBUF). Used by `shader gfx10_loaded_format`.
//!
//! `expected` is written from the definitions (rps5e `interp/buffer.rs` `buffer_format`; the
//! components' conversions are the interpreter's, `interpreter/formatted.rs`).

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::interpreter::{convert, layout};
use super::loaded_program::{GROUP, RESOURCES, WAVE, fields, in_range, typed_unruled};
use super::shared_program::{S_ENDPGM, store};

/// The registers each thread stores, in order.
pub const STORED: [u8; 10] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

pub const BODY: [u32; 15] = [
    0x7e20_0500, // v_readfirstlane_b32 s16, v0
    0xf428_0302, // s_buffer_load_dwordx4 s[12:15], s[4:7], s16
    0x2000_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    // buffer_load_format_xyzw v[2:5], v0, s[12:15], s8 idxen offset:4
    0xe00c_2004,
    0x0803_0200,
    // buffer_load_format_x v6, off, s[12:15], 0 offset:8
    0xe000_0008,
    0x8003_0600,
    // buffer_load_format_xy v[7:8], v1, s[12:15], s8 idxen
    0xe004_2000,
    0x0803_0701,
    // buffer_load_format_xyz v[9:11], v0, s[12:15], s8 idxen offset:2
    0xe008_2002,
    0x0803_0900,
    0xbf8c_0070, // s_waitcnt vmcnt(0) lgkmcnt(0)
    0x3422_0086, // v_lshlrev_b32 v17, 6, v0
];

pub fn binary(user_words: [u32; 9]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user_words.to_vec());
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = WAVE;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words: Vec<u32> = BODY
        .iter()
        .copied()
        .chain(stores)
        .chain([S_ENDPGM])
        .collect();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The channels of one `buffer_load_format_*` of `channels` channels at (`index`, `offset`,
/// `soffset`), or `None` when it has no rule (the run stops).
fn element(
    descriptor: [u32; 4],
    (index, offset, soffset): (u32, u32, u32),
    channels: u32,
    memory: &dyn Fn(u64) -> u32,
) -> Option<Vec<u32>> {
    let control = descriptor[3];
    let (widths, number) = layout(control >> 12 & 0x7f)?;
    if typed_unruled(descriptor) {
        return None;
    }
    let v = fields(descriptor);
    let bytes = widths.iter().sum::<u32>() / 8;
    let inside = in_range(&v, index, offset, soffset, bytes);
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
    let mut components = Vec::new();
    for width in &widths {
        let field = (element >> below) as u32 & (u32::MAX >> (32 - width));
        components.push(match inside {
            true => convert(field, *width, number),
            false => 0,
        });
        below += width;
    }
    let one = if number == "UINT" || number == "SINT" {
        1
    } else {
        0x3f80_0000
    };
    let mut found = Vec::new();
    for channel in 0..channels {
        found.push(match control >> (3 * channel) & 7 {
            0 => 0,
            1 => one,
            2 | 3 => return None,
            select => components[(select & 3) as usize % widths.len()],
        });
    }
    Some(found)
}

/// The ten dwords thread `thread` stores through `descriptor` with scalar offset `soffset`
/// (`None` where the load has no rule), and whether the thread stops the run.
pub fn expected(
    descriptor: [u32; 4],
    thread: u32,
    soffset: u32,
    memory: &dyn Fn(u64) -> u32,
) -> (Vec<Option<u32>>, bool) {
    let loads = [
        ((thread, 4, soffset), 4),
        ((0, 8, 0), 1),
        ((4 * thread, 0, soffset), 2),
        ((thread, 2, soffset), 3),
    ];
    let mut found = Vec::new();
    let mut stop = false;
    for (operands, channels) in loads {
        let values = element(descriptor, operands, channels, memory);
        stop |= values.is_none();
        match values {
            Some(values) => found.extend(values.into_iter().map(Some)),
            None => found.extend((0..channels).map(|_| None)),
        }
    }
    (found, stop)
}
