//! Loads through a V# a dispatch loads while it runs (`gfx10/guest/buffer.rs`): every dword
//! the IR stores, for 64 threads in two waves, each wave's own V#, over every range check, a
//! carry into the high address word, limits past 32 bits and five scalar offsets, equals the
//! definitions' (`loaded_program::expected`); shapes with no rule stop the run. The device
//! runs the same program (`gpu gfx10_loaded_buffers`).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::loaded_program::{self, GROUP, WAVE_ENTRY, expected};
use gfx10_support::loaded_values::Thread;
use gfx10_support::shared_program::S_ENDPGM;
use shader::{Error, ValueKind, compile_dispatch};

const RAW: u32 = 3;

/// A V# of `base`, `stride` and `records`, range check `select`, `more` ORed into word 3.
fn descriptor(base: u64, stride: u32, records: u32, select: u32, more: u32) -> [u32; 4] {
    let high = (base >> 32) as u32 & 0xffff | stride << 16;
    [base as u32, high, records, select << 28 | more]
}

fn cases() -> Vec<[u32; 4]> {
    let base = 0x1_0000_1000;
    let mut swizzled_flat = descriptor(base, 0, 300, RAW, 0);
    swizzled_flat[1] |= 1 << 31;
    let mut swizzled = descriptor(base, 4, 300, RAW, 0);
    swizzled[1] |= 1 << 31;
    vec![
        descriptor(base, 0, 64, RAW, 0),
        descriptor(base, 16, 100, RAW, 0),
        descriptor(base, 0, 8, RAW, 0),
        descriptor(base, 8, 20, 0, 0),
        descriptor(base, 0, 40, 0, 0),
        descriptor(base, 12, 33, 1, 0),
        descriptor(base, 4, 1, 2, 0),
        descriptor(base, 4, 0, 2, 0),
        descriptor(0x2_ffff_ffc0, 4, 1000, 1, 0),
        descriptor(base, 0x100, 0x2000_0000, RAW, 0),
        descriptor(base, 0x3fff, 7, 0, 77 << 12 | 0xfac),
        swizzled_flat,
        swizzled,
        descriptor(base, 4, 300, RAW, 1 << 23),
        descriptor(base, 4, 300, RAW, 1 << 30),
        descriptor(base + 2, 4, 300, RAW, 0),
    ]
}

fn memory(address: u64) -> u32 {
    ((address >> 2) as u32 ^ (address >> 32) as u32).wrapping_mul(0x9e37_79b9) | 1
}

#[test]
fn every_stored_dword_is_the_definitions() {
    let module =
        compile_dispatch(&loaded_program::binary([0; 9])).unwrap_or_else(|e| panic!("{e}"));
    let program = module.program();
    let guest = program.values.iter();
    let guest = guest.filter(|value| matches!(value.kind, ValueKind::GuestBufferWord { .. }));
    // Eight dwords, and the typed loads' parts, two dwords each: 1 + 3 + 1.
    assert_eq!(guest.count(), 18);
    assert!(module.resources().guest_map.is_some());
    let cases = cases();
    let (mut dwords, mut read, mut stopped) = (0, 0, 0);
    for (number, first) in cases.iter().enumerate() {
        let second = cases[(number + 1) % cases.len()];
        let mut table = vec![0xdead_beef; 16];
        table[WAVE_ENTRY[0]..WAVE_ENTRY[0] + 4].copy_from_slice(first);
        table[WAVE_ENTRY[1]..WAVE_ENTRY[1] + 4].copy_from_slice(&second);
        // The table's V#: 64 bytes, or 32, where the second wave's V# is past its range and
        // so all zeros (`gfx10/guest/bounded.rs`).
        let shapes = [0, 4, 6, 100, 0xffff_fff8].map(|soffset| (soffset, 64));
        for (soffset, table_bytes) in shapes.into_iter().chain([(4, 32)]) {
            let user = [0, 0, 0, 0, 0x20_0000, 0, table_bytes, RAW << 28, soffset];
            for thread in 0..GROUP {
                let descriptor = match (thread / 32, table_bytes) {
                    (0, _) => *first,
                    (_, 64) => second,
                    _ => [0; 4],
                };
                let mut values = Thread::new(program, thread, (&user, &table), &memory);
                let stored = values.stored();
                let (wanted, stops) = expected(descriptor, thread, soffset, &memory);
                assert_eq!(
                    values.unruled, stops,
                    "{descriptor:08x?} {soffset} {thread}"
                );
                stopped += usize::from(values.unruled);
                for (index, (found, wanted)) in stored.iter().zip(wanted).enumerate() {
                    let Some(wanted) = wanted else { continue };
                    let context = format!("{descriptor:08x?} soffset {soffset} thread {thread}");
                    assert_eq!(*found, wanted, "dword {index}: {context}");
                    dwords += 1;
                    read += usize::from(wanted != 0);
                }
            }
        }
    }
    println!("{dwords} dwords equal ({read} read, the rest out of range); {stopped} stops");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn the_check_takes_a_table_load_it_cannot_place() {
    // The table load's offset is `v_readfirstlane_b32` of the thread's number: the check
    // can't place it, and needs not, as the module reads 0 out of range and nothing stores to
    // the table.
    let module =
        compile_dispatch(&loaded_program::binary([0; 9])).unwrap_or_else(|e| panic!("{e}"));
    let size = shader::DispatchSize::Groups([1; 3]);
    let checked = support::dispatch::run(&module, size, &[0; 9], |inputs| inputs.memory.len());
    assert_eq!(checked.unwrap_or_else(|e| panic!("{e}")), 2);
    // The table load's four dwords; the loads through the V# it gives are guest reads.
    assert_eq!(module.program().bounded.len(), 4);
}

#[test]
fn a_store_through_such_a_v_is_still_refused() {
    let mut words = loaded_program::BODY[..4].to_vec();
    // buffer_store_dword v0, v0, s[12:15], 0 idxen; s_endpgm.
    words.extend([0xe070_2000, 0x8003_0000, S_ENDPGM]);
    let mut binary = loaded_program::binary([0; 9]);
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let refused = compile_dispatch(&binary).expect_err("a store through a loaded V#");
    let Error::Decode { reason, .. } = refused else {
        panic!("{refused}");
    };
    assert!(reason.contains("buffer_store_dword"), "{reason}");
}
