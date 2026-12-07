//! Accesses the dispatch's check can't place are range-checked by the module itself
//! (`translate/gfx10/guest/inline_range.rs`): over every range check, strides, record counts
//! and addresses inside and outside the V#, the IR's loaded dword and its store's guard equal
//! the V#'s definition (`guarded_program::inside`), the dispatch is approved, and a V# with
//! more memory than its binding holds is refused. The device runs the same program
//! (`gpu gfx10_guarded_access`).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::guarded_program::{self, inside};
use gfx10_support::loaded_values::Thread;
use shader::{DispatchSize, Operation, compile_dispatch};

fn descriptor(stride: u32, records: u32, select: u32) -> [u32; 4] {
    [0x10_0000, stride << 16, records, select << 28]
}

#[test]
fn loads_and_stores_follow_the_v_rules() {
    let module =
        compile_dispatch(&guarded_program::binary([0; 9])).unwrap_or_else(|e| panic!("{e}"));
    let program = module.program();
    let guarded: Vec<_> = module.accesses().iter().filter(|it| it.guarded).collect();
    assert_eq!(guarded.len(), 2, "{:?}", module.accesses());
    assert!(guarded.iter().any(|it| it.stores));
    let stores: Vec<_> = (program.block.iter())
        .filter_map(|operation| match operation {
            Operation::StoreDword {
                byte_offset,
                value,
                guard,
                ..
            } => Some((*byte_offset, *value, *guard)),
            _ => None,
        })
        .collect();
    assert_eq!(stores.len(), 1);
    let (mut loads, mut dropped, mut landed) = (0, 0, 0);
    let shapes = [
        (0, 3, 1024),
        (0, 3, 33),
        (0, 3, 64),
        (16, 0, 10),
        (16, 0, 40),
        (0, 0, 40),
        (8, 1, 12),
        (64, 1, 4),
        (4, 2, 7),
        (4, 2, 0),
        (12, 3, 200),
        (4, 0, 0),
    ];
    for (stride, select, records) in shapes {
        let (stored, loaded) = (
            descriptor(stride, records, select),
            descriptor(stride, records, select),
        );
        let loaded = [
            loaded[0],
            loaded[1] ^ (stride << 16) | (stride + 4) << 16,
            loaded[2] + 3,
            loaded[3],
        ];
        let table: Vec<u32> = (0..0x400).map(|word| 0x1000 + word).collect();
        for x in [
            0,
            4,
            12,
            0x40,
            0x7c,
            0x100,
            0x3fc,
            0x400,
            0xffc,
            0x1000,
            0x8000_0000,
            0xffff_fffc,
            0x6d,
            0x41,
        ] {
            let user = [
                stored[0], stored[1], stored[2], stored[3], loaded[0], loaded[1], loaded[2],
                loaded[3], x,
            ];
            for thread in 0..64_u32 {
                let mut values = Thread::new(program, thread, (&user, &table), &|_| 0);
                let at = (4 * thread) ^ x;
                let word = |at: u32| table.get((at >> 2) as usize).copied().unwrap_or(0);
                let want_load = if inside(loaded, at) { word(at) } else { 0 };
                let (byte, value, guard) = stores[0];
                assert_eq!(values.at(byte), at ^ 64);
                let landed_here = guard.is_none_or(|guard| values.at(guard) != 0);
                assert_eq!(
                    landed_here,
                    inside(stored, at ^ 64),
                    "{stored:08x?} {x:x} {thread}"
                );
                assert_eq!(values.at(value), want_load, "{loaded:08x?} {x:x} {thread}");
                loads += usize::from(inside(loaded, at));
                landed += usize::from(landed_here);
                dropped += usize::from(!landed_here);
            }
        }
    }
    println!("{loads} loads in range, {landed} stores land, {dropped} dropped");
    assert!(loads > 0 && landed > 0 && dropped > 0);
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn the_dispatch_is_approved_and_a_v_past_its_binding_is_not() {
    let module =
        compile_dispatch(&guarded_program::binary([0; 9])).unwrap_or_else(|e| panic!("{e}"));
    let size = DispatchSize::Groups([1; 3]);
    let user = [0; 9];
    // The V#s hold 0x1000 bytes: all of a binding.
    let approved = support::dispatch::run_shaped(&module, size, &user, (0, 3, 0x1000), |_| ());
    approved.unwrap_or_else(|e| panic!("{e}"));
    let strided = support::dispatch::run_shaped(&module, size, &user, (16, 0, 0x100), |_| ());
    strided.unwrap_or_else(|e| panic!("{e}"));
    let past = support::dispatch::run_shaped(&module, size, &user, (0, 3, 0x1001), |_| ());
    let message = past.expect_err("a V# larger than its binding").to_string();
    assert!(message.contains("needs the V#'s"), "{message}");
}
