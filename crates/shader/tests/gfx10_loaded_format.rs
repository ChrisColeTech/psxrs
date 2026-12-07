//! `buffer_load_format_*` through a V# a dispatch loads while it runs (`gfx10/guest/
//! buffer_format.rs`): for every format number, two component selects, several range checks
//! and six threads of two waves, every dword the IR stores equals the definitions'
//! (`loaded_format_program::expected`, with the interpreter's conversions); shapes with no rule
//! stop the run; a draw's V# in user data still compiles the draw's way.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::interpreter::layout;
use gfx10_support::loaded_format_program::{self as program, expected};
use gfx10_support::loaded_program::WAVE_ENTRY;
use gfx10_support::loaded_values::Thread;
use shader::{ValueKind, compile_dispatch};

const RAW: u32 = 3;
const IDENTITY: u32 = 0xfac;
/// X is the W channel, Y is 1, Z is 0, W is the X channel.
const SWIZZLED: u32 = 7 | 1 << 3 | 4 << 9;
/// X is the reserved select 2.
const RESERVED: u32 = 2 | 5 << 3 | 6 << 6 | 7 << 9;

fn descriptor(stride: u32, records: u32, select: u32, format: u32, selects: u32) -> [u32; 4] {
    let base = 0x1_0000_1000_u64;
    let high = (base >> 32) as u32 & 0xffff | stride << 16;
    [
        base as u32,
        high,
        records,
        select << 28 | format << 12 | selects,
    ]
}

fn cases() -> Vec<[u32; 4]> {
    let mut formats: Vec<u32> = (0..128).filter(|f| layout(*f).is_some()).collect();
    // No layout: 0, a reserved number, and one past the table.
    formats.extend([0, 31, 100]);
    let mut cases = Vec::new();
    for format in formats {
        cases.push(descriptor(0, 0x400, RAW, format, IDENTITY));
        cases.push(descriptor(64, 100, 0, format, IDENTITY));
        cases.push(descriptor(0, 0x400, RAW, format, SWIZZLED));
    }
    // A short buffer (some elements out of range), the other checks, and the reserved select.
    cases.push(descriptor(0, 40, RAW, 75, IDENTITY));
    cases.push(descriptor(12, 20, 0, 56, IDENTITY));
    cases.push(descriptor(0, 9, 1, 23, SWIZZLED));
    cases.push(descriptor(4, 0, 2, 22 + 1, IDENTITY));
    cases.push(descriptor(0, 0x400, RAW, 75, RESERVED));
    cases
}

fn memory(address: u64) -> u32 {
    ((address >> 2) as u32 ^ (address >> 32) as u32).wrapping_mul(0x9e37_79b9) | 1
}

#[test]
fn every_stored_dword_is_the_definitions() {
    let module = compile_dispatch(&program::binary([0; 9])).unwrap_or_else(|e| panic!("{e}"));
    let program_ir = module.program();
    let guest: Vec<_> = (program_ir.values.iter().enumerate())
        .filter(|(_, value)| matches!(value.kind, ValueKind::GuestBufferWord { .. }))
        .map(|(index, _)| shader::ValueId(index as u32))
        .collect();
    // Four loads, up to four parts each, two dwords a part.
    assert_eq!(guest.len(), 4 * 4 * 2);
    assert!(module.resources().guest_map.is_some());
    let (mut dwords, mut stopped) = (0, 0);
    for descriptor in cases() {
        let mut table = vec![0xdead_beef; 16];
        for entry in WAVE_ENTRY {
            table[entry..entry + 4].copy_from_slice(&descriptor);
        }
        for soffset in [0, 6] {
            let user = [0, 0, 0, 0, 0x20_0000, 0, 64, RAW << 28, soffset];
            for thread in [0, 1, 7, 31, 32, 63] {
                let mut values = Thread::new(program_ir, thread, (&user, &table), &memory);
                for id in &guest {
                    values.at(*id);
                }
                let stored = values.stored();
                let (wanted, stops) = expected(descriptor, thread, soffset, &memory);
                let float = layout(descriptor[3] >> 12 & 0x7f).is_some_and(|(_, n)| n == "FLOAT");
                let context = format!("{descriptor:08x?} soffset {soffset} thread {thread}");
                assert_eq!(values.unruled, stops, "{context}");
                stopped += usize::from(stops);
                for (index, (found, wanted)) in stored.iter().zip(wanted).enumerate() {
                    let Some(wanted) = wanted else { continue };
                    // A NaN keeps its payload here; the definition's is any NaN.
                    let nans =
                        float && [*found, wanted].iter().all(|w| f32::from_bits(*w).is_nan());
                    assert!(
                        *found == wanted || nans,
                        "dword {index} {found:08x} {wanted:08x}: {context}"
                    );
                    dwords += 1;
                }
            }
        }
    }
    println!("{dwords} dwords equal; {stopped} threads stop");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}
